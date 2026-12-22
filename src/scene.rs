//! Follows the current stage: moves the camera like a passenger, rolls the coaches, and draws a frame.

use crate::data::{self, Body, FLOOR, Kind, NOSE, Place, Trip};
use crate::gpu::{Gpu, Level, Model};
use crate::mesh::{self, DOOR_X, WHEEL_R, rgb};
use crate::{App, Stage};
use glam::{Mat4, Vec2, Vec3, Vec4, camera::rh, vec2, vec3, vec4};
use leptos::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    f32::consts::{PI, TAU},
    rc::Rc,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlCanvasElement, WebGlTexture};

const EYE: f32 = FLOOR + 1.58;
const NAME_AT: Vec3 = vec3(-9.2, 0.0, -11.5);
const NAME_YAW: f32 = 0.47;
const NAME_H: f32 = 7.6;

thread_local! {
    static SCENE: RefCell<Option<Scene>> = const { RefCell::new(None) };
    static TICKING: Cell<bool> = const { Cell::new(false) };
}
/// Run something on the scene, if there is one.
pub fn with(f: impl FnOnce(&mut Scene)) {
    SCENE.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut()
            && let Some(s) = s.as_mut()
        {
            f(s)
        }
    });
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    pos: Vec3,
    look: Vec3,
    up: Vec3,
    fov: f32,
    shift: Vec2,
}

struct Path {
    keys: Vec<(Vec3, Vec3)>,
    from: Pose,
    to: Pose,
    t: f32,
    len: f32,
}

struct Car {
    coach: Rc<Trip>,
    from: f32,
    to: f32,
    t: f32,
    len: f32,
    x: f32,
    /// How far it is turned about its own middle.
    turn: f32,
}
impl Car {
    fn parked(coach: Rc<Trip>) -> Self {
        Car { coach, from: 0.0, to: 0.0, t: 1.0, len: 0.1, x: 0.0, turn: 0.0 }
    }
    fn middle(&self) -> f32 {
        middle(self.coach.body)
    }
    fn turned(&self) -> Mat4 {
        let m = vec3(self.middle(), 0.0, 0.0);
        Mat4::from_translation(m) * Mat4::from_rotation_y(self.turn) * Mat4::from_translation(-m)
    }
}
fn middle(body: Body) -> f32 {
    (NOSE + body.tail()) / 2.0
}

/// The outside of one model.
struct Hull {
    shell: Model,
    trim: Model,
    wheels: Model,
}

struct Name {
    coach: Rc<Trip>,
    t: f32,
    up: bool,
    dir: i32,
}

struct CoachModel {
    cabin: Model,
    groups: Vec<(Model, Vec<usize>)>,
    letters: Vec<(Model, f32)>,
    text: WebGlTexture,
    /// Which places were sold when we last looked.
    taken: Vec<bool>,
}

pub struct Scene {
    gpu: Gpu,
    app: App,
    /// Built the first time a model is shown, tall or not.
    hulls: HashMap<(Body, bool), Hull>,
    /// Built the first time a bus is shown, by trip.
    fleet: HashMap<i64, CoachModel>,
    font: ttf_parser::Face<'static>,
    cars: Vec<Car>,
    names: Vec<Name>,
    cam: Pose,
    path: Option<Path>,
    yaw: f32,
    pitch: f32,
    yaw_goal: f32,
    pitch_goal: f32,
    /// Where the traveller has turned the bus to, and how high they look down on it (0..1).
    turn_goal: f32,
    high: f32,
    clip: f32,
    door: f32,
    inside: f32,
    mouse: Vec2,
    mouse_goal: Vec2,
    time: f32,
    last: f64,
    frame: u32,
    shift_goal: Vec2,
    stage: Stage,
    coach: Rc<Trip>,
    top: bool,
    cut: u32,
    colours: String,
    sun: Vec3,
    calm: bool,
    // quality
    ladder: Vec<Level>,
    rung: usize,
    times: Vec<f64>,
    slow: f64,
    tries: u32,
    /// The rung and frame time before the current run of step-downs.
    before: Option<(usize, f64)>,
    pace: f64,
    settled: bool,
    key: String,
    /// Where the pointer went down, where it is, and whether it became a drag.
    press: Option<(Vec2, Vec2, bool)>,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
/// Frame-rate independent glide towards a goal.
fn chase(a: f32, b: f32, rate: f32, dt: f32) -> f32 {
    b + (a - b) * (-rate * dt).exp()
}
fn dir(yaw: f32, pitch: f32) -> Vec3 {
    vec3(pitch.cos() * yaw.cos(), pitch.sin(), pitch.cos() * yaw.sin())
}

impl Path {
    fn at(&self, k: f32) -> Pose {
        let step = |w: &[(Vec3, Vec3)]| w[0].0.distance(w[1].0) + 0.35 * w[0].1.distance(w[1].1) + 1e-4;
        let total: f32 = self.keys.windows(2).map(step).sum();
        let mut d = ease(k) * total;
        let mut i = 0;
        for w in self.keys.windows(2) {
            let s = step(w);
            if d <= s || i + 2 == self.keys.len() {
                d /= s;
                break;
            }
            d -= s;
            i += 1;
        }
        let key = |j: isize| self.keys[(i as isize + j).clamp(0, self.keys.len() as isize - 1) as usize];
        let curve = |a: Vec3, b: Vec3, c: Vec3, e: Vec3, t: f32| {
            // softened tangents: rounded corners that never swing wide into a seat
            let (m0, m1) = ((c - a) * 0.3, (e - b) * 0.3);
            let (t2, t3) = (t * t, t * t * t);
            b * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + c * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2)
        };
        let t = d.clamp(0.0, 1.0);
        let e = ease(k);
        Pose {
            pos: curve(key(-1).0, key(0).0, key(1).0, key(2).0, t),
            look: curve(key(-1).1, key(0).1, key(1).1, key(2).1, t),
            up: self.from.up.lerp(self.to.up, e).normalize_or(Vec3::Y),
            fov: self.from.fov + (self.to.fov - self.from.fov) * e,
            shift: self.from.shift.lerp(self.to.shift, e),
        }
    }
}

