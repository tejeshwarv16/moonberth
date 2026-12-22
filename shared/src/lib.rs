//! What the website and the server agree on: coach layouts, fares, dates and every type that crosses the API.

use serde::{Deserialize, Serialize};

pub const MAX_PICKS: usize = 6;
pub const CANCELLATION: i64 = 99;
pub const DINNER: i64 = 149;
/// Free cancellation ends this many hours before departure.
pub const FLEXI_HOURS: i64 = 6;
/// Minutes a seat is held while the traveller pays.
pub const HOLD_MIN: i64 = 10;

/// Cabin floor height in metres; every seat and camera path is measured from it.
pub const FLOOR: f32 = 1.0;
pub const UPPER_BASE: f32 = FLOOR + 1.36;
pub const LOWER_BASE: f32 = FLOOR + 0.32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Recliner,
    Berth,
    Suite,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sql", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum Layout {
    /// 2+2 recliners
    Seats22,
    /// 2+1 recliners
    Seats21,
    /// 2+1 recliners below, 2+1 berths above
    #[default]
    Mixed,
    /// 2+1 berths on both decks
    Sleeper,
    /// 1+1 suites on both decks
    Suites,
}

impl Layout {
    pub const ALL: [Layout; 5] = [Layout::Seats22, Layout::Seats21, Layout::Mixed, Layout::Sleeper, Layout::Suites];
    /// The word stored in the database and sent over the API.
    pub fn key(self) -> &'static str {
        ["seats22", "seats21", "mixed", "sleeper", "suites"][self as usize]
    }
    pub fn raised(self) -> bool {
        matches!(self, Layout::Mixed | Layout::Sleeper | Layout::Suites)
    }
    pub fn sleeps(self) -> bool {
        self.raised()
    }
    /// Centre line of the aisle.
    pub fn aisle(self) -> f32 {
        match self {
            Layout::Seats22 | Layout::Suites => 0.0,
            _ => 0.24,
        }
    }
    pub fn deck_names(self) -> [&'static str; 2] {
        match self {
            Layout::Mixed => ["Recliners", "Upper berths"],
            _ => ["Lower deck", "Upper deck"],
        }
    }
    pub fn kind(self) -> &'static str {
        ["A/C Semi-sleeper", "A/C Wide recliner", "A/C Seater + Sleeper", "A/C Sleeper", "A/C Private suites"][self as usize]
    }
    pub fn label(self) -> &'static str {
        ["2+2", "2+1", "2+1", "2+1", "1+1"][self as usize]
    }
    pub fn note(self) -> &'static str {
        ["Recliners, both sides", "Wide recliners", "Recliners below, berths above", "Berths on both decks", "Suites with sliding doors"]
            [self as usize]
    }
    pub fn tagline(self) -> (&'static str, &'static str) {
        [
            ("Light on the fare.", "Easy on the back."),
            ("Fewer seats.", "More room in each."),
            ("Recline below.", "Stretch out above."),
            ("Lie down in one city.", "Wake up in the next."),
            ("One coach.", "Twenty private rooms."),
        ][self as usize]
    }
}

/// The 3D models an agency can choose from. The front is the same distance from the seats on all of them;
/// a shorter bus ends sooner and loses its last rows.
#[derive(Default, Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sql", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum Body {
    #[default]
    Tourer,
    Express,
    Double,
    Sleeper,
    Highway,
    Electric,
    Midi,
    Panorama,
    Hill,
    Aero,
}

