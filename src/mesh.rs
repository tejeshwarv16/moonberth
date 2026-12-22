//! Everything you see in 3D is built here from numbers: the coach shell, the cabins and the name letters.

use crate::data::{self, Body, FLOOR, Kind, LOWER_BASE, Layout, NOSE, Place, UPPER_BASE};
use glam::{Vec2, Vec3, Vec4, vec2, vec3, vec4};

pub const HALF_WID: f32 = 1.275;
pub const WHEEL_R: f32 = 0.52;
/// Middle of the passenger door.
pub const DOOR_X: f32 = 5.75;

/// Colour plus a material code in `w`: 0..1 is plain roughness, the rest are the constants below.
pub type Col = [f32; 4];
pub const GLOW: f32 = 2.0; // emits its own colour
pub const STATUS: f32 = 3.0; // light strip in the seat's status colour
pub const TILE: f32 = 4.0; // flat tile, top view only
pub const SCREEN: f32 = 5.0; // plays the on-board picture
pub const FABRIC: f32 = 6.0; // takes the coach's fabric, darker when booked
pub const CURTAIN: f32 = 7.0; // hidden in the top view
pub const WOOD: f32 = 8.0;

const CREAM: Col = [0.80, 0.70, 0.60, 0.8];
const DARK: Col = [0.03, 0.03, 0.035, 0.45];
const LINEN: Col = [0.86, 0.80, 0.70, 0.95];
const F: Col = [1.0, 1.0, 1.0, FABRIC];
const WALNUT: Col = [0.30, 0.155, 0.075, WOOD];
const OAK: Col = [0.50, 0.285, 0.15, WOOD];

pub fn rgb(hex: u32) -> Vec3 {
    let c = |s: u32| ((hex >> s & 255) as f32 / 255.0).powf(2.2);
    vec3(c(16), c(8), c(0))
}

/// 10 floats a vertex: position, normal, colour + material.
#[derive(Default)]
pub struct Mesh {
    pub v: Vec<f32>,
    pub i: Vec<u32>,
}