impl Scene {
    pub fn start(canvas: HtmlCanvasElement, app: App) -> Result<(), JsValue> {
        let win = web_sys::window().ok_or("window")?;
        let media = |q: &str| win.match_media(q).ok().flatten().is_some_and(|m| m.matches());
        let dpr = win.device_pixel_ratio();
        let small = media("(pointer: coarse)") || canvas.client_width() < 700;
        let mut ladder = vec![
            Level { scale: dpr.clamp(1.25, 2.0), msaa: 4, bloom: true },
            Level { scale: dpr.min(1.5), msaa: 4, bloom: true },
            Level { scale: 1.0, msaa: 4, bloom: true },
            Level { scale: 1.0, msaa: 2, bloom: true },
            Level { scale: 0.85, msaa: 2, bloom: true },
            Level { scale: 0.7, msaa: 2, bloom: false },
            Level { scale: 0.6, msaa: 0, bloom: false },
        ];
        if small {
            ladder.remove(0);
        }
        ladder.dedup();

        let gpu = Gpu::new(canvas, ladder[0])?;
        let key = format!("bus3d2:{}:{}x{}:{dpr}:{}", gpu.chip(), gpu.canvas.client_width(), gpu.canvas.client_height(), ladder.len());
        let saved = storage().and_then(|s| s.get_item(&key).ok().flatten()).and_then(|v| v.parse::<usize>().ok());
        let rung = saved.unwrap_or(0).min(ladder.len() - 1);

        let font = ttf_parser::Face::parse(crate::FONT, 0).map_err(|_| "font")?;

        let coach = Rc::new(app.now.get_untracked());
        let mut s = Scene {
            app,
            hulls: HashMap::new(),
            fleet: HashMap::new(),
            font,
            cars: vec![Car::parked(coach.clone())],
            names: vec![],
            cam: Pose { pos: Vec3::Y, look: Vec3::ZERO, up: Vec3::Y, fov: 0.5, shift: Vec2::ZERO },
            path: None,
            yaw: PI,
            pitch: 0.0,
            yaw_goal: PI,
            pitch_goal: 0.0,
            turn_goal: 0.0,
            high: 0.0,
            clip: 9.0,
            door: 0.0,
            inside: 0.0,
            mouse: Vec2::ZERO,
            mouse_goal: Vec2::ZERO,
            time: 0.0,
            last: 0.0,
            frame: 0,
            shift_goal: Vec2::ZERO,
            stage: Stage::Loading,
            coach,
            top: false,
            cut: 0,
            colours: String::new(),
            sun: vec3(-0.30, 0.19, -0.935).normalize(),
            calm: media("(prefers-reduced-motion: reduce)"),
            ladder,
            rung,
            times: vec![],
            slow: 0.0,
            tries: 0,
            before: None,
            pace: 16.0,
            settled: false,
            key,
            press: None,
            gpu,
        };
        s.gpu.set_level(s.ladder[rung]);
        s.cam = s.showroom();
        SCENE.with(|c| *c.borrow_mut() = Some(s));
        fn tick(now: f64) {
            let mut here = false;
            with(|s| {
                here = s.gpu.canvas.is_connected();
                if here && let Err(e) = s.frame(now) {
                    leptos::logging::error!("{e:?}");
                }
            });
            if here {
                next();
            } else {
                // the page took the canvas away
                SCENE.with(|c| c.take());
                TICKING.set(false);
            }
        }
        fn next() {
            let f = wasm_bindgen::closure::Closure::once_into_js(tick as fn(f64));
            let _ = web_sys::window().map(|w| w.request_animation_frame(f.unchecked_ref()));
        }
        if !TICKING.replace(true) {
            next();
        }
        Ok(())
    }

    // ---------------------------------------------------------------- poses

    /// On a phone the name slides right, so its first letter stays on screen.
    fn name_at(&self) -> Vec3 {
        NAME_AT + if self.tall() { vec3(NAME_YAW.cos(), 0.0, -NAME_YAW.sin()) * 2.4 } else { Vec3::ZERO }
    }

    fn aspect(&self) -> f32 {
        let c = &self.gpu.canvas;
        c.client_width().max(1) as f32 / c.client_height().max(1) as f32
    }
    fn tall(&self) -> bool {
        self.aspect() < 0.9
    }
    /// Step back and widen until `half` metres either side fit across the screen.
    fn framed(&self, pos: Vec3, look: Vec3, fov: f32, half: f32) -> Pose {
        let fov = if self.aspect() < 1.5 { fov + (1.5 - self.aspect()).min(1.0) * 0.24 } else { fov };
        let away = pos - look;
        let need = half / ((fov / 2.0).tan() * self.aspect());
        // a wide preview with no panel over it can come closer
        let least = if self.aspect() > 2.0 && self.shift_goal == Vec2::ZERO { 0.7 } else { 1.0 };
        let pos = look + away * (need / away.length()).max(least);
        Pose { pos: vec3(pos.x, pos.y.min(4.6), pos.z), look, up: Vec3::Y, fov, shift: self.shift_goal }
    }
    fn showroom(&self) -> Pose {
        let (body, mid) = (self.coach.body, vec3(middle(self.coach.body), 0.0, 0.0));
        // small buses stay small, but not lost; one pointing at us needs more room
        let back = if self.tall() { 0.0 } else { 0.22 * self.turn_goal.sin().abs() };
        let half = (body.metres() / 2.0 + 1.45).max(7.4) * (1.0 + back);
        let mut p = self.framed(mid + vec3(10.2, 2.5, 16.2), mid + vec3(0.75, 1.95, 0.0), 0.52, half);
        p.pos.y += self.high * 9.0;
        p
    }
    fn checkout(&self) -> Pose {
        let mid = vec3(middle(self.coach.body), 0.0, 0.0);
        self.framed(mid + vec3(7.4, 2.0, 15.0), mid + vec3(0.6, 1.95, 0.0), 0.56, if self.tall() { 7.4 } else { 5.0 })
    }
    fn farewell(&self) -> Pose {
        self.framed(vec3(1.0, 2.7, 21.0), vec3(0.5, 2.6, 0.0), 0.56, 9.0)
    }
    fn aisle_z(&self) -> f32 {
        self.coach.layout.aisle()
    }
    fn aisle_x(&self) -> f32 {
        let back = self.app.places.with_untracked(|p| p.last().map_or(-4.0, |p| p.x));
        back + (4.75 - back) * self.app.aisle.get_untracked() as f32
    }
    fn cabin_fov(&self) -> f32 {
        if self.tall() { 1.38 } else { 1.12 }
    }
    fn aisle(&self, yaw: f32, pitch: f32) -> Pose {
        let pos = vec3(self.aisle_x(), EYE, self.aisle_z());
        Pose { pos, look: pos + dir(yaw, pitch), up: Vec3::Y, fov: self.cabin_fov(), shift: Vec2::ZERO }
    }
    fn above(&self) -> Pose {
        let (fov, a) = (0.7f32, self.aspect());
        let k = (fov / 2.0).tan();
        let free = self.free();
        let strip = (free.1 - free.0).clamp(0.25, 1.0);
        let tall = self.tall();
        let h = if tall { (8.1 / (k * strip)).max(1.75 / (k * a)) } else { (8.3 / (k * a)).max(1.9 / (k * strip)) };
        let up = if tall { Vec3::X } else { -Vec3::Z };
        let pos = vec3(-0.1, 2.0 + h, 0.0);
        Pose { pos, look: pos - Vec3::Y, up, fov, shift: self.shift_goal }
    }
    fn seated(&self, p: &Place) -> Pose {
        let side = p.z.signum();
        let (pos, d) = match p.kind {
            Kind::Recliner if p.window => (vec3(p.x - 0.08, p.base + 1.2, p.z - side * 0.04), vec3(1.0, -0.10, side * 0.62)),
            Kind::Recliner => (vec3(p.x - 0.08, p.base + 1.2, p.z), vec3(1.0, -0.10, side * 0.25)),
            _ => (vec3(p.x - 0.62, p.base + 0.80, p.z - side * 0.06), vec3(1.0, -0.17, side * 0.42)),
        };
        Pose { pos, look: pos + d.normalize(), up: Vec3::Y, fov: self.cabin_fov(), shift: Vec2::ZERO }
    }

