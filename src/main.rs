//! Book a seat on an overnight coach in 3D. One small store holds the current stage; the page (`ui`)
//! and the 3D (`scene`) both follow it. The other pages (`pages`, `console`) have no 3D.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod api;
mod console;
mod gpu;
mod map;
mod mesh;
mod pages;
mod scene;
mod shaders;
mod ui;

use api::Ui;
use data::{MAX_PICKS, Place, Route, Trip};
use leptos::prelude::*;
pub(crate) use moonberth_shared as data;
use std::time::Duration;

pub static FONT: &[u8] = include_bytes!("../assets/fonts/anton.ttf");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Loading,
    Showroom,
    Entering,
    Cabin,
    Seat,
    Checkout,
    Paying,
    Ticket,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Early,
    Cheap,
    Loved,
}

#[derive(Clone, Copy)]
pub struct App {
    pub ui: Ui,
    pub stage: RwSignal<Stage>,
    pub routes: RwSignal<Vec<Route>>,
    /// Which route and which day (0 is today).
    pub route: RwSignal<usize>,
    pub night: RwSignal<i64>,
    /// Everything on sale for them, from every agency; `None` while asking.
    pub found: RwSignal<Option<Vec<Trip>>>,
    pub sort: RwSignal<Sort>,
    /// Only sleepers, or only seaters.
    pub beds: RwSignal<Option<bool>>,
    pub list: Memo<Vec<Trip>>,
    /// The trip on stage, by id.
    pub coach: RwSignal<i64>,
    pub now: Memo<Trip>,
    /// Which way the last swipe went.
    pub dir: RwSignal<i32>,
    pub moving: RwSignal<bool>,
    pub top: RwSignal<bool>,
    pub deck: RwSignal<usize>,
    /// 0 at the back of the aisle, 1 at the front.
    pub aisle: RwSignal<f64>,
    pub seat: RwSignal<Option<usize>>,
    pub picks: RwSignal<Vec<usize>>,
    pub tip: RwSignal<Option<(usize, f64, f64)>>,
    /// Fade to black, and a counter that tells the scene to jump rather than walk.
    pub dip: RwSignal<bool>,
    pub cut: RwSignal<u32>,
    pub no_3d: RwSignal<bool>,
    pub places: Memo<Vec<Place>>,
    /// Labels sold on the trip on stage.
    pub gone: RwSignal<Vec<String>>,
    pub booked: Memo<Vec<bool>>,
}

/// What stands in the showroom when nothing is on sale: our own bus, not bookable.
fn stand_in() -> Trip {
    Trip { agency: "Moonberth".into(), name: "MOONBERTH".into(), livery: 2, ..Default::default() }
}

impl App {
    fn new(ui: Ui) -> Self {
        let (coach, found) = (RwSignal::new(0), RwSignal::new(None::<Vec<Trip>>));
        let (sort, beds, gone) = (RwSignal::new(Sort::Early), RwSignal::new(None::<bool>), RwSignal::new(vec![]));
        let list = Memo::new(move |_| {
            let mut v = found.get().unwrap_or_default();
            v.retain(|t| beds.get().is_none_or(|b| b == t.layout.sleeps()));
            match sort.get() {
                Sort::Early => v.sort_by_key(|t| t.depart_at),
                Sort::Cheap => v.sort_by_key(Trip::from_price),
                Sort::Loved => v.sort_by(|a, b| b.rating.unwrap_or(0.0).total_cmp(&a.rating.unwrap_or(0.0))),
            }
            v
        });
        let now = Memo::new(move |_| {
            // a filter never swaps the bus you are looking at
            found.with(|f| f.as_ref().and_then(|f| f.iter().find(|t| t.id == coach.get()).cloned())).unwrap_or_else(stand_in)
        });
        let places = Memo::new(move |_| now.with(|t| data::places(t.layout, t.body)));
        App {
            ui,
            stage: RwSignal::new(Stage::Loading),
            routes: RwSignal::new(vec![]),
            route: RwSignal::new(0),
            night: RwSignal::new(1),
            found,
            sort,
            beds,
            list,
            coach,
            now,
            dir: RwSignal::new(1),
            moving: RwSignal::new(false),
            top: RwSignal::new(false),
            deck: RwSignal::new(0),
            aisle: RwSignal::new(1.0),
            seat: RwSignal::new(None),
            picks: RwSignal::new(vec![]),
            tip: RwSignal::new(None),
            dip: RwSignal::new(false),
            cut: RwSignal::new(0),
            no_3d: RwSignal::new(false),
            places,
            gone,
            booked: Memo::new(move |_| gone.with(|g| places.with(|v| v.iter().map(|p| g.contains(&p.label)).collect()))),
        }
    }
    pub fn say(&self, text: impl Into<String>) {
        self.ui.say(text);
    }
    /// Midnight of the chosen day.
    pub fn day(&self) -> i64 {
        api::now() + self.night.get() * data::DAY
    }
    pub fn route_name(&self, id: i64) -> String {
        self.routes
            .with_untracked(|r| r.iter().find(|r| r.id == id).map_or("Every road".into(), |r| format!("{} → {}", r.from_name, r.to_name)))
    }
    /// The first load: routes, then what's on sale.
    pub async fn begin(&self) {
        match api::get::<Vec<Route>>("/routes").await {
            Ok(r) => {
                let home = r.iter().position(|r| r.from == "BLR" && r.to == "GOI").unwrap_or(0);
                self.routes.set(r);
                self.route.set(home);
                self.ask().await;
            }
            Err(e) => {
                self.found.set(Some(vec![]));
                self.say(e);
            }
        }
    }
    async fn ask(&self) {
        let Some(route) = self.routes.with_untracked(|r| r.get(self.route.get_untracked()).map(|r| r.id)) else { return };
        let key = data::date_key(api::now() + self.night.get_untracked() * data::DAY);
        let asked = (self.route.get_untracked(), self.night.get_untracked());
        let got = api::get::<Vec<Trip>>(&format!("/search?route={route}&date={key}")).await;
        // a slow answer to an earlier question
        if asked != (self.route.get_untracked(), self.night.get_untracked()) {
            return;
        }
        let trips = got.unwrap_or_else(|e| {
            self.say(e);
            vec![]
        });
        let first = trips.iter().find(|t| t.id == self.coach.get_untracked()).or(trips.first()).map_or(0, |t| t.id);
        batch(|| {
            self.found.set(Some(trips));
            self.change_coach(first);
        });
    }
    /// Which seats are gone, asked again whenever it matters.
    pub fn look(&self) {
        let (a, id) = (*self, self.coach.get_untracked());
        if id == 0 {
            return a.gone.set(vec![]);
        }
        leptos::task::spawn_local(async move {
            if let Ok(gone) = api::get::<Vec<String>>(&format!("/trips/{id}")).await
                && a.coach.get_untracked() == id
            {
                a.places.with_untracked(|p| a.picks.update(|v| v.retain(|&i| !gone.contains(&p[i].label))));
                a.gone.set(gone);
            }
        });
    }