impl Mesh {
    pub fn vert(&mut self, p: Vec3, n: Vec3, c: Col) -> u32 {
        self.v.extend_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], c[3]]);
        self.v.len() as u32 / 10 - 1
    }
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.i.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Box with rounded edges, `tilt` radians about z.
    pub fn rbox(&mut self, centre: Vec3, size: Vec3, r: f32, tilt: f32, c: Col) {
        let h = size / 2.0;
        let r = r.min(h.min_element() * 0.999).max(0.0005);
        let inner = h - Vec3::splat(r);
        let (s, co) = tilt.sin_cos();
        let turn = |p: Vec3| vec3(p.x * co - p.y * s, p.x * s + p.y * co, p.z);
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let steps = |a: usize| [-h[a], -inner[a], inner[a], h[a]];
                let first = self.v.len() as u32 / 10;
                for pu in steps(u) {
                    for pv in steps(v) {
                        let mut p = Vec3::ZERO;
                        p[axis] = sign * h[axis];
                        p[u] = pu;
                        p[v] = pv;
                        let core = p.clamp(-inner, inner);
                        let n = (p - core).normalize_or(Vec3::Y);
                        self.vert(centre + turn(core + n * r), turn(n), c);
                    }
                }
                for a in 0..3 {
                    for b in 0..3 {
                        let k = first + a * 4 + b;
                        self.quad(k, k + 1, k + 5, k + 4);
                    }
                }
            }
        }
    }
    fn bx(&mut self, a: Vec3, b: Vec3, c: Col) {
        self.rbox((a + b) / 2.0, (b - a).abs(), 0.012, 0.0, c);
    }

    /// Surface of revolution about the z axis; `profile` is (radius, z, colour).
    fn lathe(&mut self, centre: Vec3, profile: &[(f32, f32, Col)], seg: u32) {
        for w in profile.windows(2) {
            let ((r0, z0, c), (r1, z1, _)) = (w[0], w[1]);
            let slope = vec2(z1 - z0, r0 - r1).normalize_or(Vec2::X);
            let first = self.v.len() as u32 / 10;
            for k in 0..=seg {
                let (s, co) = (k as f32 / seg as f32 * std::f32::consts::TAU).sin_cos();
                let n = vec3(co * slope.x, s * slope.x, slope.y);
                self.vert(centre + vec3(co * r0, s * r0, z0), n, c);
                self.vert(centre + vec3(co * r1, s * r1, z1), n, c);
            }
            for k in 0..seg {
                let a = first + k * 2;
                self.quad(a, a + 1, a + 3, a + 2);
            }
        }
    }

    /// A curtain gathered on its rail: `len` along x, folds in z.
    fn curtain(&mut self, x0: f32, len: f32, y0: f32, y1: f32, z: f32) {
        let first = self.v.len() as u32 / 10;
        const N: u32 = 48;
        for k in 0..=N {
            let t = k as f32 / N as f32;
            let a = t * 6.0 * std::f32::consts::TAU;
            let (off, d) = (a.sin() * 0.028, a.cos() * 0.028 * 6.0 * std::f32::consts::TAU / len);
            let n = vec3(-d, 0.0, 1.0).normalize();
            self.vert(vec3(x0 + t * len, y0, z + off * 1.25), n, [1.0, 1.0, 1.0, CURTAIN]);
            self.vert(vec3(x0 + t * len, y1, z + off * 0.8), n, [1.0, 1.0, 1.0, CURTAIN]);
        }
        for k in 0..N {
            let a = first + k * 2;
            self.quad(a, a + 1, a + 3, a + 2);
        }
    }

    fn screen(&mut self, x: f32, y: f32, z: f32, w: f32, h: f32, face: f32) {
        self.rbox(vec3(x, y, z), vec3(0.025, h + 0.03, w + 0.03), 0.008, 0.0, DARK);
        let px = x + face * 0.0145;
        let n = vec3(face, 0.0, 0.0);
        // colour carries the picture coordinates; seen from the front, u runs left to right
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b): (f32, f32)| {
            let u = if face < 0.0 { a } else { -a };
            self.vert(vec3(px, y + b * h / 2.0, z + a * w / 2.0), n, [u * 0.5 + 0.5, b * 0.5 + 0.5, 0.0, SCREEN])
        });
        self.quad(q[0], q[1], q[2], q[3]);
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The measurements that make one body look unlike another. Lengths are metres, heights are from the ground.
#[derive(Clone, Copy)]
pub struct Shape {
    /// Front, then one or two at the back (the same twice means one).
    pub axles: [f32; 3],
    /// Bottom and top of the side glass, then of a second row; zeros mean there is none.
    pub glass: [f32; 4],
    /// Length of one side window and half the post between two.
    pub pane: [f32; 2],
    /// Left end, width and foot of the agency's name on the side.
    pub sign: [f32; 3],
    /// Which front and which paint pattern the shader draws.
    pub face: i32,
    pub art: i32,
    /// How far the windscreen leans back, and how round the nose is from above.
    rake: f32,
    bulge: f32,
    corner: f32,
    edge: f32,
    lean: f32,
    rear: f32,
    /// Roof height, a step up (from, to, by) and the fall towards the nose (from, by).
    roof: f32,
    step: [f32; 3],
    fall: [f32; 2],
}
const NAME: [f32; 3] = [-1.75, 5.1, 1.30];
const TOURER: Shape = Shape {
    axles: [4.05, -3.55, -4.95],
    glass: [1.93, 2.98, 0.0, 0.0],
    pane: [1.955, 0.022],
    sign: NAME,
    face: 0,
    art: 0,
    rake: 0.62,
    bulge: 0.16,
    corner: 0.42,
    edge: 0.3,
    lean: 0.07,
    rear: 0.12,
    roof: 3.45,
    step: [-3.0, -1.5, 0.27],
    fall: [5.6, 0.22],
};
static SHAPES: [Shape; 10] = [
    TOURER,
    // Express 12
    Shape {
        axles: [4.05, -2.2, -2.2],
        glass: [1.93, 2.95, 0.0, 0.0],
        pane: [1.55, 0.03],
        art: 1,
        rake: 0.42,
        bulge: 0.13,
        corner: 0.36,
        edge: 0.26,
        roof: 3.5,
        step: [0.0, 1.0, 0.0],
        fall: [5.8, 0.16],
        ..TOURER
    },
    // Double-decker
    Shape {
        glass: [1.52, 2.20, 2.66, 3.30],
        pane: [1.7, 0.03],
        sign: [-1.75, 4.6, 0.92],
        face: 3,
        art: 3,
        rake: 0.30,
        bulge: 0.2,
        corner: 0.5,
        lean: 0.05,
        roof: 3.95,
        step: [0.0, 1.0, 0.0],
        fall: [5.9, 0.12],
        ..TOURER
    },
    // Sleeper box
    Shape {
        axles: [4.05, -3.4, -3.4],
        glass: [1.55, 2.12, 2.52, 2.96],
        pane: [1.92, 0.24],
        sign: [-1.75, 5.0, 0.94],
        face: 1,
        art: 5,
        rake: 0.12,
        bulge: 0.1,
        corner: 0.3,
        edge: 0.17,
        lean: 0.02,
        rear: 0.03,
        step: [0.0, 1.0, 0.0],
        fall: [6.4, 0.05],
        ..TOURER
    },
    // Highway classic
    Shape {
        axles: [4.05, -2.0, -2.0],
        glass: [1.93, 2.84, 0.0, 0.0],
        pane: [1.1, 0.055],
        sign: [-1.75, 5.1, 1.18],
        face: 1,
        art: 4,
        rake: 0.06,
        bulge: 0.06,
        corner: 0.24,
        lean: 0.03,
        rear: 0.02,
        roof: 3.47,
        step: [0.0, 1.0, 0.0],
        fall: [6.3, 0.10],
        ..TOURER
    },
    // Electric
    Shape {
        axles: [4.05, -3.2, -3.2],
        glass: [1.72, 3.00, 0.0, 0.0],
        pane: [2.6, 0.012],
        sign: [-1.75, 5.0, 1.08],
        face: 2,
        art: 2,
        rake: 0.66,
        bulge: 0.24,
        corner: 0.52,
        edge: 0.34,
        lean: 0.08,
        roof: 3.55,
        step: [0.0, 1.0, 0.0],
        fall: [5.4, 0.22],
        ..TOURER
    },
    // Midi
    Shape {
        axles: [4.05, 0.25, 0.25],
        glass: [1.88, 2.90, 0.0, 0.0],
        pane: [1.3, 0.03],
        sign: [-0.85, 4.2, 1.28],
        art: 1,
        rake: 0.5,
        bulge: 0.14,
        step: [0.0, 1.0, 0.0],
        fall: [5.6, 0.12],
        ..TOURER
    },
    // Panorama
    Shape {
        axles: [4.05, -3.3, -3.3],
        glass: [1.62, 3.12, 0.0, 0.0],
        pane: [2.35, 0.012],
        sign: [-1.75, 4.9, 0.98],
        art: 1,
        rake: 0.62,
        bulge: 0.2,
        corner: 0.45,
        roof: 3.5,
        step: [-5.6, -4.6, 0.22],
        fall: [5.4, 0.25],
        ..TOURER
    },
    // Hill runner
    Shape {
        axles: [4.05, -1.2, -1.2],
        glass: [1.93, 2.84, 0.0, 0.0],
        pane: [1.0, 0.06],
        sign: [-1.35, 4.7, 1.27],
        face: 1,
        art: 5,
        rake: 0.1,
        bulge: 0.08,
        corner: 0.3,
        lean: 0.03,
        rear: 0.02,
        step: [0.0, 1.0, 0.0],
        fall: [6.3, 0.08],
        ..TOURER
    },
    // Aero
    Shape {
        glass: [1.86, 2.90, 0.0, 0.0],
        pane: [3.9, 0.008],
        sign: [-1.75, 5.1, 1.22],
        face: 2,
        art: 2,
        rake: 0.7,
        bulge: 0.26,
        corner: 0.6,
        edge: 0.34,
        lean: 0.09,
        rear: 0.28,
        step: [-7.4, -1.0, 0.40],
        fall: [3.6, 0.45],
        ..TOURER
    },
];
impl Shape {
    /// `glass` on a taller bus: the top row moves up with the roof.
    pub fn panes(&self, raised: bool) -> Vec4 {
        let ([a, b, c, d], r) = (self.glass, raise(raised));
        if d > 0.0 { vec4(a, b, c + r, d + r) } else { vec4(a, b + r, 0.0, 0.0) }
    }
}
pub fn shape(body: Body) -> &'static Shape {
    &SHAPES[body as usize]
}
/// Layouts with an upper deck stand this much taller.
pub fn raise(raised: bool) -> f32 {
    if raised { 0.32 } else { 0.0 }
}
/// Roof height along the bus.
pub fn roof(x: f32, body: Body, raised: bool) -> f32 {
    let s = shape(body);
    s.roof + raise(raised) + s.step[2] * smooth(s.step[0], s.step[1], x) - s.fall[1] * smooth(s.fall[0], NOSE, x)
}

