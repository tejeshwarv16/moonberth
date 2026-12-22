//! Made-up fleet, routes, seat maps and fares. Pure Rust, no browser: this is what `cargo test` covers.

pub const OPERATOR: &str = "MOONBERTH COACHES";
pub const MAX_PICKS: usize = 6;
pub const FEE: i64 = 49;
pub const INSURANCE: i64 = 29;
pub const CANCELLATION: i64 = 99;
pub const DINNER: i64 = 149;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// 2+2 recliners
    Seats22,
    /// 2+1 recliners
    Seats21,
    /// 2+1 recliners below, 2+1 berths above
    Mixed,
    /// 2+1 berths on both decks
    Sleeper,
    /// 1+1 suites on both decks
    Suites,
}

impl Layout {
    pub fn raised(self) -> bool {
        matches!(self, Layout::Mixed | Layout::Sleeper | Layout::Suites)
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
}

pub struct Coach {
    pub name: &'static str,
    pub title: &'static str,
    pub kind: &'static str,
    pub axle: &'static str,
    pub layout: Layout,
    pub layout_label: &'static str,
    pub layout_note: &'static str,
    pub tagline: (&'static str, &'static str),
    pub blurb: &'static str,
    pub depart: u32,
    /// Minutes for a 560 km run.
    pub duration: u32,
    pub price: i64,
    pub upper_price: i64,
    pub rating: &'static str,
    pub reviews: &'static str,
    pub amenities: &'static [&'static str],
    /// CSS colours: card dark, card light, soft accent, dot.
    pub css: [&'static str; 4],
    /// Body paint: bright, dark, pinstripe (0xRRGGBB).
    pub paint: [u32; 3],
    pub fabric: u32,
}

pub static FLEET: [Coach; 5] = [
    Coach {
        name: "ZEPHYR",
        title: "Zephyr",
        kind: "A/C Semi-sleeper",
        axle: "Multi-axle · 14.9 m",
        layout: Layout::Seats22,
        layout_label: "2+2",
        layout_note: "Recliners, both sides",
        tagline: ("Light on the fare.", "Easy on the back."),
        blurb: "Deep-recline seats in pairs, with a charging point and a reading light at every place.",
        depart: 20 * 60 + 15,
        duration: 645,
        price: 899,
        upper_price: 899,
        rating: "4.3",
        reviews: "5,410",
        amenities: &["Wi-Fi", "Charging", "Water", "Reading light", "CCTV"],
        css: ["#07423f", "#0f7f75", "#a5f0e4", "#19c9b7"],
        paint: [0x0f9b8e, 0x07302f, 0xd8f5ee],
        fabric: 0x2c6d6a,
    },
    Coach {
        name: "VOLT",
        title: "Volt",
        kind: "Electric Semi-sleeper",
        axle: "Battery electric · 14.9 m",
        layout: Layout::Seats21,
        layout_label: "2+1",
        layout_note: "Wide recliners",
        tagline: ("No engine note.", "Just the road."),
        blurb: "A quiet electric coach with fewer, wider seats and a single row for solo travellers.",
        depart: 21 * 60,
        duration: 630,
        price: 1149,
        upper_price: 1149,
        rating: "4.5",
        reviews: "2,086",
        amenities: &["Wi-Fi", "Charging", "Blanket", "Water", "Screens"],
        css: ["#0a3157", "#1767aa", "#a9dcff", "#2fc4ff"],
        paint: [0x1474c4, 0x0a1d33, 0x5fe0ff],
        fabric: 0x35597d,
    },
    Coach {
        name: "ORION",
        title: "Orion",
        kind: "A/C Seater + Sleeper",
        axle: "Multi-axle · 14.9 m",
        layout: Layout::Mixed,
        layout_label: "2+1",
        layout_note: "Recliners below, berths above",
        tagline: ("Recline below.", "Stretch out above."),
        blurb: "Semi-sleeper recliners on the lower deck, private sleeper berths stacked above.",
        depart: 21 * 60 + 30,
        duration: 615,
        price: 1099,
        upper_price: 1499,
        rating: "4.6",
        reviews: "3,172",
        amenities: &["Wi-Fi", "Charging", "Blanket", "Water", "Screens", "CCTV"],
        css: ["#192a5e", "#2b4d97", "#b4cbff", "#f2c46d"],
        paint: [0x1f55d8, 0x0c1a4a, 0xf2c46d],
        fabric: 0x4c5580,
    },
    Coach {
        name: "ECLIPSE",
        title: "Eclipse",
        kind: "A/C Sleeper",
        axle: "Multi-axle · 14.9 m",
        layout: Layout::Sleeper,
        layout_label: "2+1",
        layout_note: "Berths on both decks",
        tagline: ("Lie down in one city.", "Wake up in the next."),
        blurb: "Full-length berths on two decks, each with a curtain, a screen and a proper pillow.",
        depart: 22 * 60,
        duration: 600,
        price: 1599,
        upper_price: 1499,
        rating: "4.7",
        reviews: "4,038",
        amenities: &["Wi-Fi", "Charging", "Blanket", "Pillow", "Screens", "Water", "CCTV"],
        css: ["#4b0a18", "#94182c", "#ffc2c9", "#ff3b52"],
        paint: [0xc21b32, 0x260810, 0xffb3a0],
        fabric: 0x7d2a38,
    },
    Coach {
        name: "MONARCH",
        title: "Monarch",
        kind: "Private Suites",
        axle: "Multi-axle · 14.9 m",
        layout: Layout::Suites,
        layout_label: "1+1",
        layout_note: "Suites with sliding doors",
        tagline: ("One coach.", "Twenty private rooms."),
        blurb: "Walnut-lined suites with a door that slides shut, a wide bed and a screen of your own.",
        depart: 22 * 60 + 30,
        duration: 585,
        price: 3299,
        upper_price: 2999,
        rating: "4.9",
        reviews: "912",
        amenities: &["Wi-Fi", "Charging", "Bedding", "Private door", "Screens", "Dinner", "Water"],
        css: ["#3a2917", "#76572f", "#f3d9a4", "#f3d9a4"],
        paint: [0x8a6a3c, 0x20160d, 0xf3d9a4],
        fabric: 0x8b7355,
    },
];

pub struct Route {
    pub from: (&'static str, &'static str),
    pub to: (&'static str, &'static str),
    pub km: u32,
    pub fare: f64,
    /// Name and minutes after departure.
    pub board: [(&'static str, i32); 3],
    /// Name and minutes relative to arrival.
    pub drop: [(&'static str, i32); 3],
}

pub static ROUTES: [Route; 5] = [
    Route {
        from: ("BLR", "Bengaluru"),
        to: ("GOI", "Goa"),
        km: 560,
        fare: 1.0,
        board: [("Majestic Bus Stand", 0), ("Yeshwanthpur", 25), ("Nelamangala Toll", 55)],
        drop: [("Mapusa", -40), ("Panaji Kadamba", 0), ("Margao", 45)],
    },
    Route {
        from: ("BLR", "Bengaluru"),
        to: ("HYD", "Hyderabad"),
        km: 575,
        fare: 1.04,
        board: [("Majestic Bus Stand", 0), ("Hebbal Flyover", 25), ("Yelahanka", 45)],
        drop: [("Shamshabad", -35), ("Mehdipatnam", 0), ("Kukatpally", 40)],
    },
    Route {
        from: ("MAA", "Chennai"),
        to: ("BLR", "Bengaluru"),
        km: 345,
        fare: 0.68,
        board: [("Koyambedu CMBT", 0), ("Poonamallee", 30), ("Sriperumbudur", 55)],
        drop: [("Electronic City", -30), ("Silk Board", 0), ("Majestic Bus Stand", 35)],
    },
    Route {
        from: ("BOM", "Mumbai"),
        to: ("GOI", "Goa"),
        km: 590,
        fare: 1.12,
        board: [("Borivali East", 0), ("Sion Circle", 40), ("Vashi Plaza", 65)],
        drop: [("Mapusa", -35), ("Panaji Kadamba", 0), ("Margao", 45)],
    },
    Route {
        from: ("MAA", "Chennai"),
        to: ("COK", "Kochi"),
        km: 690,
        fare: 1.26,
        board: [("Koyambedu CMBT", 0), ("Tambaram", 35), ("Chengalpattu", 65)],
        drop: [("Aluva", -30), ("Vyttila Hub", 0), ("Fort Kochi", 40)],
    },
];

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
pub fn places(layout: Layout) -> Vec<Place> {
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
    out
}

/// FNV-1a, enough to turn a trip into a seed.
pub fn hash(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// mulberry32
pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
}

/// Which places are taken. The same coach, route and date always give the same map.
pub fn booked(coach: usize, route: usize, date: &str) -> Vec<bool> {
    let c = &FLEET[coach];
    let r = &ROUTES[route];
    let mut rng = Rng(hash(&format!("{}|{}{}|{date}", c.name, r.from.0, r.to.0)));
    places(c.layout).iter().map(|p| rng.next() < if p.window { 0.34 } else { 0.22 }).collect()
}

/// Base price times the route's factor, rounded to ten, minus one: every fare ends in 9.
pub fn fare(coach: usize, route: usize, place: &Place) -> i64 {
    let c = &FLEET[coach];
    let base = if place.deck == 1 { c.upper_price } else { c.price };
    scaled(base, route)
}
pub fn fare_from(coach: usize, route: usize) -> i64 {
    scaled(FLEET[coach].price.min(FLEET[coach].upper_price), route)
}
fn scaled(base: i64, route: usize) -> i64 {
    (base as f64 * ROUTES[route].fare / 10.0).round() as i64 * 10 - 1
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Bill {
    pub base: i64,
    pub addons: i64,
    pub gst: i64,
    pub fee: i64,
}
impl Bill {
    pub fn new(fares: &[i64], insurance: bool, cancellation: bool, dinner: bool) -> Self {
        if fares.is_empty() {
            return Self::default();
        }
        let n = fares.len() as i64;
        let base: i64 = fares.iter().sum();
        let pick = |on: bool, cost: i64| if on { cost } else { 0 };
        Bill {
            base,
            addons: pick(insurance, INSURANCE * n) + pick(cancellation, CANCELLATION) + pick(dinner, DINNER * n),
            gst: (base as f64 * 0.05).round() as i64,
            fee: FEE,
        }
    }
    pub fn total(&self) -> i64 {
        self.base + self.addons + self.gst + self.fee
    }
}

/// Journey time in minutes, to the nearest five.
pub fn duration(coach: usize, route: usize) -> u32 {
    (FLEET[coach].duration as f64 * ROUTES[route].km as f64 / 560.0 / 5.0).round() as u32 * 5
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
    (0..count).map(|_| 1 + (rng.next() * 3.2) as u32).collect()
}

pub fn valid_email(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.')) && !s.contains(' ')
}
pub fn valid_mobile(s: &str) -> bool {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    let d = d.strip_prefix("91").filter(|r| r.len() == 10).unwrap_or(&d);
    d.len() == 10 && d.starts_with(['6', '7', '8', '9'])
}
pub fn group_card(s: &str) -> String {
    let d: Vec<char> = s.chars().filter(char::is_ascii_digit).take(16).collect();
    d.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}
pub fn group_expiry(s: &str) -> String {
    let d: String = s.chars().filter(char::is_ascii_digit).take(4).collect();
    if d.len() > 2 { format!("{}/{}", &d[..2], &d[2..]) } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_trip_same_map() {
        for c in 0..FLEET.len() {
            assert_eq!(booked(c, 0, "2026-12-22"), booked(c, 0, "2026-12-22"));
            assert_ne!(booked(c, 0, "2026-12-22"), booked(c, 1, "2026-12-22"));
            let taken = booked(c, 0, "2026-12-22").iter().filter(|b| **b).count();
            assert!(taken > 0 && taken < places(FLEET[c].layout).len());
        }
    }

    #[test]
    fn layouts_fit_the_shell_and_do_not_overlap() {
        let counts = [44, 33, 45, 30, 20];
        for (c, n) in FLEET.iter().zip(counts) {
            let ps = places(c.layout);
            assert_eq!(ps.len(), n, "{}", c.name);
            for (i, a) in ps.iter().enumerate() {
                assert!(a.z.abs() + a.width / 2.0 <= 1.215, "{} {}", c.name, a.label);
                // the aisle stays walkable
                assert!((a.z - c.layout.aisle()).abs() - a.width / 2.0 > 0.2, "{} {}", c.name, a.label);
                for b in &ps[i + 1..] {
                    assert_ne!(a.label, b.label);
                    let apart = (a.x - b.x).abs() > 0.9 || (a.z - b.z).abs() >= (a.width + b.width) / 2.0 - 0.01;
                    assert!(a.deck != b.deck || apart, "{} {} {}", c.name, a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn fares_end_in_nine_and_match_the_reference_bill() {
        for c in 0..FLEET.len() {
            for r in 0..ROUTES.len() {
                assert_eq!(fare_from(c, r) % 10, 9);
            }
        }
        // The reference screenshot: one upper berth on ORION, insurance on, ₹1,652 to pay.
        let berth = places(Layout::Mixed).into_iter().find(|p| p.label == "U12").unwrap();
        let f = fare(2, 0, &berth);
        assert_eq!(f, 1499);
        assert_eq!(Bill::new(&[f], true, false, false).total(), 1652);
        assert_eq!(Bill::new(&[], true, true, true).total(), 0);
        assert_eq!(Bill::new(&[999, 999], true, true, true).addons, 58 + 99 + 298);
    }

    #[test]
    fn times_and_formats() {
        assert_eq!(clock(FLEET[2].depart as i32 + duration(2, 0) as i32), ("07:45".into(), 1));
        assert_eq!(clock(-40), ("23:20".into(), -1));
        assert_eq!(span(615), "10h 15m");
        assert_eq!(rupees(0), "₹0");
        assert_eq!(rupees(1652), "₹1,652");
        assert_eq!(rupees(123456), "₹1,23,456");
        assert_eq!(rupees(1234567), "₹12,34,567");
    }

    #[test]
    fn pnr_has_no_lookalikes() {
        let mut rng = Rng(7);
        for _ in 0..200 {
            let p = pnr(|| rng.next());
            assert!(p.len() == 10 && !p.contains(['O', '0', 'I', '1']));
        }
        assert_eq!(pnr(|| 1.0).len(), 10);
    }

    #[test]
    fn form_checks() {
        assert!(valid_email("a@b.in") && !valid_email("a@b") && !valid_email("a b@c.in") && !valid_email("@b.in"));
        assert!(valid_mobile("98765 43210") && valid_mobile("+91 98765 43210"));
        assert!(!valid_mobile("12345") && !valid_mobile("1234567890"));
        assert_eq!(group_card("41111111111111112222"), "4111 1111 1111 1111");
        assert_eq!(group_expiry("1228"), "12/28");
        assert_eq!(group_expiry("1"), "1");
    }
}