    /// The part of the screen the panels leave free, top and bottom as fractions of the height.
    fn free(&self) -> (f32, f32) {
        let h = self.gpu.canvas.client_height().max(1) as f64;
        let doc = leptos::prelude::document();
        let rect = |id: &str| doc.get_element_by_id(id).map(|e| e.get_bounding_client_rect());
        let top = rect("bar").map_or(0.0, |r| r.bottom()) / h;
        let bottom = rect("panel").filter(|r| r.height() > 0.0).map_or(1.0, |r| r.top() / h);
        (top.clamp(0.0, 0.4) as f32, bottom.clamp(0.3, 1.0) as f32)
    }
    fn measure(&mut self) {
        let (top, bottom) = self.free();
        let mut s = vec2(0.0, 1.0 - top - bottom);
        if self.stage == Stage::Checkout && !self.tall() {
            // the sheet stands on the right
            let w = self.gpu.canvas.client_width().max(1) as f64;
            let left = leptos::prelude::document().get_element_by_id("panel").map_or(w, |e| e.get_bounding_client_rect().left());
            s = vec2((left / w) as f32 - 1.0, 0.0);
        }
        self.shift_goal = s;
    }

    // ---------------------------------------------------------------- moves

    fn walk(&mut self, mid: Vec<(Vec3, Vec3)>, to: Pose, len: f32) {
        let far = |p: &Pose| p.pos + (p.look - p.pos).normalize_or(Vec3::X) * 3.0;
        let mut keys = vec![(self.cam.pos, far(&self.cam))];
        keys.extend(mid);
        keys.push((to.pos, far(&to)));
        self.path = Some(Path { keys, from: self.cam, to, t: 0.0, len: if self.calm { 0.35 } else { len } });
    }
    fn snap(&mut self, p: Pose) {
        self.path = None;
        self.cam = p;
        self.face(p.look - p.pos);
    }
    fn face(&mut self, d: Vec3) {
        let d = d.normalize_or(Vec3::X);
        self.pitch = d.y.clamp(-1.0, 1.0).asin();
        self.yaw = d.z.atan2(d.x);
        (self.yaw_goal, self.pitch_goal) = (self.yaw, self.pitch);
    }
    fn park(&mut self, coach: Rc<Trip>) {
        self.square_up();
        self.cars = vec![Car::parked(coach)];
    }
    /// Back to standing side on, the short way round.
    fn square_up(&mut self) {
        (self.turn_goal, self.high) = (0.0, 0.0);
        for c in &mut self.cars {
            c.turn = (c.turn + PI).rem_euclid(TAU) - PI;
        }
    }
    fn arrive(&mut self, coach: Rc<Trip>, wait: f32) {
        self.square_up();
        self.cars.retain(|c| c.to > 1.0);
        self.cars.push(Car { coach, from: -46.0, to: 0.0, t: -wait, len: if self.calm { 0.01 } else { 1.75 }, x: -46.0, turn: 0.0 });
        self.app.moving.set(true);
    }
    fn leave(&mut self, len: f32) {
        if self.calm {
            self.cars.clear();
        }
        for c in &mut self.cars {
            *c = Car { coach: c.coach.clone(), from: c.x, to: 48.0, t: 0.0, len, x: c.x, turn: c.turn };
        }
    }
    fn raise_name(&mut self, coach: Rc<Trip>, wait: f32) {
        let dir = self.app.dir.get_untracked();
        for n in self.names.iter_mut().filter(|n| n.up) {
            (n.up, n.t, n.dir) = (false, 0.0, dir);
        }
        self.names.push(Name { coach, t: if self.calm { 9.0 } else { -wait }, up: true, dir });
    }
    fn sink_name(&mut self) {
        self.names.iter_mut().filter(|n| n.up).for_each(|n| (n.up, n.t) = (false, 0.0));
    }