/// The model from the side as SVG paths, skin then glass, in metres (y down from 4.6 m).
pub fn sketch(body: Body) -> [String; 2] {
    let (s, tail, tall) = (shape(body), body.tail(), !body.fits(Layout::Seats22));
    let mut skin = format!("M{tail} 4.2");
    let steps = 24;
    for k in 0..=steps {
        let x = tail + (NOSE - s.rake - 0.1 - tail) * k as f32 / steps as f32;
        skin += &format!("L{x:.2} {:.2}", 4.6 - roof(x, body, tall));
    }
    for k in (0..=6).rev() {
        let up = k as f32 / 6.0;
        skin += &format!("L{:.2} {:.2}", NOSE - s.rake * up.powf(1.7), 4.6 - 1.45 - up * (roof(NOSE, body, tall) - 1.5));
    }
    skin += &format!("L{NOSE} 4.2Z");
    let [a, b, c, d] = s.panes(tall).to_array();
    let span = 4.27 - tail;
    let count = (span / s.pane[0]).round().max(1.0);
    let mut glass = String::new();
    for (lo, hi) in [(a, b), (c, d)].into_iter().filter(|r| r.1 > 0.0) {
        for k in 0..count as usize {
            let (x, w) = (tail + 0.59 + span * k as f32 / count, span / count);
            let post = s.pane[1].max(0.05);
            glass += &format!("M{:.2} {:.2}h{:.2}v{:.2}h-{:.2}z", x + post, 4.6 - hi, w - 2.0 * post, hi - lo, w - 2.0 * post);
        }
    }
    glass += "M5.2 1.75h.95l.45 2.3h-1.4z";
    [skin, glass]
}

/// The body skin. The colour channel keeps (x before the nose is raked, distance round, nose weight),
/// and the shader decides from position what is paint, window, door or lamp.
pub fn shell(body: Body, raised: bool) -> Mesh {
    let (like, tail) = (shape(body), body.tail());
    // outline seen from above, anticlockwise from the back
    let mut line: Vec<Vec2> = Vec::new();
    let (l, w, rf, rb) = (NOSE, HALF_WID, like.corner, 0.2);
    let mut seg = |a: Vec2, b: Vec2, n: usize| (0..n).for_each(|k| line.push(a.lerp(b, k as f32 / n as f32)));
    let arc = |c: Vec2, r: f32, from: f32| -> Vec<Vec2> {
        (0..=8).map(|k| c + Vec2::from_angle((from + k as f32 / 8.0 * 90.0).to_radians()) * r).collect()
    };
    let corners = [
        arc(vec2(tail + rb, -w + rb), rb, 180.0),
        arc(vec2(l - rf, -w + rf), rf, 270.0),
        arc(vec2(l - rf, w - rf), rf, 0.0),
        arc(vec2(tail + rb, w - rb), rb, 90.0),
    ];
    for k in 0..4 {
        for p in corners[k].windows(2) {
            seg(p[0], p[1], 1);
        }
        seg(corners[k][8], corners[(k + 1) % 4][0], [90, 14, 90, 10][k]);
    }
    let n = line.len();
    let normal2 = |k: usize| {
        let d = line[(k + 1) % n] - line[(k + n - 1) % n];
        vec2(d.y, -d.x).normalize()
    };

    const SIDE: usize = 30;
    const ROUND: usize = 7;
    const TOP: usize = 5;
    let rows = SIDE + ROUND + TOP + 1;
    let r = like.edge;
    let mut pts = Vec::with_capacity(rows * n);
    for row in 0..rows {
        for (k, &p) in line.iter().enumerate() {
            let h = roof(p.x, body, raised);
            let lean = |y: f32| like.lean * smooth(1.9, h, y);
            let (y, inset, q) = if row <= SIDE {
                let y = 0.3 + (h - r - 0.3) * row as f32 / SIDE as f32;
                (y, lean(y), 0.0)
            } else if row <= SIDE + ROUND {
                let a = (row - SIDE) as f32 / ROUND as f32 * std::f32::consts::FRAC_PI_2;
                (h - r + r * a.sin(), lean(h - r) + r * (1.0 - a.cos()), 0.0)
            } else {
                let q = (row - SIDE - ROUND) as f32 / TOP as f32;
                (h + 0.04 * (1.0 - (1.0 - q) * (1.0 - q)), lean(h - r) + r, q)
            };
            let mut o = p - normal2(k) * inset;
            o = o.lerp(vec2(o.x.clamp(tail + 1.2, l - 1.2), 0.0), q);
            let nose = smooth(6.35, 7.45, p.x) * (1.0 - q);
            let up = ((y - 1.45) / (h - 1.45)).clamp(0.0, 1.0);
            let bulge = like.bulge * (1.0 - (o.y / w).powi(2));
            let x = o.x
                + nose * (bulge - like.rake * up.powf(1.7) - 0.14 * smooth(0.75, 0.3, y))
                + smooth(tail + 0.45, tail, p.x) * (1.0 - q) * like.rear * up;
            pts.push((vec3(x, y, o.y), [p.x, k as f32 / n as f32, nose, 0.1]));
        }
    }
    let at = |row: usize, k: usize| pts[row * n + k % n].0;
    let mut m = Mesh::default();
    for row in 0..rows {
        for k in 0..n {
            let (p, c) = pts[row * n + k];
            let du = at(row, k + 1) - at(row, k + n - 1);
            let dv = at((row + 1).min(rows - 1), k) - at(row.saturating_sub(1), k);
            let mut nn = du.cross(dv).normalize_or(Vec3::Y);
            if nn.dot(p - vec3(p.x.clamp(tail + 1.45, 5.6), 1.9, 0.0)) < 0.0 {
                nn = -nn;
            }
            m.vert(p, nn, c);
        }
    }
    for row in 0..rows as u32 - 1 {
        for k in 0..n as u32 {
            let (a, b, n) = (row * n as u32 + k, row * n as u32 + (k + 1) % n as u32, n as u32);
            m.quad(a, b, b + n, a + n);
        }
    }
    m
}