    /// The showroom is ready behind the white: lift it and let the logo fly.
    pub fn arrive(&self) {
        self.stage.set(Stage::Showroom);
        ui::lift_loader();
    }
    pub fn show(&self, coach: i64) {
        let now = self.coach.get_untracked();
        if coach == now || self.moving.get_untracked() || self.stage.get_untracked() != Stage::Showroom {
            return;
        }
        let at = |id| self.list.with_untracked(|l| l.iter().position(|t| t.id == id));
        self.dir.set(if at(coach) > at(now) { 1 } else { -1 });
        self.change_coach(coach);
    }
    pub fn swipe(&self, dir: i32) {
        if self.moving.get_untracked() || self.stage.get_untracked() != Stage::Showroom {
            return;
        }
        let next = self.list.with_untracked(|l| {
            let at = l.iter().position(|t| t.id == self.coach.get_untracked()).map_or(0, |i| i as i32 + dir);
            (l.len() > 1).then(|| l[at.rem_euclid(l.len() as i32) as usize].id)
        });
        if let Some(id) = next {
            self.dir.set(dir);
            self.change_coach(id);
        }
    }
    fn change_coach(&self, coach: i64) {
        let same = coach == self.coach.get_untracked();
        batch(|| {
            self.picks.set(vec![]);
            self.seat.set(None);
            self.tip.set(None);
            self.deck.set(0);
            if !same {
                self.gone.set(vec![]);
                self.coach.set(coach);
            }
        });
        self.look();
    }
    /// A new route or day is a new search.
    pub fn change_trip(&self, route: usize, night: i64) {
        batch(|| {
            self.picks.set(vec![]);
            self.route.set(route);
            self.night.set(night);
            self.found.set(None);
        });
        let a = *self;
        leptos::task::spawn_local(async move { a.ask().await });
    }
    pub fn enter(&self) {
        if !self.moving.get_untracked() && self.stage.get_untracked() == Stage::Showroom && self.coach.get_untracked() != 0 {
            self.look();
            self.top.set(false);
            self.stage.set(Stage::Entering);
            if self.no_3d.get_untracked() {
                self.stage.set(Stage::Cabin);
            }
        }
    }
    pub fn sit(&self, place: usize) {
        if self.stage.get_untracked() != Stage::Cabin {
            return;
        }
        if self.booked.with_untracked(|b| b[place]) {
            return self.say("That one is booked. The green ones are free.");
        }
        self.tip.set(None);
        self.seat.set(Some(place));
        self.stage.set(Stage::Seat);
    }
    pub fn stand(&self) {
        self.seat.set(None);
        self.stage.set(Stage::Cabin);
    }
    /// Add the seat we are in. False when the limit is reached.
    pub fn pick(&self) -> bool {
        let Some(s) = self.seat.get_untracked() else { return false };
        let full = self.picks.with_untracked(|p| p.len() >= MAX_PICKS && !p.contains(&s));
        if full {
            self.say("Six seats is the most in one booking.");
        } else {
            self.picks.update(|p| {
                if !p.contains(&s) {
                    p.push(s)
                }
            });
        }
        !full
    }
    /// Cut to another stage behind a short dip to black.
    pub fn dip_to(&self, stage: Stage, coach: Option<i64>) {
        let app = *self;
        if app.dip.get_untracked() {
            return;
        }
        app.dip.set(true);
        set_timeout(
            move || {
                if let Some(c) = coach {
                    app.change_coach(c);
                }
                batch(|| {
                    app.tip.set(None);
                    app.seat.set(None);
                    app.moving.set(false);
                    app.stage.set(stage);
                    app.cut.update(|c| *c += 1);
                });
                set_timeout(move || app.dip.set(false), Duration::from_millis(140));
            },
            Duration::from_millis(400),
        );
    }
}

fn main() {
    console_error_panic_hook::set_once();
    let path = window().location().pathname().unwrap_or_default();
    leptos::mount::mount_to_body(move || {
        let ui = Ui::new();
        provide_context(ui);
        if path == "/" {
            let app = App::new(ui);
            provide_context(app);
            ui::Page().into_any()
        } else {
            pages::Page(pages::PageProps { path }).into_any()
        }
    });
}