    /// React to whatever the page changed since the last frame.
    fn follow(&mut self) {
        let a = self.app;
        let seen = a.now.with_untracked(|t| (t.id != self.coach.id || t.name != self.coach.name).then(|| Rc::new(t.clone())));
        let changed = seen.is_some();
        let coach = seen.unwrap_or_else(|| self.coach.clone());
        let (stage, top, cut) = (a.stage.get_untracked(), a.top.get_untracked(), a.cut.get_untracked());
        let jumped = cut != self.cut;
        self.cut = cut;
        let (was, was_top) = (self.stage, self.top);
        (self.stage, self.coach, self.top) = (stage, coach.clone(), top);
        if stage != was || top != was_top || self.frame.is_multiple_of(20) {
            self.measure();
        }

        if changed {
            if stage == Stage::Showroom && !jumped {
                self.leave(1.05);
                self.arrive(coach.clone(), 0.42);
                self.raise_name(coach.clone(), 0.35);
            } else {
                self.park(coach.clone());
            }
        }
        if jumped {
            // the screen is black: no walking, just be there
            self.names.clear();
            (self.door, self.clip) = (0.0, 9.0);
            if self.cars.iter().all(|c| c.to != 0.0) {
                self.park(coach.clone());
            }
            let p = match stage {
                Stage::Checkout => self.checkout(),
                Stage::Cabin if top => self.above(),
                Stage::Cabin => self.aisle(PI, -0.06),
                _ => {
                    self.raise_name(coach.clone(), 0.1);
                    self.showroom()
                }
            };
            self.snap(p);
            return;
        }
        if stage != was {
            match (was, stage) {
                (Stage::Loading, _) => self.raise_name(coach.clone(), 0.25),
                (_, Stage::Entering) => self.step_inside(),
                (_, Stage::Seat) => self.sit(),
                (Stage::Seat, Stage::Cabin) => self.stand_up(),
                (_, Stage::Ticket) => {
                    self.leave(4.6);
                    let to = self.farewell();
                    self.walk(vec![], to, 3.4);
                }
                (Stage::Ticket, Stage::Showroom) => {
                    self.cars.clear();
                    self.arrive(coach.clone(), 0.2);
                    self.raise_name(coach.clone(), 0.5);
                    let to = self.showroom();
                    self.walk(vec![], to, 1.6);
                }
                _ => {}
            }
        } else if stage == Stage::Cabin && top != was_top {
            let to = if top { self.above() } else { self.aisle(PI, -0.06) };
            self.walk(vec![], to, 1.5);
        }
    }

    fn step_inside(&mut self) {
        self.sink_name();
        self.square_up();
        self.app.aisle.set(1.0);
        let z = self.aisle_z();
        let door = vec3(DOOR_X, 1.9, 1.0);
        let to = self.aisle(PI, -0.06);
        self.walk(
            vec![
                (vec3(7.3, 1.75, 6.2), door),
                (vec3(DOOR_X + 0.15, 1.75, 2.7), vec3(DOOR_X, 1.9, 0.0)),
                (vec3(DOOR_X, 2.05, 1.25), vec3(DOOR_X - 0.1, 2.2, -0.8)),
                (vec3(DOOR_X, 2.45, 0.5), vec3(DOOR_X - 1.6, 2.4, z - 0.4)),
                (vec3(5.35, EYE, z + 0.02), vec3(3.0, 2.45, z)),
            ],
            to,
            5.6,
        );
    }
    fn sit(&mut self) {
        let Some(p) = self.app.seat.get_untracked().and_then(|i| self.app.places.with_untracked(|v| v.get(i).cloned())) else {
            return;
        };
        let to = self.seated(&p);
        let z = self.aisle_z();
        let beside = vec3(to.pos.x, EYE, z);
        let level = vec3(to.pos.x + 0.1, to.pos.y, z);
        let ahead = vec3((p.x - self.cam.pos.x).signum(), -0.1, 0.0) * 3.0;
        let far = self.cam.pos.distance(beside);
        let mid = if self.cam.pos.y > 4.5 {
            // from the top view: drop in through the open roof
            vec![(beside + Vec3::Y * 1.4, beside + vec3(1.0, -1.0, 0.0))]
        } else {
            vec![(beside.lerp(self.cam.pos, 0.35).with_z(z), beside + ahead)]
        };
        let mid = [mid, vec![(level, level + vec3(2.4, -0.2, (p.z - z) * 1.6))]].concat();
        let back = self.app.places.with_untracked(|v| v.last().map_or(-4.0, |p| p.x));
        self.app.aisle.set((((to.pos.x - back) / (4.75 - back)) as f64).clamp(0.0, 1.0));
        self.walk(mid, to, (1.7 + far * 0.26).min(4.2));
    }
    fn stand_up(&mut self) {
        let z = self.aisle_z();
        if self.top {
            let to = self.above();
            self.walk(vec![], to, 1.9);
            return;
        }
        let to = self.aisle(PI, -0.08);
        let level = vec3(self.cam.pos.x + 0.1, self.cam.pos.y, z);
        self.walk(vec![(level, level + vec3(-1.6, 0.0, 0.0))], to, 1.8);
    }