/// One tyre with a bright hub, outer face towards +z.
pub fn wheel() -> Mesh {
    let mut m = Mesh::default();
    let rubber = [0.018, 0.018, 0.02, 0.9];
    let steel = [0.62, 0.63, 0.66, 0.22];
    let shade = [0.10, 0.10, 0.11, 0.5];
    let r = WHEEL_R;
    m.lathe(
        Vec3::ZERO,
        &[
            (0.30, -0.15, rubber),
            (r - 0.04, -0.15, rubber),
            (r, -0.11, rubber),
            (r, 0.11, rubber),
            (r - 0.04, 0.15, rubber),
            (0.33, 0.155, rubber),
            (0.315, 0.13, steel),
            (0.29, 0.12, steel),
            (0.265, 0.02, steel),
            (0.17, 0.015, steel),
            (0.15, 0.07, steel),
            (0.09, 0.085, shade),
            (0.0, 0.085, shade),
        ],
        40,
    );
    for k in 0..10 {
        let (s, c) = (k as f32 / 10.0 * std::f32::consts::TAU).sin_cos();
        m.rbox(vec3(c * 0.215, s * 0.215, 0.03), vec3(0.03, 0.03, 0.04), 0.008, 0.0, shade);
    }
    m
}

/// What a group of identical places shares: kind, width and which wall it is on.
pub type Variant = (Kind, i32, bool);
pub fn variant(p: &Place) -> Variant {
    (p.kind, (p.width * 100.0) as i32 + if p.window { 0 } else { 1000 }, p.z > 0.0)
}

/// One seat, berth or suite, standing at the origin and facing +x.
pub fn place(p: &Place) -> Mesh {
    let mut m = Mesh::default();
    let w = p.width;
    let out = p.z.signum(); // towards the window
    match p.kind {
        Kind::Recliner => {
            m.rbox(vec3(0.0, 0.17, 0.0), vec3(0.36, 0.3, w * 0.6), 0.02, 0.0, DARK);
            m.rbox(vec3(0.03, 0.42, 0.0), vec3(0.52, 0.17, w - 0.07), 0.06, 0.06, F);
            m.rbox(vec3(0.27, 0.36, 0.0), vec3(0.11, 0.2, w - 0.08), 0.05, 0.25, F);
            m.rbox(vec3(-0.29, 0.77, 0.0), vec3(0.15, 0.74, w - 0.07), 0.06, 0.2, F);
            for s in [-1.0, 1.0] {
                m.rbox(vec3(-0.26, 0.78, s * (w / 2.0 - 0.055)), vec3(0.19, 0.66, 0.06), 0.028, 0.2, F);
                m.rbox(vec3(0.0, 0.62, s * (w / 2.0 - 0.02)), vec3(0.42, 0.05, 0.045), 0.02, 0.0, DARK);
                m.rbox(vec3(-0.12, 0.45, s * (w / 2.0 - 0.02)), vec3(0.09, 0.32, 0.03), 0.012, 0.0, DARK);
            }
            m.rbox(vec3(-0.35, 1.13, 0.0), vec3(0.12, 0.2, w - 0.16), 0.05, 0.2, LINEN);
            m.rbox(vec3(-0.40, 1.245, 0.0), vec3(0.03, 0.022, w - 0.2), 0.01, 0.2, [1.0, 1.0, 1.0, STATUS]);
            m.rbox(vec3(-0.39, 0.72, 0.0), vec3(0.025, 0.62, w - 0.1), 0.01, 0.2, DARK);
            m.screen(-0.475, 0.98, 0.0, 0.25, 0.15, -1.0);
            m.rbox(vec3(-0.02, 1.02, 0.0), vec3(0.62, 0.03, w - 0.05), 0.014, 0.0, [1.0, 1.0, 1.0, TILE]);
        }
        Kind::Berth | Kind::Suite => {
            let suite = p.kind == Kind::Suite;
            let panel = if suite { WALNUT } else { CREAM };
            let head = if p.deck == 0 { UPPER_BASE - LOWER_BASE - 0.1 } else { 1.24 };
            m.rbox(vec3(0.0, -0.02, 0.0), vec3(1.92, 0.13, w), 0.02, 0.0, panel);
            // quilted mattress
            for k in 0..6 {
                m.rbox(vec3(-0.765 + k as f32 * 0.306, 0.115, 0.0), vec3(0.312, 0.15, w - 0.05), 0.05, 0.0, LINEN);
            }
            m.rbox(vec3(-0.74, 0.25, 0.0), vec3(0.3, 0.13, w - 0.13), 0.06, 0.18, [0.93, 0.91, 0.87, 0.95]);
            for k in 0..4 {
                let k = k as f32;
                m.rbox(vec3(0.68 - k * 0.012, 0.215 + k * 0.042, 0.0), vec3(0.34 - k * 0.015, 0.048, w - 0.14), 0.022, 0.0, F);
            }
            // wall at the foot, with the screen on it
            m.rbox(vec3(0.945, head / 2.0 - 0.02, 0.0), vec3(0.028, head + 0.06, w), 0.008, 0.0, panel);
            m.screen(0.915, 0.72, 0.0, if suite { 0.62 } else { 0.36 }, if suite { 0.35 } else { 0.21 }, -1.0);
            m.rbox(vec3(0.915, 0.36, out * w * 0.32), vec3(0.03, 0.05, 0.09), 0.01, 0.0, DARK);
            let edge = -out * (w / 2.0 - 0.012);
            let on_aisle = !p.window || w > 0.55;
            if on_aisle {
                m.rbox(vec3(0.0, -0.02, edge - out * 0.012), vec3(1.7, 0.012, 0.014), 0.005, 0.0, [1.0, 1.0, 1.0, STATUS]);
                m.rbox(vec3(-0.45, 0.13, edge), vec3(0.85, 0.17, 0.022), 0.01, 0.0, panel);
                if suite {
                    // sliding door, left half open
                    m.rbox(
                        vec3(-0.47, head / 2.0, edge - out * 0.02),
                        vec3(0.94, head, 0.03),
                        0.01,
                        0.0,
                        [0.30, 0.155, 0.075, CURTAIN + 0.5],
                    );
                    m.rbox(vec3(-0.06, head * 0.45, edge - out * 0.045), vec3(0.03, 0.24, 0.03), 0.01, 0.0, [0.75, 0.6, 0.35, 0.25]);
                } else {
                    m.curtain(-0.94, 0.42, 0.06, head - 0.05, edge);
                }
                m.rbox(vec3(0.0, head - 0.035, edge), vec3(1.9, 0.024, 0.024), 0.01, 0.0, DARK);
            }
            m.rbox(vec3(-0.02, 0.36, 0.0), vec3(1.76, 0.03, w - 0.05), 0.014, 0.0, [1.0, 1.0, 1.0, TILE]);
        }
    }
    m
}

