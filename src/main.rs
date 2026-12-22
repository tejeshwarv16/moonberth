//! Book a seat on an overnight coach in 3D. One small store holds the current stage; the page (`ui`)
//! and the 3D (`scene`) both follow it. Nothing leaves the browser.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod data;
mod gpu;
mod mesh;
mod scene;
mod shaders;
mod ui;

use data::{FLEET, MAX_PICKS, Place};
use leptos::prelude::*;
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

#[derive(Clone, PartialEq, Debug)]
pub struct Night {
    pub week: &'static str,
    pub day: u32,
    pub month: &'static str,
    /// yyyy-mm-dd, the seat map's seed and the calendar file's date.
    pub key: String,
}

#[derive(Clone, Copy)]
pub struct App {
    pub stage: RwSignal<Stage>,
    pub coach: RwSignal<usize>,
    pub route: RwSignal<usize>,
    pub night: RwSignal<usize>,
    pub nights: StoredValue<Vec<Night>>,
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
    pub toast: RwSignal<Option<&'static str>>,
    /// Fade to black, and a counter that tells the scene to jump rather than walk.
    pub dip: RwSignal<bool>,
    pub cut: RwSignal<u32>,
    pub no_3d: RwSignal<bool>,
    pub places: Memo<Vec<Place>>,
    pub booked: Memo<Vec<bool>>,
}

impl App {
    fn new() -> Self {
        let nights = StoredValue::new(next_nights());
        let (coach, route, night) = (RwSignal::new(2), RwSignal::new(0), RwSignal::new(0));
        App {
            stage: RwSignal::new(Stage::Loading),
            coach,
            route,
            night,
            nights,
            dir: RwSignal::new(1),
            moving: RwSignal::new(false),
            top: RwSignal::new(false),
            deck: RwSignal::new(0),
            aisle: RwSignal::new(1.0),
            seat: RwSignal::new(None),
            picks: RwSignal::new(vec![]),
            tip: RwSignal::new(None),
            toast: RwSignal::new(None),
            dip: RwSignal::new(false),
            cut: RwSignal::new(0),
            no_3d: RwSignal::new(false),
            places: Memo::new(move |_| data::places(FLEET[coach.get()].layout)),
            booked: Memo::new(move |_| data::booked(coach.get(), route.get(), &nights.with_value(|n| n[night.get()].key.clone()))),
        }
    }
    pub fn date_key(&self, night: usize) -> String {
        self.nights.with_value(|n| n[night].key.clone())
    }
    pub fn say(&self, text: &'static str) {
        let toast = self.toast;
        toast.set(Some(text));
        set_timeout(
            move || {
                if toast.get_untracked() == Some(text) {
                    toast.set(None)
                }
            },
            Duration::from_millis(2800),
        );
    }

    /// The showroom is ready behind the white: lift it and let the logo fly.
    pub fn arrive(&self) {
        self.stage.set(Stage::Showroom);
        ui::lift_loader();
    }
    pub fn show(&self, coach: usize) {
        let now = self.coach.get_untracked();
        if coach == now || self.moving.get_untracked() || self.stage.get_untracked() != Stage::Showroom {
            return;
        }
        self.dir.set(if coach > now { 1 } else { -1 });
        self.change_coach(coach);
    }
    pub fn swipe(&self, dir: i32) {
        if self.moving.get_untracked() || self.stage.get_untracked() != Stage::Showroom {
            return;
        }
        self.dir.set(dir);
        self.change_coach((self.coach.get_untracked() as i32 + dir).rem_euclid(FLEET.len() as i32) as usize);
    }
    fn change_coach(&self, coach: usize) {
        batch(|| {
            self.picks.set(vec![]);
            self.seat.set(None);
            self.tip.set(None);
            self.deck.set(0);
            self.coach.set(coach);
        });
    }
    /// A new route or night is a different seat map, so earlier picks no longer hold.
    pub fn change_trip(&self, route: usize, night: usize) {
        batch(|| {
            self.picks.set(vec![]);
            self.route.set(route);
            self.night.set(night);
        });
    }
    pub fn enter(&self) {
        if !self.moving.get_untracked() && self.stage.get_untracked() == Stage::Showroom {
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
    pub fn dip_to(&self, stage: Stage, coach: Option<usize>) {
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

fn next_nights() -> Vec<Night> {
    const WEEK: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTH: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    (0..7)
        .map(|k| {
            let d = js_sys::Date::new_0();
            d.set_date(d.get_date() + k);
            Night {
                week: WEEK[d.get_day() as usize],
                day: d.get_date(),
                month: MONTH[d.get_month() as usize],
                key: format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date()),
            }
        })
        .collect()
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(|| {
        let app = App::new();
        provide_context(app);
        ui::Page()
    });
}