    fn animate(&mut self, dt: f32) {
        for c in &mut self.cars {
            c.t += dt / c.len.max(0.01) * if c.t < 0.0 { c.len } else { 1.0 };
            let k = c.t.clamp(0.0, 1.0);
            let e = if c.to > 1.0 { k * k * (1.6 - 0.6 * k) } else { 1.0 - (1.0 - k).powi(3) };
            c.x = c.from + (c.to - c.from) * e;
            let goal = if c.to == 0.0 { self.turn_goal } else { 0.0 };
            c.turn = if self.calm || (c.turn - goal).abs() < 0.001 { goal } else { chase(c.turn, goal, 5.5, dt) };
        }
        self.cars.retain(|c| !(c.to > 1.0 && c.t >= 1.0));
        if self.app.moving.get_untracked() && self.cars.iter().all(|c| c.t >= 1.0) {
            self.app.moving.set(false);
        }
        self.names.iter_mut().for_each(|n| n.t += dt);
        self.names.retain(|n| n.up || n.t < 1.2);

        // roof, door, and how far our eyes are used to the cabin
        let deck = self.app.deck.get_untracked();
        let open_roof = self.stage == Stage::Cabin && self.top;
        let floor = if deck == 1 { 3.52 } else { 2.24 };
        let goal = if open_roof { floor } else { 4.4 };
        self.clip = if (self.clip - goal).abs() < 0.004 { goal } else { chase(self.clip.min(4.4), goal, 4.5, dt) };
        let in_cabin = matches!(self.stage, Stage::Cabin | Stage::Seat);
        let walked = self.path.as_ref().map_or(1.0, |p| p.t);
        let open = self.stage == Stage::Entering && (0.16..0.93).contains(&walked);
        self.door += ((if open { 1.0 } else { 0.0 }) - self.door).clamp(-dt / 0.9, dt / 0.9);
        let dark = in_cabin || (self.stage == Stage::Entering && walked > 0.55);
        self.inside = chase(self.inside, if dark { 1.0 } else { 0.0 }, 2.6, dt);

        // camera
        self.mouse = self.mouse.lerp(self.mouse_goal, 1.0 - (-3.0 * dt).exp());
        if let Some(mut p) = self.path.take() {
            p.t += dt / p.len;
            self.cam = p.at(p.t.min(1.0));
            if p.t < 1.0 {
                self.path = Some(p);
            } else {
                self.cam = p.to;
                self.face(p.to.look - p.to.pos);
                if self.stage == Stage::Entering {
                    self.app.stage.set(Stage::Cabin);
                }
            }
            return;
        }
        let glide = |s: &mut Self, p: Pose, rate: f32| {
            let k = 1.0 - (-rate * dt).exp();
            s.cam.pos = s.cam.pos.lerp(p.pos, k);
            s.cam.look = s.cam.look.lerp(p.look, k);
            s.cam.shift = s.cam.shift.lerp(p.shift, k);
            s.cam.fov += (p.fov - s.cam.fov) * k;
            s.cam.up = p.up;
        };
        match self.stage {
            Stage::Cabin | Stage::Seat if !open_roof => {
                self.yaw = chase(self.yaw, self.yaw_goal, 12.0, dt);
                self.pitch = chase(self.pitch, self.pitch_goal, 12.0, dt);
                if self.stage == Stage::Cabin {
                    let p = self.aisle(0.0, 0.0);
                    glide(self, p, 5.0);
                }
                self.cam.fov = self.cabin_fov();
                self.cam.up = Vec3::Y;
                self.cam.look = self.cam.pos + dir(self.yaw, self.pitch);
            }
            Stage::Cabin => {
                let p = self.above();
                glide(self, p, 5.0);
            }
            Stage::Entering => {}
            s => {
                let mut p = match s {
                    Stage::Checkout | Stage::Paying => self.checkout(),
                    Stage::Ticket => self.farewell(),
                    _ => self.showroom(),
                };
                let sway = if self.calm { 0.0 } else { (self.time * 0.35).sin() * 0.06 };
                p.pos += vec3(self.mouse.x * 0.55 + sway, -self.mouse.y * 0.25, 0.0);
                glide(self, p, 6.0);
            }
        }
    }

    // ---------------------------------------------------------------- pointer

    fn ray(&self, at: Vec2) -> (Vec3, Vec3) {
        let (w, h) = (self.gpu.canvas.client_width().max(1) as f32, self.gpu.canvas.client_height().max(1) as f32);
        let ndc = vec4(at.x / w * 2.0 - 1.0, 1.0 - at.y / h * 2.0, 1.0, 1.0);
        let p = self.view_proj().inverse() * ndc;
        (self.cam.pos, (p.truncate() / p.w - self.cam.pos).normalize())
    }
    fn hit(&self, at: Vec2) -> Option<usize> {
        if self.stage != Stage::Cabin || self.path.is_some() {
            return None;
        }
        let (o, d) = self.ray(at);
        let deck = self.top.then(|| self.app.deck.get_untracked());
        let mut best: Option<(f32, usize)> = None;
        self.app.places.with_untracked(|v| {
            for (i, p) in v.iter().enumerate().filter(|(_, p)| deck.is_none_or(|k| k == p.deck)) {
                let (c, h) = p.bounds();
                let (a, b) = ((Vec3::from(c) - Vec3::from(h) - o) / d, (Vec3::from(c) + Vec3::from(h) - o) / d);
                let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
                if near <= far && far > 0.0 && best.is_none_or(|(t, _)| near < t) {
                    best = Some((near, i));
                }
            }
        });
        best.map(|b| b.1)
    }
    pub fn pointer_down(&mut self, x: f64, y: f64) {
        let p = vec2(x as f32, y as f32);
        self.press = Some((p, p, false));
        self.app.tip.set(None);
    }
    pub fn pointer_move(&mut self, x: f64, y: f64, mouse: bool) {
        let p = vec2(x as f32, y as f32);
        let (w, h) = (self.gpu.canvas.client_width().max(1) as f32, self.gpu.canvas.client_height().max(1) as f32);
        if mouse {
            self.mouse_goal = vec2(p.x / w * 2.0 - 1.0, p.y / h * 2.0 - 1.0);
        }
        if let Some((start, last, drag)) = self.press {
            let drag = drag || start.distance(p) > 7.0;
            let d = p - last;
            if drag && self.path.is_none() && matches!(self.stage, Stage::Cabin | Stage::Seat) && !(self.top && self.stage == Stage::Cabin)
            {
                let k = self.cam.fov / h * 1.15;
                self.yaw_goal -= d.x * k;
                self.pitch_goal = (self.pitch_goal + d.y * k).clamp(-1.05, 0.85);
            }
            if drag && self.stage == Stage::Showroom && !self.app.moving.get_untracked() {
                self.turn_goal += d.x * 6.0 / w.clamp(450.0, 900.0);
                self.high = (self.high + d.y * 1.6 / h).clamp(0.0, 1.0);
            }
            self.press = Some((start, p, drag));
        } else if mouse {
            let tip = self.hit(p).map(|i| (i, x, y));
            if tip.is_some() || self.app.tip.get_untracked().is_some() {
                self.app.tip.set(tip);
            }
        }
    }
    pub fn pointer_up(&mut self, x: f64, y: f64) {
        match self.press.take() {
            // let go while it is still turning and it coasts on a little
            Some((_, _, true)) if self.stage == Stage::Showroom => {
                self.turn_goal += self.cars.iter().find(|c| c.to == 0.0).map_or(0.0, |c| (self.turn_goal - c.turn) * 0.8);
            }
            Some((_, _, false)) => {
                if let Some(i) = self.hit(vec2(x as f32, y as f32)) {
                    self.app.sit(i);
                }
            }
            _ => {}
        }
    }
    pub fn pointer_gone(&mut self) {
        self.press = None;
        self.app.tip.set(None);
    }

    // ---------------------------------------------------------------- quality