/// The fixed parts of a coach: floor, steps, ceiling, racks, driver's place and the chassis under it.
pub fn cabin(layout: Layout, body: Body, accent: u32) -> Mesh {
    let mut m = Mesh::default();
    let (tail, axles) = (body.tail(), shape(body).axles);
    let raised = layout.raised();
    let top = if raised { 3.62 } else { 3.32 };
    let az = layout.aisle();
    let accent = rgb(accent);
    let glow = [accent.x, accent.y, accent.z, GLOW];
    let warm = [1.0, 0.72, 0.42, GLOW];
    let floor = if layout == Layout::Suites { WALNUT } else { OAK };
    let grey = [0.05, 0.05, 0.055, 0.7];

    m.bx(vec3(tail + 0.2, 0.93, -1.22), vec3(5.15, FLOOR, 1.22), floor);
    m.bx(vec3(5.15, 0.93, -1.22), vec3(6.95, FLOOR, 0.12), grey);
    m.bx(vec3(6.38, 0.40, 0.12), vec3(6.95, FLOOR, 1.16), grey);
    for (k, y) in [0.42f32, 0.70].into_iter().enumerate() {
        let z = 0.76 - k as f32 * 0.34;
        m.bx(vec3(5.17, y - 0.05, z - 0.02), vec3(6.36, y, z + 0.40), grey);
        m.bx(vec3(5.25, y - 0.012, z + 0.375), vec3(6.27, y + 0.006, z + 0.392), glow);
        m.bx(vec3(5.17, y, z - 0.03), vec3(6.36, y + 0.3, z - 0.01), grey);
    }
    // chassis, kept clear of the wheels
    m.bx(vec3(tail + 0.35, 0.36, -0.82), vec3(5.0, 0.93, 0.82), grey);
    for (a, b) in [(axles[1] + 0.75, 3.3), (tail + 0.45, axles[2] - 0.8)] {
        m.bx(vec3(a, 0.34, -1.2), vec3(b, 0.92, 1.2), grey);
    }

    // rear wall and the pantry in front of it
    let last = data::places(layout, body).iter().map(|p| p.x - if p.kind == Kind::Recliner { 0.65 } else { 1.02 }).fold(5.0, f32::min);
    for s in [-1.0f32, 1.0] {
        let inner = az + s * 0.36;
        m.bx(vec3(last - 0.06, FLOOR, inner), vec3(last, top, s * 1.2), CREAM);
        if last - tail > 1.6 {
            m.bx(vec3((tail + 0.4).max(last - 1.7), FLOOR, inner), vec3(last - 0.06, FLOOR + 0.9, s * 1.2), CREAM);
        }
    }
    m.bx(vec3(tail + 0.25, FLOOR, -1.2), vec3(tail + 0.33, 2.2, 1.2), CREAM);

    // ceiling with a light trough over the aisle
    let trim = [0.55, 0.47, 0.41, 0.8];
    m.bx(vec3(tail + 0.35, top, -1.17), vec3(6.2, top + 0.03, 1.17), trim);
    for s in [-0.17f32, 0.17] {
        m.bx(vec3(tail + 0.45, top - 0.02, az + s - 0.012), vec3(4.9, top - 0.004, az + s + 0.012), warm);
    }
    let mut x = tail + 1.95;
    while x < 5.2 {
        m.rbox(vec3(x, top - 0.012, az), vec3(0.16, 0.024, 0.16), 0.01, 0.0, warm);
        x += 1.92;
    }
    if !raised {
        for s in [-1.0f32, 1.0] {
            let back = tail + 1.05;
            m.rbox(vec3((back + 4.6) / 2.0, FLOOR + 1.86, s * 1.0), vec3(4.6 - back, 0.2, 0.42), 0.06, 0.0, CREAM);
            m.bx(vec3(back + 0.1, FLOOR + 1.755, s * 0.80 - 0.012), vec3(4.6, FLOOR + 1.77, s * 0.80 + 0.012), glow);
            for x in (0..11).map(|r| 4.1 - r as f32 * 0.98).filter(|x| *x > back + 0.2) {
                m.rbox(vec3(x, FLOOR + 1.755, s * 0.98), vec3(0.2, 0.02, 0.12), 0.008, 0.0, DARK);
            }
        }
    }

    // driver
    let seat = [0.06, 0.06, 0.07, 0.8];
    m.bx(vec3(5.0, FLOOR, -1.2), vec3(5.06, FLOOR + 1.15, -0.12), CREAM);
    m.rbox(vec3(5.75, 1.35, -0.68), vec3(0.5, 0.16, 0.5), 0.05, 0.0, seat);
    m.rbox(vec3(5.5, 1.75, -0.68), vec3(0.14, 0.75, 0.48), 0.05, 0.12, seat);
    m.rbox(vec3(5.75, 1.13, -0.68), vec3(0.3, 0.28, 0.3), 0.02, 0.0, seat);
    m.rbox(vec3(6.72, 1.42, -0.25), vec3(0.5, 0.42, 1.9), 0.1, 0.0, DARK);
    m.rbox(vec3(6.45, 1.68, -0.68), vec3(0.05, 0.12, 0.42), 0.02, 0.4, DARK);
    m.rbox(vec3(6.42, 1.69, -0.68), vec3(0.012, 0.08, 0.36), 0.004, 0.4, [0.35, 0.75, 1.0, GLOW]);
    // steering wheel: a ring of short bars
    for k in 0..24 {
        let (s, co) = (k as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
        let (u, v) = (co * 0.22, s * 0.22);
        m.rbox(vec3(6.24 - u * 0.75, 1.72 + u * 0.66, -0.68 + v), vec3(0.035, 0.035, 0.062), 0.015, 0.0, DARK);
    }
    m.rbox(vec3(6.34, 1.62, -0.68), vec3(0.24, 0.04, 0.05), 0.015, -0.7, DARK);
    m
}

/// Everything bolted to the outside: mirrors, side markers and whatever the model carries on its roof and ends.
pub fn trim(body: Body, raised: bool) -> Mesh {
    const SILVER: Col = [0.55, 0.56, 0.58, 0.26];
    const WHITE: Col = [0.66, 0.67, 0.67, 0.45];
    const GLASS: Col = [0.02, 0.024, 0.032, 0.08];
    const WARM: Col = [1.0, 0.80, 0.50, GLOW];
    let mut m = Mesh::default();
    let (like, tail) = (shape(body), body.tail());
    let top = |x: f32| roof(x, body, raised) + 0.04;
    let upright = like.face == 1;
    let h = roof(6.8, body, raised).min(3.7);
    let fore = (0.62 - like.rake) * 0.7;
    for s in [-1.0f32, 1.0] {
        if upright {
            for y in [2.72, 2.16] {
                m.rbox(vec3(7.2, y, s * 1.42), vec3(0.05, 0.04, 0.36), 0.015, 0.0, DARK);
            }
            m.rbox(vec3(7.22, 2.44, s * 1.58), vec3(0.08, 0.6, 0.2), 0.03, 0.0, DARK);
        } else {
            m.rbox(vec3(7.18 + fore, h - 0.42, s * 1.22), vec3(0.5, 0.05, 0.05), 0.02, -0.25, DARK);
            m.rbox(vec3(7.42 + fore, h - 0.78, s * 1.27), vec3(0.09, 0.62, 0.2), 0.04, 0.0, DARK);
        }
        for x in [-6.2, -5.4, -2.2, 0.0, 1.9, 5.0] {
            if x > tail + 0.5 && like.axles.iter().all(|a| (a - x).abs() > 0.8) {
                m.rbox(vec3(x, 0.66, s * 1.278), vec3(0.13, 0.055, 0.014), 0.006, 0.0, [1.0, 0.36, 0.06, GLOW]);
            }
        }
    }
    // roof air conditioner with its fans
    let pod = |m: &mut Mesh, x: f32, len: f32, wide: f32| {
        m.rbox(vec3(x, top(x) + 0.09, 0.0), vec3(len, 0.24, wide), 0.09, 0.0, WHITE);
        for k in [-0.3f32, 0.3] {
            m.rbox(vec3(x + k * len, top(x) + 0.212, 0.0), vec3(len * 0.34, 0.012, wide * 0.6), 0.005, 0.0, DARK);
        }
    };
    let ladder = |m: &mut Mesh| {
        for z in [0.42, 0.82] {
            m.rbox(vec3(tail - 0.06, (1.1 + top(tail)) / 2.0, z), vec3(0.035, top(tail) - 0.9, 0.035), 0.015, 0.0, SILVER);
        }
        for k in 0..7 {
            m.rbox(vec3(tail - 0.06, 1.2 + k as f32 * 0.33, 0.62), vec3(0.028, 0.028, 0.4), 0.012, 0.0, SILVER);
        }
    };
    // luggage rack from `a` to `b`, with bags under a net
    let rack = |m: &mut Mesh, a: f32, b: f32| {
        let (mid, y) = ((a + b) / 2.0, top(a).max(top(b)));
        for z in [-1.0f32, 1.0] {
            m.rbox(vec3(mid, y + 0.27, z), vec3(b - a, 0.035, 0.035), 0.015, 0.0, SILVER);
            let posts = ((b - a) / 0.9).round();
            for k in 0..=posts as usize {
                m.rbox(vec3(a + (b - a) * k as f32 / posts, y + 0.12, z), vec3(0.03, 0.32, 0.03), 0.012, 0.0, SILVER);
            }
        }
        for x in [a, b] {
            m.rbox(vec3(x, y + 0.27, 0.0), vec3(0.035, 0.035, 2.0), 0.015, 0.0, SILVER);
        }
        let mut x = a;
        while x <= b {
            m.rbox(vec3(x, y + 0.02, 0.0), vec3(0.05, 0.03, 2.0), 0.01, 0.0, SILVER);
            x += 0.45;
        }
        let bags: [Col; 5] =
            [[0.20, 0.07, 0.04, 0.8], [0.04, 0.08, 0.17, 0.7], [0.22, 0.17, 0.09, 0.9], [0.05, 0.12, 0.08, 0.8], [0.24, 0.05, 0.05, 0.7]];
        let mut rng = data::Rng(7);
        let mut x = a + 0.55;
        while x < b - 0.5 {
            for z in [-0.5f32, 0.45] {
                let size = vec3(0.6 + 0.3 * rng.roll() as f32, 0.24 + 0.22 * rng.roll() as f32, 0.6 + 0.25 * rng.roll() as f32);
                m.rbox(vec3(x, y + 0.04 + size.y / 2.0, z), size, 0.07, 0.0, bags[(rng.roll() * 5.0) as usize % 5]);
            }
            x += 1.0;
        }
    };
    match body {
        Body::Tourer => {}
        Body::Express => pod(&mut m, -0.6, 2.9, 1.7),
        Body::Double => {
            for x in [-5.6, -0.5] {
                m.rbox(vec3(x, top(x) + 0.01, 0.0), vec3(1.0, 0.05, 1.0), 0.02, 0.0, DARK);
            }
        }
        Body::Sleeper => {
            pod(&mut m, -3.3, 2.4, 1.6);
            pod(&mut m, 1.7, 2.4, 1.6);
            ladder(&mut m);
        }
        Body::Highway => {
            rack(&mut m, tail + 0.5, 3.4);
            ladder(&mut m);
            // peak over the windscreen
            m.rbox(vec3(7.56, top(7.3) - 0.14, 0.0), vec3(0.42, 0.04, 2.2), 0.015, -0.28, DARK);
            m.rbox(vec3(7.5, 0.5, 0.0), vec3(0.16, 0.2, 2.4), 0.07, 0.0, SILVER);
        }
        Body::Electric => {
            for (x, len) in [(-3.0, 4.6), (2.2, 3.8)] {
                m.rbox(vec3(x, top(x) + 0.07, 0.0), vec3(len, 0.24, 1.86), 0.11, 0.0, WHITE);
                m.rbox(vec3(x, top(x) + 0.192, 0.0), vec3(len - 0.6, 0.012, 1.3), 0.005, 0.0, GLASS);
            }
            m.rbox(vec3(5.0, top(5.0) + 0.06, 0.0), vec3(0.34, 0.16, 0.05), 0.02, -0.3, DARK);
        }
        Body::Midi => pod(&mut m, 1.9, 1.8, 1.4),
        Body::Panorama => {
            for k in 0..4 {
                let x = -3.3 + k as f32 * 2.1;
                m.rbox(vec3(x, top(x) + 0.004, 0.0), vec3(1.95, 0.03, 1.5), 0.012, 0.0, GLASS);
            }
            m.rbox(vec3(-5.7, top(-5.7) + 0.05, 0.0), vec3(0.9, 0.16, 1.5), 0.06, 0.0, WHITE);
        }
        Body::Hill => {
            rack(&mut m, tail + 0.5, 1.6);
            // the spare hangs on the back
            let spare = wheel();
            let first = m.v.len() as u32 / 10;
            for v in spare.v.chunks(10) {
                m.vert(vec3(tail - 0.18 - v[2], 1.62 + v[1], -0.25 + v[0]), vec3(-v[5], v[4], v[3]), [v[6], v[7], v[8], v[9]]);
            }
            m.i.extend(spare.i.iter().map(|i| first + i));
            for y in [0.55, 0.86, 1.17] {
                m.rbox(vec3(7.72, y, 0.0), vec3(0.06, 0.06, 1.9), 0.028, 0.0, SILVER);
            }
            for z in [-0.95f32, -0.4, 0.4, 0.95] {
                m.rbox(vec3(7.72, 0.86, z), vec3(0.055, 0.72, 0.055), 0.025, 0.0, SILVER);
                m.rbox(vec3(7.0, top(7.0) + 0.1, z * 0.85), vec3(0.12, 0.17, 0.2), 0.04, 0.0, DARK);
                m.rbox(vec3(7.065, top(7.0) + 0.1, z * 0.85), vec3(0.012, 0.12, 0.15), 0.004, 0.0, WARM);
            }
        }
        Body::Aero => {
            for x in [-1.3, -0.1, 1.1] {
                m.rbox(vec3(x, top(x) + 0.004, 0.0), vec3(1.1, 0.03, 1.4), 0.012, 0.0, GLASS);
            }
            m.rbox(vec3(tail + 0.42, top(tail + 0.4) + 0.26, 0.0), vec3(0.7, 0.05, 2.1), 0.022, 0.12, DARK);
            for z in [-0.7, 0.7] {
                m.rbox(vec3(tail + 0.5, top(tail + 0.5) + 0.11, z), vec3(0.34, 0.3, 0.04), 0.015, 0.0, DARK);
            }
        }
    }
    m
}

/// Solid letters from the typeface's own outlines, one mesh each, `height` metres tall.
/// Returns (mesh, x offset of its centre) with the word centred on 0, and the word's width.
pub fn letters(font: &ttf_parser::Face, word: &str, height: f32, depth: f32) -> (Vec<(Mesh, f32)>, f32) {
    struct Pen {
        done: Vec<Vec<Vec2>>,
        cur: Vec<Vec2>,
    }
    impl Pen {
        fn curve(&mut self, f: impl Fn(f32) -> Vec2) {
            (1..=7).for_each(|k| self.cur.push(f(k as f32 / 7.0)));
        }
        fn last(&self) -> Vec2 {
            self.cur.last().copied().unwrap_or_default()
        }
    }
    impl ttf_parser::OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.cur = vec![vec2(x, y)];
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.cur.push(vec2(x, y));
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let (a, b, c) = (self.last(), vec2(x1, y1), vec2(x, y));
            self.curve(|t| a.lerp(b, t).lerp(b.lerp(c, t), t));
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (a, b, c, d) = (self.last(), vec2(x1, y1), vec2(x2, y2), vec2(x, y));
            self.curve(|t| {
                let (p, q, r) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
                p.lerp(q, t).lerp(q.lerp(r, t), t)
            });
        }
        fn close(&mut self) {
            let mut c = std::mem::take(&mut self.cur);
            c.dedup_by(|a, b| a.distance(*b) < 0.5);
            if c.len() > 1 && c[0].distance(c[c.len() - 1]) < 0.5 {
                c.pop();
            }
            if c.len() > 2 {
                self.done.push(c);
            }
        }
    }
    let area = |c: &[Vec2]| (0..c.len()).map(|k| c[k].perp_dot(c[(k + 1) % c.len()])).sum::<f32>() / 2.0;
    let scale = height / font.capital_height().unwrap_or(font.ascender()) as f32;
    let gap = 0.035 * height;
    let mut out = Vec::new();
    let mut x = 0.0;
    for ch in word.chars() {
        let Some(id) = font.glyph_index(ch) else { continue };
        let adv = font.glyph_hor_advance(id).unwrap_or(0) as f32 * scale;
        let mut pen = Pen { done: vec![], cur: vec![] };
        font.outline_glyph(id, &mut pen);
        // TrueType outlines wind opposite ways for solids and holes; the biggest one is solid
        let mut loops: Vec<Vec<Vec2>> = pen.done;
        loops.sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
        let mut m = Mesh::default();
        let c = [1.0, 1.0, 1.0, 0.18];
        let place = |p: Vec2, z: f32| vec3(p.x * scale - adv / 2.0, p.y * scale, z);
        if let Some(sign) = loops.first().map(|l| area(l).signum()) {
            let (solids, holes): (Vec<_>, Vec<_>) = loops.iter().partition(|l| area(l).signum() == sign);
            for (k, solid) in solids.iter().enumerate() {
                let mut flat: Vec<Vec2> = solid.to_vec();
                let mut starts = Vec::new();
                if k == 0 {
                    for h in &holes {
                        starts.push(flat.len());
                        flat.extend_from_slice(h);
                    }
                }
                let coords: Vec<f64> = flat.iter().flat_map(|p| [p.x as f64, p.y as f64]).collect();
                let tri = earcutr::earcut(&coords, &starts, 2).unwrap_or_default();
                for (z, n) in [(depth / 2.0, Vec3::Z), (-depth / 2.0, -Vec3::Z)] {
                    let first = m.v.len() as u32 / 10;
                    flat.iter().for_each(|&p| {
                        m.vert(place(p, z), n, c);
                    });
                    m.i.extend(tri.iter().map(|&t| first + t as u32));
                }
            }
            for l in &loops {
                for k in 0..l.len() {
                    let (a, b) = (l[k], l[(k + 1) % l.len()]);
                    let d = (b - a).normalize_or(Vec2::X) * sign;
                    let n = vec3(d.y, -d.x, 0.0);
                    let q = [(a, 1.0), (b, 1.0), (b, -1.0), (a, -1.0)].map(|(p, s)| m.vert(place(p, s * depth / 2.0), n, c));
                    m.quad(q[0], q[1], q[2], q[3]);
                }
            }
        }
        out.push((m, x + adv / 2.0));
        x += adv + gap;
    }
    let width = x - gap;
    for l in &mut out {
        l.1 -= width / 2.0;
    }
    (out, width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::places;

    fn check(m: &Mesh, what: &str) {
        assert!(!m.i.is_empty() && m.i.len().is_multiple_of(3), "{what}");
        assert!(m.v.iter().all(|f| f.is_finite()), "{what}: not finite");
        assert!(m.i.iter().all(|&i| (i as usize) < m.v.len() / 10), "{what}: index out of range");
        for v in m.v.chunks(10) {
            let l = vec3(v[3], v[4], v[5]).length();
            assert!((l - 1.0).abs() < 0.01, "{what}: normal length {l}");
        }
    }

    #[test]
    fn meshes_are_sound() {
        for b in Body::ALL {
            for raised in [false, true] {
                check(&shell(b, raised), b.name());
                check(&trim(b, raised), b.name());
            }
        }
        check(&wheel(), "wheel");
        for l in Layout::ALL {
            check(&cabin(l, Body::Tourer, 0xffffff), l.key());
            for p in places(l, Body::Tourer) {
                check(&place(&p), &p.label);
            }
        }
        let font = ttf_parser::Face::parse(crate::FONT, 0).unwrap();
        for name in ["ORION", "ABCDEFGHI", "JKLMNOPQR", "STUVWXYZ0", "123456789"] {
            let (l, w) = letters(&font, name, 11.0, 2.2);
            assert_eq!(l.len(), name.len());
            assert!(w > 5.0);
            l.iter().for_each(|(m, _)| check(m, name));
        }
    }

    #[test]
    fn cabin_stays_inside_the_shell() {
        for (b, l) in Body::ALL.into_iter().flat_map(|b| Layout::ALL.map(|l| (b, l))).filter(|(b, l)| b.fits(*l)) {
            for v in cabin(l, b, 0xffffff).v.chunks(10) {
                assert!(v[2].abs() < HALF_WID && v[0] < NOSE && v[0] > b.tail(), "{b:?} {l:?} at {:?}", &v[..3]);
                assert!(v[1] < roof(v[0], b, l.raised()), "{b:?} {l:?} pokes through the roof at {:?}", &v[..3]);
            }
        }
    }

    /// Seen from above, no part of the skin may fold back over itself, and the wheels sit under the body.
    #[test]
    fn bodies_are_well_shaped() {
        for b in Body::ALL {
            let s = shape(b);
            assert!(s.axles[2] - WHEEL_R > b.tail() + 0.8 && s.axles[1] >= s.axles[2], "{b:?} axles");
            assert!(1.5 * s.rake / 1.1 < 1.0, "{b:?} nose folds");
            // the name keeps clear of the wheel arches and the glass
            let foot = s.sign[2] > 1.15 || (s.sign[0] > s.axles[1] + 0.64 && s.sign[0] + s.sign[1] < s.axles[0] - 0.64);
            assert!(foot && s.sign[2] + s.sign[1] * 0.102 < s.glass[0] - 0.09, "{b:?} name");
            for r in [false, true] {
                assert!(s.glass[1].max(s.glass[3]) + raise(r) + 0.1 < roof(-1.0, b, r) - s.edge * 0.5, "{b:?} glass meets the roof");
            }
        }
    }
}
