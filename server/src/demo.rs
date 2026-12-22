//! `--demo`: a made-up marketplace to look around in. The agencies, people and phone numbers don't exist
//! (numbers start with 0, UPI IDs end in @example), and every one of them is flagged as demo.

use crate::{accounts, now, travel};
use moonberth_shared::*;
use rand::{Rng, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use sqlx::SqlitePool;
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const AGENCIES: [(&str, &str, &str); 7] = [
    ("Orchid Coaches", "Bengaluru", "orchid"),
    ("Kaveri Nightline", "Bengaluru", "kaveri"),
    ("Deccan Comet", "Pune", "comet"),
    ("Blue Lantern Travels", "Chennai", "lantern"),
    ("Monsoon Express", "Mumbai", "monsoon"),
    ("Charminar Cruisers", "Hyderabad", "cruisers"),
    ("Coconut Coast Lines", "Kochi", "coconut"),
];
const NAMES: [&str; 56] = [
    "ORION", "VEGA", "ZEPHYR", "ECLIPSE", "MONARCH", "VOLT", "COMET", "LYRA", "NOVA", "TITAN", "AURORA", "FALCON", "RIGEL", "MISTRAL",
    "ATLAS", "PEGASUS", "SIRIUS", "MAKO", "ONYX", "HALLEY", "DRACO", "JUNO", "KESTREL", "INDIGO", "CYGNUS", "TEMPEST", "ALTAIR", "RAVEN",
    "SOLARIS", "PHOENIX", "ARGO", "MARLIN", "COBALT", "HERON", "ZENITH", "PULSAR", "JASPER", "CONDOR", "NIMBUS", "SAFFRON", "TIGRIS",
    "AMBER", "OSPREY", "CASPIAN", "QUASAR", "LOTUS", "CORAL", "GARUDA", "EMBER", "SPARROW", "MERIDIAN", "JADE", "PANTHER", "TARA",
    "DHRUVA", "MAYURA",
];
const FIRST: [&str; 24] = [
    "Aarav", "Diya", "Kabir", "Meera", "Rohan", "Ananya", "Vikram", "Sana", "Arjun", "Nisha", "Farhan", "Pooja", "Suresh", "Leela",
    "Imran", "Kavya", "Manoj", "Tara", "Joseph", "Ritu", "Harish", "Zoya", "Gopal", "Asha",
];
const LAST: [&str; 14] =
    ["Rao", "Iyer", "Khan", "Patil", "Nair", "Das", "Fernandes", "Reddy", "Joshi", "Menon", "Shaikh", "Kulkarni", "Pillai", "Gowda"];
/// One person per role whose password is written down for whoever runs the demo.
const TRAVELLER: &str = "traveller@demo.moonberth.test";
const DRIVER: &str = "driver@demo.moonberth.test";
const DAYS: i64 = 8;

pub async fn seed(db: &SqlitePool, file: &str) -> Res<()> {
    let people: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(db).await?;
    let ours: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email = ?").bind(TRAVELLER).fetch_one(db).await?;
    if ours == 0 {
        if people > 0 {
            return Err("this database already has real accounts; use another MOONBERTH_DB for the demo".into());
        }
        fill(db, file).await?;
    }
    plan(db).await
}

async fn fill(db: &SqlitePool, file: &str) -> Res<()> {
    let mut rng = StdRng::seed_from_u64(7);
    let at = now();
    let password = accounts::secret(14);
    let hash = accounts::hash(password.clone()).await.map_err(|e| e.1)?;
    let mut tx = db.begin().await?;
    let mut phone = 0;
    let mut person = |rng: &mut StdRng| {
        phone += 1;
        (format!("{} {}", FIRST.choose(rng).unwrap(), LAST.choose(rng).unwrap()), format!("00000 {phone:05}"))
    };
    // nobody can sign in with "-": it isn't a password hash
    let add = "INSERT INTO users (name, email, phone, password, role, agency_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)";
    let mut logins = vec![];
    let mut users: Vec<(String, String, String, String, Role, Option<i64>)> = vec![];
    for (role, email) in [(Role::Admin, "admin@demo.moonberth.test"), (Role::Customer, TRAVELLER)] {
        let (name, phone) = person(&mut rng);
        logins.push(format!("{:<12} {email}", role.name()));
        users.push((name, email.into(), phone, hash.clone(), role, None));
    }
    for n in 0..60 {
        let (name, phone) = person(&mut rng);
        users.push((name, format!("guest{n}@demo.moonberth.test"), phone, "-".into(), Role::Customer, None));
    }
    let mut bus_no = 0;
    for (a, (name, city, slug)) in AGENCIES.iter().enumerate() {
        let agency = sqlx::query(
            "INSERT INTO agencies (name, phone, email, city, upi, status, demo, created_at) VALUES (?, ?, ?, ?, ?, 'approved', 1, ?)",
        )
        .bind(name)
        .bind(format!("00000 9{a:04}"))
        .bind(format!("office@{slug}.demo.moonberth.test"))
        .bind(city)
        .bind(format!("{slug}@example"))
        .bind(at)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
        for (role, n) in [(Role::Owner, 1), (Role::Manager, 1), (Role::Maintenance, 2), (Role::Driver, 16)] {
            for k in 0..n {
                let (who, phone) = person(&mut rng);
                let known = a == 0 && k == 0;
                let email = if known {
                    format!("{}@demo.moonberth.test", role.key())
                } else {
                    format!("{}{k}@{slug}.demo.moonberth.test", role.key())
                };
                if known {
                    logins.push(format!("{:<12} {email}   ({name})", role.name()));
                }
                users.push((who, email, phone, if known { hash.clone() } else { "-".into() }, role, Some(agency)));
            }
        }
        // two buses for each pair of cities, so one can go while the other comes back
        for k in 0..16 {
            let layout = Layout::ALL[(a + k / 2) % 5];
            let bodies: Vec<Body> = Body::ALL.into_iter().filter(|b| b.fits(layout)).collect();
            let body = bodies[(a * 3 + k / 2) % bodies.len()];
            let mut has = vec!["Charging", "Water"];
            let more: &[&str] = if layout.sleeps() {
                &["Blanket", "Wi-Fi", "Reading light", "CCTV", "Screens", "Pillow"]
            } else {
                &["Wi-Fi", "Reading light", "CCTV", "Screens"]
            };
            has.extend(more.choose_multiple(&mut rng, 3));
            sqlx::query("INSERT INTO buses (agency_id, name, reg, layout, body, livery, amenities) VALUES (?, ?, ?, ?, ?, ?, ?)")
                .bind(agency)
                .bind(NAMES[bus_no / 2 % NAMES.len()])
                .bind(format!("XX {:02} {} {:04}", a + 1, slug[..2].to_uppercase(), 1000 + bus_no * 37 % 9000))
                .bind(layout)
                .bind(body)
                .bind(((a * 3 + k / 2) % LIVERIES.len()) as i64)
                .bind(has.join(", "))
                .execute(&mut *tx)
                .await?;
            bus_no += 1;
        }
        let first: i64 = sqlx::query_scalar("SELECT MIN(id) FROM buses WHERE agency_id = ?").bind(agency).fetch_one(&mut *tx).await?;
        for (k, title) in ["Reading light out at the back", "Oil change due", "Left mirror loose"].into_iter().enumerate().take(1 + a % 3) {
            sqlx::query("INSERT INTO jobs (bus_id, title, blocks, opened_by, opened_at) VALUES (?, ?, 0, 'Workshop', ?)")
                .bind(first + k as i64 * 3)
                .bind(title)
                .bind(at - 3600 * (k as i64 + 2))
                .execute(&mut *tx)
                .await?;
        }
    }
    // one newcomer for the admin to look at
    let (who, phone) = person(&mut rng);
    let waiting = sqlx::query("INSERT INTO agencies (name, phone, email, city, upi, demo, created_at) VALUES ('Saffron Wheels', ?, 'office@saffron.demo.moonberth.test', 'Nagpur', 'saffron@example', 1, ?)")
        .bind(&phone)
        .bind(at)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    users.push((who, "owner0@saffron.demo.moonberth.test".into(), phone, "-".into(), Role::Owner, Some(waiting)));
    for (name, email, phone, hash, role, agency) in users {
        sqlx::query(add).bind(name).bind(email).bind(phone).bind(hash).bind(role).bind(agency).bind(at).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    let to = Path::new(file).with_file_name("demo-logins.txt");
    std::fs::write(
        &to,
        format!(
            "Moonberth demo sign-ins. They only work on this copy of the demo database.\n\nPassword for all of them: {password}\n\n{}\n",
            logins.join("\n")
        ),
    )?;
    Ok(())
}

/// Keep departures topped up from two days ago to a week ahead, with some seats already sold.
async fn plan(db: &SqlitePool) -> Res<()> {
    let at = now();
    let routes = travel::all_routes(db).await?;
    // the shipped routes come in pairs, there and back
    let pairs: Vec<(&Route, &Route)> = routes
        .iter()
        .filter_map(|r| routes.iter().find(|b| b.from == r.to && b.to == r.from && b.id == r.id + 1).map(|b| (r, b)))
        .collect();
    let buses: Vec<(i64, i64, Layout, Body)> =
        sqlx::query_as("SELECT b.id, b.agency_id, b.layout, b.body FROM buses b JOIN agencies a ON a.id = b.agency_id WHERE a.demo = 1 AND b.reg LIKE 'XX %' ORDER BY b.id").fetch_all(db).await?;
    let guests: Vec<(i64, String, String, String)> =
        sqlx::query_as("SELECT id, name, phone, email FROM users WHERE email LIKE 'guest%@demo.moonberth.test'").fetch_all(db).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    for (k, (bus, agency, layout, body)) in buses.iter().enumerate() {
        let (a, k) = (k / 16, k % 16);
        let Some(pair) = pairs.get(k / 2) else { continue };
        let driver: Option<i64> =
            sqlx::query_scalar("SELECT id FROM users WHERE agency_id = ? AND role = 'driver' ORDER BY id LIMIT 1 OFFSET ?")
                .bind(agency)
                .bind(k as i64)
                .fetch_optional(&mut *tx)
                .await?;
        for day in day_no(at) - 2..=day_no(at) + DAYS {
            let mut rng = StdRng::seed_from_u64((bus * 100_000 + day) as u64);
            let route = if (day + k as i64) % 2 == 0 { pair.0 } else { pair.1 };
            // one agency on each route leaves in the morning, the rest through the evening
            let leave = if a == (k / 2) % 7 { 7 * 60 + 15 } else { 17 * 60 + 30 + ((a * 5 + k / 2) % 12) as i64 * 30 };
            let depart = parse_date("2026-01-01").unwrap_or(0) + (day - 20_454) * DAY + leave * 60;
            let known: Option<i64> = sqlx::query_scalar("SELECT id FROM trips WHERE bus_id = ? AND depart_at BETWEEN ? AND ?")
                .bind(bus)
                .bind(depart - DAY / 2)
                .bind(depart + DAY / 2)
                .fetch_optional(&mut *tx)
                .await?;
            if known.is_some() {
                continue;
            }
            let base = [1.35, 1.75, 1.6, 2.25, 4.6][*layout as usize] * (0.9 + a as f64 * 0.04);
            let fare = |x: f64| (x * route.km as f64 / 10.0).round() as i64 * 10 + 299;
            let (price, upper) = (fare(base), fare(if *layout == Layout::Mixed { base * 1.35 } else { base * 0.93 }));
            let done = depart + route.minutes * 60 < at;
            let trip = sqlx::query("INSERT INTO trips (bus_id, route_id, driver_id, depart_at, minutes, price, upper_price, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(bus)
                .bind(route.id)
                .bind(driver)
                .bind(depart)
                .bind(route.minutes)
                .bind(price)
                .bind(upper)
                .bind(if done { "done" } else { "scheduled" })
                .execute(&mut *tx)
                .await?
                .last_insert_rowid();
            let mut free: Vec<Place> = places(*layout, *body);
            for n in 0..rng.random_range(3..9) {
                let g = guests.choose(&mut rng).ok_or("no guests")?;
                let mut seats = vec![];
                for _ in 0..rng.random_range(1..4) {
                    if !free.is_empty() {
                        seats.push(free.swap_remove(rng.random_range(0..free.len())));
                    }
                }
                let t = Trip { price, upper_price: upper, layout: *layout, body: *body, ..Default::default() };
                let fares: Vec<i64> = seats.iter().map(|p| t.fare(p)).collect();
                // a few payments are still waiting for the first agency to check
                let checking = !done && a == 0 && n == 0 && day > day_no(at) && k % 5 == 1;
                let made = (depart - rng.random_range(4..90) * 3600).min(at - rng.random_range(60..20 * DAY));
                let id = book(&mut tx, trip, g, &fares, checking, made).await?;
                for (p, fare) in seats.iter().zip(&fares) {
                    let name = format!("{} {}", FIRST.choose(&mut rng).unwrap(), LAST.choose(&mut rng).unwrap());
                    seat(&mut tx, id, trip, &p.label, &name, rng.random_range(8..70), *fare).await?;
                }
                if done && rng.random_bool(0.8) {
                    let stars = [5, 5, 4, 4, 4, 3][rng.random_range(0..6)];
                    sqlx::query("INSERT INTO reviews VALUES (?, ?, ?, ?)")
                        .bind(id)
                        .bind(bus)
                        .bind(stars)
                        .bind(at)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
    }
    tx.commit().await?;
    ride(db).await
}
async fn book(
    tx: &mut sqlx::SqliteConnection,
    trip: i64,
    g: &(i64, String, String, String),
    fares: &[i64],
    checking: bool,
    made: i64,
) -> Result<i64, sqlx::Error> {
    let bill = Bill::new(fares, false, false);
    let id = sqlx::query(
        "INSERT INTO bookings (pnr, trip_id, user_id, status, board, \"drop\", phone, email, flexi, dinner, base, gst, total, utr, hold_until, created_at, confirmed_at)
         VALUES (?, ?, ?, ?, 0, 1, ?, ?, 0, 0, ?, ?, ?, '', ?, ?, ?)",
    )
    .bind(pnr(rand::random::<f64>))
    .bind(trip)
    .bind(g.0)
    .bind(if checking { "checking" } else { "confirmed" })
    .bind(&g.2)
    .bind(&g.3)
    .bind(bill.base)
    .bind(bill.gst)
    .bind(bill.total())
    .bind(made + HOLD_MIN * 60)
    .bind(made)
    .bind((!checking).then_some(made + 120))
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    sqlx::query("UPDATE bookings SET utr = ? WHERE id = ?").bind(format!("{id:012}")).bind(id).execute(tx).await?;
    Ok(id)
}
async fn seat(
    tx: &mut sqlx::SqliteConnection,
    booking: i64,
    trip: i64,
    label: &str,
    name: &str,
    age: i64,
    fare: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO seats (booking_id, trip_id, label, name, age, gender, fare) VALUES (?, ?, ?, ?, ?, 'Other', ?)")
        .bind(booking)
        .bind(trip)
        .bind(label)
        .bind(name)
        .bind(age)
        .bind(fare)
        .execute(tx)
        .await?;
    Ok(())
}
/// The demo traveller always has a seat on a bus that is on the road, so there is something to follow.
async fn ride(db: &SqlitePool) -> Res<()> {
    roll(db).await?;
    let has: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bookings k JOIN trips t ON t.id = k.trip_id JOIN users u ON u.id = k.user_id WHERE u.email = ? AND k.status = 'confirmed' AND t.status = 'running'")
        .bind(TRAVELLER)
        .fetch_one(db)
        .await?;
    if has > 0 {
        return Ok(());
    }
    let me: (i64, String, String, String) =
        sqlx::query_as("SELECT id, name, phone, email FROM users WHERE email = ?").bind(TRAVELLER).fetch_one(db).await?;
    // the one with the longest road still ahead
    let Some(trip) =
        sqlx::query_scalar::<_, i64>("SELECT id FROM trips WHERE status = 'running' ORDER BY depart_at + minutes * 60 DESC, id LIMIT 1")
            .fetch_optional(db)
            .await?
    else {
        return Ok(());
    };
    let t = travel::find(db, trip).await?;
    let gone: Vec<String> = sqlx::query_scalar("SELECT label FROM seats WHERE trip_id = ? AND live = 1").bind(trip).fetch_all(db).await?;
    if let Some(p) = places(t.layout, t.body).iter().find(|p| !gone.contains(&p.label)) {
        let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
        let id = book(&mut tx, trip, &me, &[t.fare(p)], false, t.depart_at - 7200).await?;
        seat(&mut tx, id, trip, &p.label, &me.1, 30, t.fare(p)).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Demo buses leave and arrive by the clock. The demo driver's own trips wait for that driver's phone.
async fn roll(db: &SqlitePool) -> Res<()> {
    let ours = "bus_id IN (SELECT b.id FROM buses b WHERE b.reg LIKE 'XX %')";
    sqlx::query(&format!(
        "UPDATE trips SET status = 'done' WHERE status IN ('scheduled', 'running') AND depart_at + minutes * 60 < ? AND {ours}"
    ))
    .bind(now())
    .execute(db)
    .await?;
    sqlx::query(&format!("UPDATE trips SET status = 'running' WHERE status = 'scheduled' AND depart_at <= ? AND {ours} AND driver_id IS NOT (SELECT id FROM users WHERE email = ?)"))
        .bind(now())
        .bind(DRIVER)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM positions WHERE trip_id IN (SELECT id FROM trips WHERE status <> 'running')").execute(db).await?;
    Ok(())
}

/// A point `share` (0 to 1) of the way along a road.
pub fn along(line: &[[f64; 2]], share: f64) -> Option<[f64; 2]> {
    let len = |a: &[f64; 2], b: &[f64; 2]| ((a[0] - b[0]) * a[1].to_radians().cos()).hypot(a[1] - b[1]);
    let total: f64 = line.windows(2).map(|w| len(&w[0], &w[1])).sum();
    let mut left = total * share.clamp(0.0, 1.0);
    for w in line.windows(2) {
        let l = len(&w[0], &w[1]);
        if left <= l && l > 0.0 {
            let f = left / l;
            return Some([w[0][0] + (w[1][0] - w[0][0]) * f, w[0][1] + (w[1][1] - w[0][1]) * f]);
        }
        left -= l;
    }
    line.last().copied()
}

/// Every five seconds: move the buses, and stand in for the demo agencies when someone pays.
pub async fn beat(db: &SqlitePool, n: u64) -> Res<()> {
    let at = now();
    if n.is_multiple_of(12) {
        ride(db).await?;
    }
    if n % 720 == 719 {
        plan(db).await?;
    }
    let routes = travel::all_routes(db).await?;
    let running: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT t.id, t.route_id, t.depart_at, t.minutes FROM trips t JOIN buses b ON b.id = t.bus_id LEFT JOIN positions p ON p.trip_id = t.id
         WHERE t.status = 'running' AND b.reg LIKE 'XX %' AND COALESCE(p.demo, 1) = 1 AND t.driver_id IS NOT (SELECT id FROM users WHERE email = ?)",
    )
    .bind(DRIVER)
    .fetch_all(db)
    .await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    for (trip, route, depart, minutes) in running {
        let Some(r) = routes.iter().find(|r| r.id == route) else { continue };
        let Some([lng, lat]) = along(&r.line, (at - depart) as f64 / (minutes * 60) as f64) else { continue };
        let speed = r.km as f64 / minutes as f64 * 60.0 + ((at / 20 + trip) % 13) as f64 - 6.0;
        sqlx::query("INSERT INTO positions VALUES (?, ?, ?, ?, ?, 1) ON CONFLICT (trip_id) DO UPDATE SET lat = excluded.lat, lng = excluded.lng, speed = excluded.speed, at = excluded.at, demo = 1")
            .bind(trip)
            .bind(lat)
            .bind(lng)
            .bind(speed)
            .bind(at)
            .execute(&mut *tx)
            .await?;
    }
    // visitors' payments to demo agencies "arrive"; the seeded ones wait, so the console has something to confirm
    sqlx::query(
        "UPDATE bookings SET status = 'confirmed', confirmed_at = ?1 WHERE status = 'checking' AND user_id NOT IN (SELECT id FROM users WHERE email LIKE 'guest%@demo.moonberth.test')
         AND trip_id IN (SELECT t.id FROM trips t JOIN buses b ON b.id = t.bus_id WHERE b.reg LIKE 'XX %') AND created_at < ?1 - 15",
    )
    .bind(at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