    fn quality(&mut self, dt_ms: f64) {
        if self.app.stage.get_untracked() == Stage::Loading {
            let age = web_sys::window().and_then(|w| w.performance()).map_or(9e9, |p| p.now());
            if dt_ms > 150.0 || self.frame < 5 {
                self.times.clear();
            } else {
                self.times.push(dt_ms);
            }
            let far_over = self.times.len() >= 8 && mean(&self.times) > 40.0;
            if self.times.len() < 24 && !far_over && age < 14_000.0 {
                return;
            }
            let cost = mean(&self.times);
            let last = self.rung + 1 == self.ladder.len();
            if cost > 19.5 && !last && self.tries < 5 && age < 14_000.0 {
                self.tries += 1;
                self.before = self.before.or(Some((self.rung, cost)));
                self.rung = (self.rung + if cost > 45.0 { 2 } else { 1 }).min(self.ladder.len() - 1);
                self.gpu.set_level(self.ladder[self.rung]);
                self.times.clear();
                self.frame = 0;
            } else if age > 1900.0 {
                self.undo_if_pointless(cost);
                if let Some(s) = storage() {
                    let _ = s.set_item(&self.key, &self.rung.to_string());
                }
                self.app.arrive();
            }
            return;
        }
        // once people are in, quality only ever steps down, and only after a long slow spell
        if self.settled {
            return;
        }
        if dt_ms < 400.0 {
            self.pace += (dt_ms - self.pace) * 0.02;
        }
        self.slow = if dt_ms > 26.0 && dt_ms < 400.0 { self.slow + dt_ms } else { (self.slow - dt_ms * 0.7).max(0.0) };
        if self.slow > 3500.0 {
            self.slow = 0.0;
            let bottom = self.rung + 1 == self.ladder.len();
            if self.before.is_some_and(|(rung, _)| bottom || self.rung >= rung + 2) {
                self.settled = self.undo_if_pointless(self.pace) || bottom;
            } else if !bottom {
                self.before = self.before.or(Some((self.rung, self.pace)));
                self.rung += 1;
                self.gpu.set_level(self.ladder[self.rung]);
            }
        }
    }