impl Body {
    pub const ALL: [Body; 10] = [
        Body::Tourer,
        Body::Express,
        Body::Double,
        Body::Sleeper,
        Body::Highway,
        Body::Electric,
        Body::Midi,
        Body::Panorama,
        Body::Hill,
        Body::Aero,
    ];
    pub fn name(self) -> &'static str {
        [
            "Grand tourer",
            "Express 12",
            "Double-decker",
            "Sleeper box",
            "Highway classic",
            "Electric",
            "Midi",
            "Panorama",
            "Hill runner",
            "Aero",
        ][self as usize]
    }
    pub fn note(self) -> &'static str {
        [
            "Three axles, stepped roof",
            "Two axles, roof A/C",
            "Two rows of windows, tallest",
            "A window for every berth",
            "Flat front, luggage on the roof",
            "Roof batteries, light bar",
            "Short, for small roads",
            "Tall windows, glass roof",
            "Bull bar, spare wheel, roof lamps",
            "Long slanted nose, rear wing",
        ][self as usize]
    }
    /// Where the bus ends, in metres behind the middle of the longest one.
    pub fn tail(self) -> f32 {
        [-7.45, -4.55, -7.45, -6.3, -4.55, -6.3, -1.75, -6.3, -3.1, -7.45][self as usize]
    }
    pub fn metres(self) -> f32 {
        NOSE - self.tail()
    }
    /// Upper berths need the two-deck bodies' height; the small and old ones only take seats.
    pub fn fits(self, layout: Layout) -> bool {
        match self {
            Body::Double | Body::Sleeper => layout.raised(),
            Body::Highway | Body::Midi | Body::Hill => !layout.raised(),
            _ => true,
        }
    }
}
/// How far the front stands from the middle of the longest bus.
pub const NOSE: f32 = 7.45;

/// Paint schemes an agency can choose from.
pub struct Livery {
    pub name: &'static str,
    /// CSS colours: card dark, card light, soft accent, dot.
    pub css: [&'static str; 4],
    /// Body paint: bright, dark, pinstripe (0xRRGGBB).
    pub paint: [u32; 3],
    pub fabric: u32,
}
const fn livery(name: &'static str, css: [&'static str; 4], paint: [u32; 3], fabric: u32) -> Livery {
    Livery { name, css, paint, fabric }
}
pub static LIVERIES: [Livery; 10] = [
    livery("Teal", ["#07423f", "#0f7f75", "#a5f0e4", "#19c9b7"], [0x0f9b8e, 0x07302f, 0xd8f5ee], 0x2c6d6a),
    livery("Sky", ["#0a3157", "#1767aa", "#a9dcff", "#2fc4ff"], [0x1474c4, 0x0a1d33, 0x5fe0ff], 0x35597d),
    livery("Midnight", ["#192a5e", "#2b4d97", "#b4cbff", "#f2c46d"], [0x1f55d8, 0x0c1a4a, 0xf2c46d], 0x4c5580),
    livery("Crimson", ["#4b0a18", "#94182c", "#ffc2c9", "#ff3b52"], [0xc21b32, 0x260810, 0xffb3a0], 0x7d2a38),
    livery("Bronze", ["#3a2917", "#76572f", "#f3d9a4", "#f3d9a4"], [0x8a6a3c, 0x20160d, 0xf3d9a4], 0x8b7355),
    livery("Forest", ["#12351d", "#2b6b3c", "#c1efc6", "#6ddc7d"], [0x2a8a45, 0x0c2413, 0xe7e08a], 0x3f6b48),
    livery("Saffron", ["#54240a", "#a34d12", "#ffd9b0", "#ff9a3c"], [0xe07a1c, 0x3a1a08, 0xfff0d6], 0x8a5530),
    livery("Plum", ["#33154a", "#66318c", "#e2c8ff", "#c07bff"], [0x7a35b8, 0x220c33, 0xe9d2ff], 0x5d3f78),
    livery("Graphite", ["#22262c", "#454d59", "#d5dde8", "#a8ff60"], [0x4b5563, 0x14171c, 0xa8ff60], 0x4a505a),
    livery("Rose", ["#4d1535", "#96305f", "#ffc9e2", "#ff7ab8"], [0xd04a86, 0x331022, 0xffe1ee], 0x7f4262),
];
/// Never out of range, whatever the database says.
pub fn paint(livery: i64) -> &'static Livery {
    &LIVERIES[livery.rem_euclid(LIVERIES.len() as i64) as usize]
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub label: String,
    pub kind: Kind,
    pub deck: usize,
    pub x: f32,
    pub z: f32,
    /// Height the seat or berth stands on.
    pub base: f32,
    pub width: f32,
    pub window: bool,
}