    /// Frames can be late because the machine is busy or the tab is throttled. Fewer pixels
    /// don't fix that, so if stepping down bought no speed, give the sharpness back.
    fn undo_if_pointless(&mut self, cost: f64) -> bool {
        match self.before.take() {
            Some((rung, was)) if rung != self.rung && cost > was * 0.85 => {
                self.rung = rung;
                self.gpu.set_level(self.ladder[rung]);
                true
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------------- drawing

    fn view_proj(&self) -> Mat4 {
        let mut p = rh::proj::opengl::perspective(self.cam.fov, self.aspect(), 0.06, 420.0);
        p.z_axis.x -= self.cam.shift.x;
        p.z_axis.y -= self.cam.shift.y;
        p * rh::view::look_at_mat4(self.cam.pos, self.cam.look, self.cam.up)
    }
    fn body(&self, c: &Car) -> Mat4 {
        // dips and springs back as it stops
        let since = (c.t - 1.0) * c.len;
        let nod = if c.to == 0.0 && c.from != 0.0 && !self.calm {
            if since < 0.0 { 0.0 } else { (-3.4 * since).exp() * (since * 8.5).sin() * -0.012 }
        } else if c.to > 1.0 {
            0.010 * (1.0 - c.t.clamp(0.0, 1.0))
        } else {
            0.0
        };
        Mat4::from_translation(vec3(c.x, 0.55, 0.0))
            * Mat4::from_rotation_z(nod)
            * Mat4::from_translation(vec3(0.0, -0.55, 0.0))
            * c.turned()
    }
    fn door_at(&self) -> Mat4 {
        let out = ease_out(self.door * 2.5) * 0.13;
        Mat4::from_translation(vec3(-1.13 * ease(self.door * 1.25 - 0.25), 0.0, out))
    }

    /// Make sure every bus on stage has its cabin, letters and livery, and let go of old ones.
    fn build(&mut self) -> Result<(), JsValue> {
        let stage: Vec<Rc<Trip>> = self.cars.iter().map(|c| &c.coach).chain(self.names.iter().map(|n| &n.coach)).cloned().collect();
        for t in &stage {
            let like = (t.body, t.layout.raised());
            if !self.hulls.contains_key(&like) {
                let g = &self.gpu;
                let mut wheels = g.model(&mesh::wheel())?;
                let mut spots = Vec::new();
                let mut axles = mesh::shape(t.body).axles.to_vec();
                axles.dedup();
                for s in [-1.0f32, 1.0] {
                    spots.extend(axles.iter().map(|&x| [x, WHEEL_R, s * 1.08, s, 0.0, 0.0, 0.0, 0.0]));
                }
                g.instances(&mut wheels, &spots);
                let (shell, trim) = (g.model(&mesh::shell(like.0, like.1))?, g.model(&mesh::trim(like.0, like.1))?);
                self.hulls.insert(like, Hull { shell, trim, wheels });
            }
            if self.fleet.contains_key(&t.id) {
                continue;
            }
            let g = &self.gpu;
            let mut groups: Vec<(mesh::Variant, Place, Vec<usize>)> = Vec::new();
            for (i, p) in data::places(t.layout, t.body).into_iter().enumerate() {
                let v = mesh::variant(&p);
                match groups.iter_mut().find(|g| g.0 == v && g.1.deck == p.deck) {
                    Some(g) => g.2.push(i),
                    None => groups.push((v, p, vec![i])),
                }
            }
            let (letters, _) = mesh::letters(&self.font, &t.name, 1.0, 0.2);
            let route = self.app.route_name(t.route_id);
            let model = CoachModel {
                cabin: g.model(&mesh::cabin(t.layout, t.body, t.paint().paint[2]))?,
                groups: groups.into_iter().map(|(_, p, ids)| Ok((g.model(&mesh::place(&p))?, ids))).collect::<Result<_, JsValue>>()?,
                letters: letters.iter().map(|(m, x)| Ok((g.model(m)?, *x))).collect::<Result<_, JsValue>>()?,
                text: g.picture(None, &lettering(t, &route)?)?,
                taken: vec![false; data::places(t.layout, t.body).len()],
            };
            self.fleet.insert(t.id, model);
            self.colours.clear();
        }
        if self.fleet.len() > 8 {
            let g = &self.gpu;
            self.fleet.retain(|id, m| {
                let keep = *id == self.coach.id || stage.iter().any(|t| t.id == *id);
                if !keep {
                    g.forget(&m.cabin);
                    m.groups.iter().for_each(|(m, _)| g.forget(m));
                    m.letters.iter().for_each(|(m, _)| g.forget(m));
                    g.forget_picture(&m.text);
                }
                keep
            });
        }
        Ok(())
    }

    fn recolour(&mut self) {
        let a = self.app;
        let hover = a.tip.get_untracked().map(|t| t.0);
        let sold = a.booked.with_untracked(|b| b.iter().fold(0u64, |h, &x| h << 1 | x as u64));
        let key = format!(
            "{}{sold}{hover:?}{:?}{:?}{:?}",
            self.coach.id,
            a.seat.get_untracked(),
            a.picks.get_untracked(),
            self.cars.iter().map(|c| c.coach.id).collect::<Vec<_>>()
        );
        if key == self.colours {
            return;
        }
        self.colours = key;
        for coach in self.cars.iter().map(|c| c.coach.clone()).collect::<Vec<_>>() {
            let here = coach.id == self.coach.id;
            let places = data::places(coach.layout, coach.body);
            let Some(model) = self.fleet.get_mut(&coach.id) else { continue };
            if here && a.booked.with_untracked(|b| b.len() == places.len()) {
                model.taken = a.booked.get_untracked();
            }
            let taken = &model.taken;
            for (model, ids) in &mut model.groups {
                let rows: Vec<[f32; 8]> = ids
                    .iter()
                    .map(|&i| {
                        let p = &places[i];
                        let mine = here && (a.picks.with_untracked(|v| v.contains(&i)) || a.seat.get_untracked() == Some(i));
                        let [r, g, b] = if taken[i] {
                            [0.95, 0.07, 0.10]
                        } else if mine {
                            [1.0, 0.56, 0.07]
                        } else if here && hover == Some(i) {
                            [0.55, 1.0, 0.70]
                        } else {
                            [0.06, 0.82, 0.27]
                        };
                        [p.x, p.base, p.z, 1.0, r, g, b, if taken[i] { 1.0 } else { 0.0 }]
                    })
                    .collect();
                self.gpu.instances(model, &rows);
            }
        }
    }

    fn frame(&mut self, now: f64) -> Result<(), JsValue> {
        let ms = if self.last > 0.0 { now - self.last } else { 16.0 };
        self.last = now;
        let dt = (ms as f32 / 1000.0).clamp(0.0, 0.05);
        self.time += dt;
        self.quality(ms);
        self.follow();
        self.animate(dt);
        self.build()?;
        self.recolour();
        self.gpu.fit()?;
        self.frame = self.frame.wrapping_add(1);

        // the sun's view of the parking spot; only redrawn while something moves
        let sun = rh::proj::opengl::orthographic(-13.0, 13.0, -6.5, 6.5, -30.0, 30.0)
            * rh::view::look_at_mat4(self.sun, Vec3::ZERO, Vec3::Y)
            * Mat4::from_translation(vec3(0.0, -2.0, 0.0));
        let to_map = Mat4::from_translation(Vec3::splat(0.5)) * Mat4::from_scale(Vec3::splat(0.5)) * sun;
        let busy =
            self.path.is_some() || self.door > 0.0 || self.cars.iter().any(|c| c.t < 2.5 || c.turn != self.turn_goal) || self.clip < 4.39;
        if busy || self.frame.is_multiple_of(8) {
            let g = &self.gpu;
            let p = g.begin_shadow().on();
            p.m("uVP", &sun);
            for c in &self.cars {
                let spin = -c.x / WHEEL_R;
                p.f("uSpin", spin).m("uModel", &(Mat4::from_translation(vec3(c.x, 0.0, 0.0)) * c.turned()));
                g.draw(&self.hull(c).wheels);
            }
            let s = g.shell.on();
            s.m("uVP", &sun).f("uSpin", 0.0).f("uClip", self.clip).i("uGlass", 2).i("uShadow", 1).i("uText", 0);
            for c in &self.cars {
                self.skin(c);
            }
        }

        let g = &self.gpu;
        g.begin();
        let vp = self.view_proj();
        g.depth(false);
        let mut cars = [Vec4::new(900.0, 0.0, 0.0, 0.0); 2];
        for (slot, c) in cars.iter_mut().zip(&self.cars) {
            *slot = vec4(c.x + c.middle(), 1.0, c.turn, c.coach.body.metres() / 2.0 - 0.35);
        }
        let rise = self.names.iter().map(|n| self.lift(n, 0, 1)).fold(0.0, f32::max);
        g.back
            .on()
            .m("uInv", &vp.inverse())
            .v3("uEye", self.cam.pos)
            .v3("uSun", self.sun)
            .f("uTime", self.time)
            .m("uShadowM", &to_map)
            .i("uShadow", 1)
            .v4("uCars[0]", cars[0])
            .v4("uCars[1]", cars[1])
            .v4("uName", vec4(self.name_at().x, self.name_at().z, 10.5, rise))
            .v2("uNameDir", vec2(NAME_YAW.cos(), -NAME_YAW.sin()));
        g.fullscreen();
        g.depth(true);
        for p in [&g.solid, &g.shell] {
            p.on()
                .m("uVP", &vp)
                .v3("uEye", self.cam.pos)
                .v3("uSun", self.sun)
                .f("uTime", self.time)
                .m("uShadowM", &to_map)
                .i("uShadow", 1)
                .f("uInside", self.inside);
        }

        let s = g.solid.on();
        // letters
        s.f("uClip", 99.0).f("uSpin", 0.0).f("uTiles", 0.0).f("uIndoor", 0.0);
        for n in &self.names {
            let set = &self.fleet[&n.coach.id].letters;
            let width = set.last().map_or(1.0, |l| l.1 * 2.0) + 0.4;
            let sx = (19.5 / (width * NAME_H)).min(1.0);
            let base = Mat4::from_translation(self.name_at()) * Mat4::from_rotation_y(NAME_YAW);
            s.v4("uTint", (rgb(n.coach.paint().paint[0]) * 1.5).lerp(Vec3::ONE, 0.06).extend(0.10));
            for (k, (m, x)) in set.iter().enumerate() {
                let up = self.lift(n, k, set.len());
                if up <= 0.001 {
                    continue;
                }
                let at = vec3(x * sx * NAME_H, -(1.0 - up) * NAME_H * 1.02, 0.0);
                s.m(
                    "uModel",
                    &(base
                        * Mat4::from_translation(at)
                        * Mat4::from_rotation_x((up - 1.0) * 0.8)
                        * Mat4::from_scale(vec3(sx * NAME_H, NAME_H, NAME_H))),
                );
                g.draw(m);
            }
        }
        // coaches
        s.v4("uTint", vec4(0.0, 0.0, 0.0, -1.0)).f("uClip", self.clip);
        for c in &self.cars {
            let (k, layout) = (c.coach.paint(), c.coach.layout);
            let (body, hull) = (self.body(c), self.hull(c));
            s.on().v3("uFabric", rgb(k.fabric)).v3("uAccent", rgb(k.paint[2])).f("uTurn", c.turn).f("uAisle", layout.aisle());
            s.f("uIndoor", 0.0).f("uSpin", -c.x / WHEEL_R).m("uModel", &(Mat4::from_translation(vec3(c.x, 0.0, 0.0)) * c.turned()));
            g.draw(&hull.wheels);
            s.f("uSpin", 0.0).m("uModel", &body);
            g.draw(&hull.trim);
            s.f("uIndoor", 1.0).f("uTiles", if self.top && self.stage == Stage::Cabin { 1.0 } else { 0.0 });
            let f = &self.fleet[&c.coach.id];
            g.draw(&f.cabin);
            f.groups.iter().for_each(|(m, _)| g.draw(m));
            s.f("uTiles", 0.0);
        }
        let shell = g.shell.on();
        shell.f("uSpin", 0.0).f("uClip", self.clip).i("uText", 0).f("uLamps", 1.0);
        for glass in [0, 1] {
            g.blend(glass == 1);
            shell.i("uGlass", glass);
            for c in &self.cars {
                let k = c.coach.paint();
                shell
                    .f("uTurn", c.turn)
                    .f("uAisle", c.coach.layout.aisle())
                    .v3("uPaint", rgb(k.paint[0]))
                    .v3("uDark", rgb(k.paint[1]))
                    .v3("uAccent", rgb(k.paint[2]));
                g.bind(0, &self.fleet[&c.coach.id].text);
                self.skin(c);
            }
        }
        g.end(self.time, 0.80 + 0.12 * self.inside);
        Ok(())
    }

    fn hull(&self, c: &Car) -> &Hull {
        &self.hulls[&(c.coach.body, c.coach.layout.raised())]
    }
    /// Both parts of the skin with the shell program already set up.
    fn skin(&self, c: &Car) {
        let (like, raised) = (c.coach.body, c.coach.layout.raised());
        let (g, body, hull, shape) = (&self.gpu, self.body(c), self.hull(c), mesh::shape(like));
        let s = &g.shell;
        s.v3("uAxles", shape.axles.into()).v3("uSign", shape.sign.into()).v2("uPane", shape.pane.into());
        s.v4("uPanes", shape.panes(raised)).f("uTail", like.tail()).f("uHead", mesh::roof(NOSE, like, raised));
        s.i("uFace", shape.face).i("uArt", shape.art);
        s.i("uPart", 0).m("uModel", &body);
        g.draw(&hull.shell);
        let door = if c.coach.id == self.coach.id { self.door_at() } else { Mat4::IDENTITY };
        s.i("uPart", 1).m("uModel", &(body * door));
        g.draw(&hull.shell);
    }

    /// How far letter `k` of `n` stands out of the ground, 0..1.
    fn lift(&self, n: &Name, k: usize, count: usize) -> f32 {
        let order = if n.dir < 0 { count - 1 - k } else { k } as f32;
        if n.up { ease_out((n.t - order * 0.09) / 0.95) } else { 1.0 - ease((n.t - order * 0.04) / 0.6) }
    }
}

fn mean(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let cut = s.len() * 15 / 100;
    let mid = &s[cut..s.len() - cut];
    if mid.is_empty() { 0.0 } else { mid.iter().sum::<f64>() / mid.len() as f64 }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// One picture per coach: the amber route board on top, the operator and coach name below.
fn lettering(t: &Trip, route: &str) -> Result<HtmlCanvasElement, JsValue> {
    let (w, h) = (2048.0, 512.0);
    let c: HtmlCanvasElement = leptos::prelude::document().create_element("canvas")?.unchecked_into();
    c.set_width(w as u32);
    c.set_height(h as u32);
    let x: web_sys::CanvasRenderingContext2d = c.get_context("2d")?.ok_or("2d canvas")?.dyn_into()?;
    let operator = t.agency.to_uppercase();

    x.set_text_baseline("middle");
    x.set_fill_style_str("#ff9a1f");
    x.set_font("210px Anton, sans-serif");
    x.set_text_align("center");
    x.fill_text_with_max_width(&route.to_uppercase(), w / 2.0, 134.0, w - 120.0)?;
    x.set_global_composite_operation("destination-out")?;
    for i in 0..256 {
        x.fill_rect(i as f64 * 8.0, 0.0, 2.6, 256.0);
        x.fill_rect(0.0, i as f64 * 8.0, if i < 32 { w } else { 0.0 }, 2.6);
    }
    x.set_global_composite_operation("source-over")?;

    x.save();
    x.translate(0.0, 256.0)?;
    x.scale(1.0, 1.2)?;
    x.set_text_align("left");
    x.set_font("158px Anton, sans-serif");
    x.set_fill_style_str("#e9e4d6");
    let (name, side) = (1420.0, 480.0);
    x.fill_text_with_max_width(&operator, 14.0, 96.0, name)?;
    let end = 14.0 + x.measure_text(&operator)?.width().min(name);
    x.set_fill_style_str(t.paint().css[3]);
    x.fill_rect(end + 34.0, 24.0, 8.0, 142.0);
    x.set_font("128px Anton, sans-serif");
    x.fill_text_with_max_width(&t.name, end + 78.0, 98.0, side)?;
    x.fill_rect(14.0, 190.0, end + 60.0 + x.measure_text(&t.name)?.width().min(side), 7.0);
    x.restore();
    Ok(c)
}