impl Place {
    /// Half extents of the box you can click, and its centre.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        match self.kind {
            Kind::Recliner => ([self.x, self.base + 0.62, self.z], [0.36, 0.62, self.width / 2.0]),
            _ => ([self.x, self.base + 0.4, self.z], [0.92, 0.42, self.width / 2.0]),
        }
    }
    pub fn describe(&self) -> &'static str {
        match (self.kind, self.window, self.width > 0.55) {
            (Kind::Recliner, true, _) => "Recliner · window",
            (Kind::Recliner, false, _) => "Recliner · aisle",
            (Kind::Berth, true, true) => "Single berth · window",
            (Kind::Berth, true, false) => "Double berth · window half",
            (Kind::Berth, ..) => "Double berth · aisle half",
            (Kind::Suite, ..) => "Private suite · window",
        }
    }
    pub fn noun(&self) -> &'static str {
        match self.kind {
            Kind::Recliner => "Seat",
            Kind::Berth => "Berth",
            Kind::Suite => "Suite",
        }
    }
}

/// Every place in a coach, front row first.
pub fn places(layout: Layout, body: Body) -> Vec<Place> {
    let mut out = Vec::new();
    let mut recliners = |rows: usize, pitch: f32, cols: &[(f32, bool)], width: f32| {
        for r in 0..rows {
            for (c, &(z, window)) in cols.iter().enumerate() {
                out.push(Place {
                    label: format!("{}{}", r + 1, char::from(b'A' + c as u8)),
                    kind: Kind::Recliner,
                    deck: 0,
                    x: 4.1 - r as f32 * pitch,
                    z,
                    base: FLOOR,
                    width,
                    window,
                });
            }
        }
    };
    const COL21: [(f32, bool); 3] = [(-0.93, true), (-0.41, false), (0.92, true)];
    match layout {
        Layout::Seats22 => recliners(11, 0.98, &[(-0.95, true), (-0.47, false), (0.47, false), (0.95, true)], 0.46),
        Layout::Seats21 => recliners(11, 0.98, &COL21, 0.5),
        Layout::Mixed => recliners(10, 0.95, &COL21, 0.5),
        _ => {}
    }
    let mut beds = |deck: usize, rows: usize, kind: Kind, cols: &[(f32, bool, f32)]| {
        let mut n = 0;
        for r in 0..rows {
            for &(z, window, width) in cols {
                n += 1;
                out.push(Place {
                    label: format!("{}{n}", if deck == 0 { 'L' } else { 'U' }),
                    kind,
                    deck,
                    x: 3.55 - r as f32 * 1.92,
                    z,
                    base: if deck == 0 { LOWER_BASE } else { UPPER_BASE },
                    width,
                    window,
                });
            }
        }
    };
    const BED21: [(f32, bool, f32); 3] = [(-0.94, true, 0.5), (-0.44, false, 0.5), (0.9, true, 0.6)];
    const SUITE: [(f32, bool, f32); 2] = [(-0.78, true, 0.86), (0.78, true, 0.86)];
    match layout {
        Layout::Mixed => beds(1, 5, Kind::Berth, &BED21),
        Layout::Sleeper => {
            beds(0, 5, Kind::Berth, &BED21);
            beds(1, 5, Kind::Berth, &BED21);
        }
        Layout::Suites => {
            beds(0, 5, Kind::Suite, &SUITE);
            beds(1, 5, Kind::Suite, &SUITE);
        }
        _ => {}
    }
    // room behind the last row for the partition and the pantry
    out.retain(|p| p.x - if p.kind == Kind::Recliner { 0.65 } else { 0.96 } >= body.tail() + 1.09);
    out
}

/// FNV-1a, enough to turn a trip into a seed.
pub fn hash(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// mulberry32
pub struct Rng(pub u32);
impl Rng {
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bill {
    pub base: i64,
    pub addons: i64,
    pub gst: i64,
}
impl Bill {
    pub fn new(fares: &[i64], flexi: bool, dinner: bool) -> Self {
        if fares.is_empty() {
            return Self::default();
        }
        let base: i64 = fares.iter().sum();
        Bill {
            base,
            addons: if flexi { CANCELLATION } else { 0 } + if dinner { DINNER * fares.len() as i64 } else { 0 },
            gst: (base as f64 * 0.05).round() as i64,
        }
    }
    pub fn total(&self) -> i64 {
        self.base + self.addons + self.gst
    }
}

// ---------------------------------------------------------------- dates, always Indian time

const IST: i64 = 19_800;
pub const DAY: i64 = 86_400;

/// Days since 1970 for a calendar date, and back (Howard Hinnant's algorithms).
fn days_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
fn date_of(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
/// Midnight in India on a "yyyy-mm-dd" date, in Unix seconds.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let days = ((2000..2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days_of(y, m, d))?;
    (date_of(days) == (y, m, d)).then_some(days * DAY - IST)
}
/// Minutes after midnight for "hh:mm".
pub fn parse_time(s: &str) -> Option<i64> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}
/// The Indian calendar day a moment falls on, counted from 1970.
pub fn day_no(ts: i64) -> i64 {
    (ts + IST).div_euclid(DAY)
}
pub fn date_key(ts: i64) -> String {
    let (y, m, d) = date_of(day_no(ts));
    format!("{y:04}-{m:02}-{d:02}")
}
pub fn hhmm(ts: i64) -> String {
    clock(((ts + IST).rem_euclid(DAY) / 60) as i32).0
}
pub const WEEK: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
pub const MONTH: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// "Wed, 23 Dec"
pub fn nice_date(ts: i64) -> String {
    let n = day_no(ts);
    let (_, m, d) = date_of(n);
    format!("{}, {d} {}", WEEK[n.rem_euclid(7) as usize], MONTH[m as usize - 1])
}

// ---------------------------------------------------------------- the API

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "sql", derive(sqlx::Type), sqlx(rename_all = "lowercase"))]
pub enum Role {
    Customer,
    Owner,
    Manager,
    Driver,
    Maintenance,
    Admin,
}
impl Role {
    pub const STAFF: [Role; 4] = [Role::Owner, Role::Manager, Role::Driver, Role::Maintenance];
    pub fn key(self) -> &'static str {
        ["customer", "owner", "manager", "driver", "maintenance", "admin"][self as usize]
    }
    pub fn name(self) -> &'static str {
        ["Traveller", "Owner", "Manager", "Driver", "Maintenance", "Admin"][self as usize]
    }
    /// Runs the business: buses, trips, bookings and money.
    pub fn runs(self) -> bool {
        matches!(self, Role::Owner | Role::Manager | Role::Admin)
    }
    /// Hires people and changes the agency's own details.
    pub fn owns(self) -> bool {
        matches!(self, Role::Owner | Role::Admin)
    }
    pub fn repairs(self) -> bool {
        self.runs() || self == Role::Maintenance
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Me {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role: Role,
    pub agency_id: Option<i64>,
    pub agency: Option<String>,
    /// pending, approved or suspended
    pub agency_status: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stop {
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    /// Minutes after departure when boarding, relative to arrival when dropping.
    pub off: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Route {
    #[serde(default)]
    pub id: i64,
    pub from: String,
    pub from_name: String,
    pub to: String,
    pub to_name: String,
    pub km: i64,
    pub minutes: i64,
    pub board: Vec<Stop>,
    pub drop: Vec<Stop>,
    /// The road as [lng, lat]; left out of lists.
    #[serde(default)]
    pub line: Vec<[f64; 2]>,
}

/// One departure as a traveller sees it.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Trip {
    pub id: i64,
    pub route_id: i64,
    pub bus_id: i64,
    pub agency_id: i64,
    pub agency: String,
    pub demo: bool,
    pub name: String,
    pub reg: String,
    pub layout: Layout,
    #[serde(default)]
    pub body: Body,
    pub livery: i64,
    /// Comma separated.
    pub amenities: String,
    pub depart_at: i64,
    pub minutes: i64,
    pub price: i64,
    pub upper_price: i64,
    /// scheduled, running, done or cancelled
    pub status: String,
    pub taken: i64,
    pub rating: Option<f64>,
    pub reviews: i64,
    pub driver_id: Option<i64>,
    pub driver: Option<String>,
}
impl Trip {
    pub fn total(&self) -> i64 {
        places(self.layout, self.body).len() as i64
    }
    pub fn left(&self) -> i64 {
        self.total() - self.taken
    }
    pub fn arrive_at(&self) -> i64 {
        self.depart_at + self.minutes * 60
    }
    pub fn later_days(&self) -> i64 {
        day_no(self.arrive_at()) - day_no(self.depart_at)
    }
    pub fn fare(&self, p: &Place) -> i64 {
        if p.deck == 1 { self.upper_price } else { self.price }
    }
    /// The cheapest place this layout actually has.
    pub fn from_price(&self) -> i64 {
        if self.layout.raised() { self.price.min(self.upper_price) } else { self.price }
    }
    pub fn has(&self) -> impl Iterator<Item = &str> {
        self.amenities.split(',').map(str::trim).filter(|a| !a.is_empty())
    }
    pub fn paint(&self) -> &'static Livery {
        paint(self.livery)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Seat {
    #[serde(default)]
    pub id: i64,
    pub label: String,
    pub name: String,
    pub age: i64,
    pub gender: String,
    #[serde(default)]
    pub fare: i64,
    #[serde(default)]
    pub boarded: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct NewBooking {
    pub trip: i64,
    pub seats: Vec<Seat>,
    pub board: usize,
    pub drop: usize,
    pub phone: String,
    pub email: String,
    pub flexi: bool,
    pub dinner: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Booking {
    pub pnr: String,
    /// held, checking, confirmed, cancelled or expired
    pub status: String,
    pub trip: Trip,
    pub route: Route,
    pub seats: Vec<Seat>,
    pub board: usize,
    pub drop: usize,
    pub customer: String,
    pub phone: String,
    pub email: String,
    pub flexi: bool,
    pub dinner: bool,
    pub base: i64,
    pub gst: i64,
    pub total: i64,
    pub utr: String,
    pub note: String,
    pub hold_until: i64,
    pub created_at: i64,
    /// The agency saw the money arrive.
    pub verified: bool,
    pub refund: i64,
    pub refunded: bool,
    pub stars: Option<i64>,
    /// Who to pay, and who to call.
    pub upi: String,
    pub agency_phone: String,
}
impl Booking {
    /// The open UPI link every Indian payment app understands.
    pub fn upi_link(&self) -> String {
        let clean = |s: &str| {
            s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()
        };
        format!("upi://pay?pa={}&pn={}&am={}.00&cu=INR&tn={}", self.upi, clean(&self.trip.agency), self.total, self.pnr)
    }
    pub fn labels(&self) -> String {
        self.seats.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(" ")
    }
    pub fn boarding(&self) -> (&str, i64) {
        self.route.board.get(self.board).map_or(("", self.trip.depart_at), |s| (&s.name, self.trip.depart_at + s.off * 60))
    }
    pub fn dropping(&self) -> (&str, i64) {
        self.route.drop.get(self.drop).map_or(("", self.trip.arrive_at()), |s| (&s.name, self.trip.arrive_at() + s.off * 60))
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Position {
    pub lat: f64,
    pub lng: f64,
    /// km/h
    pub speed: Option<f64>,
    pub at: i64,
    /// Made up by the demo, not a phone.
    pub demo: bool,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub name: String,
    pub phone: String,
}
/// A bus on the map.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Track {
    pub trip: Trip,
    pub route: Route,
    pub position: Option<Position>,
    pub driver: Option<Contact>,
    pub agency: Contact,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Agency {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub city: String,
    pub upi: String,
    pub status: String,
    pub demo: bool,
    pub buses: i64,
    pub staff: i64,
    pub sold: i64,
    pub earned: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role: Role,
    pub agency: Option<String>,
    pub active: bool,
    pub created_at: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Bus {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub agency_id: i64,
    #[serde(default)]
    pub agency: String,
    pub name: String,
    pub reg: String,
    pub layout: Layout,
    #[serde(default)]
    pub body: Body,
    pub livery: i64,
    pub amenities: String,
    /// active, maintenance or retired
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub open_jobs: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Job {
    pub id: i64,
    pub bus_id: i64,
    pub bus: String,
    pub agency: String,
    pub title: String,
    /// The bus stays off the road until this is done.
    pub blocks: bool,
    pub opened_by: String,
    pub opened_at: i64,
    pub closed_by: Option<String>,
    pub closed_at: Option<i64>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Overview {
    pub running: i64,
    pub upcoming: i64,
    pub to_check: i64,
    pub refunds: i64,
    pub sold_today: i64,
    pub earned_today: i64,
    pub earned_month: i64,
    pub open_jobs: i64,
    pub pending_agencies: i64,
    pub travellers: i64,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "sql", derive(sqlx::FromRow))]
pub struct Event {
    pub at: i64,
    pub who: String,
    pub what: String,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct NewTrip {
    pub bus_id: i64,
    pub route_id: i64,
    /// yyyy-mm-dd and hh:mm, Indian time
    pub date: String,
    pub time: String,
    /// The same departure on this many days in a row.
    pub days: i64,
    pub price: i64,
    pub upper_price: i64,
    pub driver_id: Option<i64>,
}

pub fn valid_upi(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| {
        a.len() > 1
            && b.len() > 1
            && a.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
            && b.chars().all(|c| c.is_ascii_alphanumeric())
    })
}
/// The 12-digit reference every UPI app shows after paying.
pub fn valid_utr(s: &str) -> bool {
    s.len() == 12 && s.bytes().all(|b| b.is_ascii_digit())
}
/// Stands two metres tall behind the coach, so it has to be short and plain.
pub fn valid_bus_name(s: &str) -> bool {
    (3..=9).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
/// "HH:MM" and how many days later that is.
pub fn clock(minutes: i32) -> (String, i32) {
    let m = minutes.rem_euclid(1440);
    (format!("{:02}:{:02}", m / 60, m % 60), minutes.div_euclid(1440))
}
pub fn span(minutes: u32) -> String {
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}
/// Indian digit grouping: 1,09,900.
pub fn rupees(n: i64) -> String {
    let s = n.to_string();
    let (head, tail) = s.split_at(s.len().saturating_sub(3));
    let mut out = String::new();
    for (i, ch) in head.chars().enumerate() {
        if i > 0 && (head.len() - i).is_multiple_of(2) {
            out.push(',');
        }
        out.push(ch);
    }
    if !head.is_empty() {
        out.push(',');
    }
    format!("₹{out}{tail}")
}

/// Ten characters, none of them easy to mix up.
pub fn pnr(mut random: impl FnMut() -> f64) -> String {
    const SET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    (0..10).map(|_| SET[(random() * SET.len() as f64) as usize % SET.len()] as char).collect()
}

/// Alternating bar and gap widths, from a hash of the text.
pub fn bars(text: &str, count: usize) -> Vec<u32> {
    let mut rng = Rng(hash(text));
    (0..count).map(|_| 1 + (rng.roll() * 3.2) as u32).collect()
}

pub fn valid_email(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.')) && !s.contains(' ')
}
pub fn valid_mobile(s: &str) -> bool {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    let d = d.strip_prefix("91").filter(|r| r.len() == 10).unwrap_or(&d);
    d.len() == 10 && d.starts_with(['6', '7', '8', '9'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_fit_the_shell_and_do_not_overlap() {
        for (l, n) in Layout::ALL.into_iter().zip([44, 33, 45, 30, 20]) {
            let ps = places(l, Body::Tourer);
            assert_eq!(ps.len(), n, "{l:?}");
            for (i, a) in ps.iter().enumerate() {
                assert!(a.z.abs() + a.width / 2.0 <= 1.215, "{l:?} {}", a.label);
                // the aisle stays walkable
                assert!((a.z - l.aisle()).abs() - a.width / 2.0 > 0.2, "{l:?} {}", a.label);
                for b in &ps[i + 1..] {
                    assert_ne!(a.label, b.label);
                    let apart = (a.x - b.x).abs() > 0.9 || (a.z - b.z).abs() >= (a.width + b.width) / 2.0 - 0.01;
                    assert!(a.deck != b.deck || apart, "{l:?} {} {}", a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn shorter_buses_lose_their_last_rows() {
        for b in Body::ALL {
            assert!(Layout::ALL.into_iter().any(|l| b.fits(l)), "{b:?}");
            for l in Layout::ALL.into_iter().filter(|&l| b.fits(l)) {
                let (all, here) = (places(l, Body::Tourer), places(l, b));
                assert!(here.len() >= 15 && here.iter().all(|p| all.contains(p)), "{b:?} {l:?}");
            }
        }
        assert_eq!(places(Layout::Seats22, Body::Midi).len(), 20);
        assert_eq!(places(Layout::Seats22, Body::Express).len(), 32);
        assert_eq!(places(Layout::Sleeper, Body::Sleeper).len(), 30);
    }

    #[test]
    fn bills_add_up() {
        assert_eq!(Bill::new(&[1499], false, false).total(), 1499 + 75);
        assert_eq!(Bill::new(&[999, 999], true, true).addons, 99 + 298);
        assert_eq!(Bill::new(&[], true, true).total(), 0);
    }

    #[test]
    fn dates_are_indian() {
        let d = parse_date("2026-12-23").unwrap();
        assert_eq!(d, 1_797_964_200); // 2026-12-22 18:30 UTC
        assert_eq!((date_key(d), nice_date(d), hhmm(d)), ("2026-12-23".into(), "Wed, 23 Dec".into(), "00:00".into()));
        assert_eq!(date_key(d - 1), "2026-12-22");
        assert_eq!(hhmm(d + parse_time("21:30").unwrap() * 60), "21:30");
        assert_eq!(nice_date(parse_date("2028-02-29").unwrap()), "Tue, 29 Feb");
        for bad in ["2026-02-29", "2026-13-01", "26-1-1", "x", ""] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
        assert!(parse_time("24:00").is_none() && parse_time("9").is_none());
    }

    #[test]
    fn times_and_formats() {
        assert_eq!(clock(-40), ("23:20".into(), -1));
        assert_eq!(span(615), "10h 15m");
        assert_eq!(rupees(0), "₹0");
        assert_eq!(rupees(1652), "₹1,652");
        assert_eq!(rupees(1234567), "₹12,34,567");
    }

    #[test]
    fn pnr_has_no_lookalikes() {
        let mut rng = Rng(7);
        for _ in 0..200 {
            let p = pnr(|| rng.roll());
            assert!(p.len() == 10 && !p.contains(['O', '0', 'I', '1']));
        }
        assert_eq!(pnr(|| 1.0).len(), 10);
    }

    #[test]
    fn form_checks() {
        assert!(valid_email("a@b.in") && !valid_email("a@b") && !valid_email("a b@c.in") && !valid_email("@b.in"));
        assert!(valid_mobile("98765 43210") && valid_mobile("+91 98765 43210"));
        assert!(!valid_mobile("12345") && !valid_mobile("1234567890"));
        assert!(valid_upi("night.coach@okbank") && !valid_upi("a@b") && !valid_upi("x&am=1@bank") && !valid_upi("nobody"));
        assert!(valid_utr("412345678901") && !valid_utr("41234567890") && !valid_utr("41234567890x"));
        assert!(valid_bus_name("ORION") && !valid_bus_name("Orion") && !valid_bus_name("A B") && !valid_bus_name("TOOLONGNAME"));
    }
}
