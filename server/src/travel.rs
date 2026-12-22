//! What travellers do: search, hold seats, pay, cancel, review and follow their bus.

use crate::{Fail, Here, Reply, Who, bad, clash, denied, now, taken};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use moonberth_shared::*;
use serde::Deserialize;
use sqlx::{SqlitePool, sqlite::SqliteRow};

pub const TRIP: &str =
    "SELECT t.id, t.route_id, t.bus_id, b.agency_id, a.name AS agency, a.demo, b.name, b.reg, b.layout, b.body, b.livery, b.amenities,
    t.depart_at, t.minutes, t.price, t.upper_price, t.status, t.driver_id,
    (SELECT COUNT(*) FROM seats s WHERE s.trip_id = t.id AND s.live = 1) AS taken,
    (SELECT AVG(r.stars) FROM reviews r WHERE r.bus_id = b.id) AS rating,
    (SELECT COUNT(*) FROM reviews r WHERE r.bus_id = b.id) AS reviews,
    (SELECT u.name FROM users u WHERE u.id = t.driver_id) AS driver
    FROM trips t JOIN buses b ON b.id = t.bus_id JOIN agencies a ON a.id = b.agency_id ";

/// Boarding closes this many seconds before departure.
const CLOSES: i64 = 600;

// ---------------------------------------------------------------- routes

/// The routes the server ships with: OpenStreetMap roads and stops, fetched once.
pub async fn seed_routes(db: &SqlitePool) -> Result<(), sqlx::Error> {
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM routes").fetch_one(db).await? == 0 {
        for r in serde_json::from_str::<Vec<Route>>(include_str!("../routes.json")).expect("routes.json") {
            add_route(db, &r).await?;
        }
    }
    Ok(())
}
pub async fn add_route(db: &SqlitePool, r: &Route) -> Result<i64, sqlx::Error> {
    let json = |v: serde_json::Result<String>| v.unwrap_or_else(|_| "[]".into());
    sqlx::query("INSERT INTO routes (from_code, from_name, to_code, to_name, km, minutes, board, \"drop\", line) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&r.from)
        .bind(&r.from_name)
        .bind(&r.to)
        .bind(&r.to_name)
        .bind(r.km)
        .bind(r.minutes)
        .bind(json(serde_json::to_string(&r.board)))
        .bind(json(serde_json::to_string(&r.drop)))
        .bind(json(serde_json::to_string(&r.line)))
        .execute(db)
        .await
        .map(|r| r.last_insert_rowid())
}
fn read_route(row: SqliteRow) -> Result<Route, sqlx::Error> {
    use sqlx::Row;
    let list = |k: &str| row.try_get::<String, _>(k);
    fn parse<T: serde::de::DeserializeOwned>(s: String) -> Result<T, sqlx::Error> {
        serde_json::from_str(&s).map_err(|e| sqlx::Error::Decode(e.into()))
    }
    Ok(Route {
        id: row.try_get("id")?,
        from: row.try_get("from_code")?,
        from_name: row.try_get("from_name")?,
        to: row.try_get("to_code")?,
        to_name: row.try_get("to_name")?,
        km: row.try_get("km")?,
        minutes: row.try_get("minutes")?,
        board: parse(list("board")?)?,
        drop: parse(list("drop")?)?,
        line: parse(list("line")?)?,
    })
}
pub async fn all_routes(db: &SqlitePool) -> Result<Vec<Route>, sqlx::Error> {
    sqlx::query("SELECT * FROM routes ORDER BY from_name, to_name").try_map(read_route).fetch_all(db).await
}
pub async fn route(db: &SqlitePool, id: i64) -> Result<Route, sqlx::Error> {
    sqlx::query("SELECT * FROM routes WHERE id = ?").bind(id).try_map(read_route).fetch_one(db).await
}
fn slim(mut r: Route) -> Route {
    r.line.clear();
    r
}
pub async fn routes(State(app): Here) -> Reply<Vec<Route>> {
    Ok(Json(all_routes(&app.db).await?.into_iter().map(slim).collect()))
}

// ---------------------------------------------------------------- search

#[derive(Deserialize)]
pub struct Search {
    route: i64,
    date: String,
}
/// Who drives is nobody's business until they have a booking.
fn public(mut t: Trip) -> Trip {
    (t.driver, t.driver_id) = (None, None);
    t
}
pub async fn search(State(app): Here, Query(q): Query<Search>) -> Reply<Vec<Trip>> {
    let Some(day) = parse_date(&q.date) else { return bad("That date doesn't look right.") };
    expire(&app.db).await?;
    let trips: Vec<Trip> = sqlx::query_as(&format!(
        "{TRIP} WHERE t.route_id = ? AND t.depart_at >= ? AND t.depart_at < ? AND t.depart_at > ? AND t.status = 'scheduled'
         AND b.status = 'active' AND a.status = 'approved' ORDER BY t.depart_at, t.id"
    ))
    .bind(q.route)
    .bind(day)
    .bind(day + DAY)
    .bind(now() + CLOSES)
    .fetch_all(&app.db)
    .await?;
    Ok(Json(trips.into_iter().map(public).collect()))
}
pub async fn find(db: &SqlitePool, id: i64) -> Result<Trip, sqlx::Error> {
    sqlx::query_as(&format!("{TRIP} WHERE t.id = ?")).bind(id).fetch_one(db).await
}
/// The seats already gone.
pub async fn trip(State(app): Here, Path(id): Path<i64>) -> Reply<Vec<String>> {
    expire(&app.db).await?;
    Ok(Json(sqlx::query_scalar("SELECT label FROM seats WHERE trip_id = ? AND live = 1").bind(id).fetch_all(&app.db).await?))
}

// ---------------------------------------------------------------- booking

/// Give back seats nobody paid for in time.
pub async fn expire(db: &SqlitePool) -> Result<(), Fail> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let late: Vec<i64> = sqlx::query_scalar("UPDATE bookings SET status = 'expired' WHERE status = 'held' AND hold_until < ? RETURNING id")
        .bind(now())
        .fetch_all(&mut *tx)
        .await?;
    for id in late {
        sqlx::query("UPDATE seats SET live = 0 WHERE booking_id = ?").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn book(State(app): Here, Who(me): Who, Json(b): Json<NewBooking>) -> Reply<Booking> {
    if me.role != Role::Customer {
        return Err(Fail(StatusCode::FORBIDDEN, "Please book with a traveller account.".into()));
    }
    if b.seats.is_empty() || b.seats.len() > MAX_PICKS {
        return bad("Pick between one and six seats.");
    }
    if !valid_mobile(&b.phone) || !valid_email(&b.email) || b.phone.len() > 20 || b.email.len() > 120 {
        return bad("The driver needs a working mobile number, and the ticket an email address.");
    }
    expire(&app.db).await?;
    let t = find(&app.db, b.trip).await?;
    let (agency, bus): (String, String) =
        sqlx::query_as("SELECT a.status, b.status FROM buses b JOIN agencies a ON a.id = b.agency_id WHERE b.id = ?")
            .bind(t.bus_id)
            .fetch_one(&app.db)
            .await?;
    if t.status != "scheduled" || agency != "approved" || bus != "active" || t.depart_at < now() + CLOSES {
        return Err(clash("This bus is no longer on sale."));
    }
    let r = route(&app.db, t.route_id).await?;
    if b.board >= r.board.len() || b.drop >= r.drop.len() {
        return bad("Pick a boarding and a dropping point.");
    }
    // the price always comes from here, never from the browser
    let all = places(t.layout, t.body);
    let mut seats: Vec<(Seat, i64)> = vec![];
    for s in b.seats {
        let Some(p) = all.iter().find(|p| p.label == s.label) else { return bad("That seat isn't on this bus.") };
        if s.name.trim().is_empty()
            || s.name.len() > 60
            || !(1..=120).contains(&s.age)
            || !["Male", "Female", "Other"].contains(&s.gender.as_str())
        {
            return bad(format!("Seat {} needs a name, an age and a gender.", s.label));
        }
        seats.push((s, t.fare(p)));
    }
    let bill = Bill::new(&seats.iter().map(|s| s.1).collect::<Vec<_>>(), b.flexi, b.dinner);

    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let open: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bookings WHERE user_id = ? AND status IN ('held', 'checking')")
        .bind(me.id)
        .fetch_one(&mut *tx)
        .await?;
    if open >= 3 {
        return Err(clash("You already have three unpaid bookings. Pay for or cancel one first."));
    }
    let pnr = pnr(rand::random::<f64>);
    let id = sqlx::query(
        "INSERT INTO bookings (pnr, trip_id, user_id, status, board, \"drop\", phone, email, flexi, dinner, base, gst, total, hold_until, created_at)
         VALUES (?, ?, ?, 'held', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&pnr)
    .bind(t.id)
    .bind(me.id)
    .bind(b.board as i64)
    .bind(b.drop as i64)
    .bind(b.phone.trim())
    .bind(b.email.trim())
    .bind(b.flexi)
    .bind(b.dinner)
    .bind(bill.base)
    .bind(bill.gst)
    .bind(bill.total())
    .bind(now() + HOLD_MIN * 60)
    .bind(now())
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    for (s, fare) in &seats {
        sqlx::query("INSERT INTO seats (booking_id, trip_id, label, name, age, gender, fare) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(id)
            .bind(t.id)
            .bind(&s.label)
            .bind(s.name.trim())
            .bind(s.age)
            .bind(&s.gender)
            .bind(fare)
            .execute(&mut *tx)
            .await
            .map_err(|e| if taken(&e) { clash(format!("Seat {} was just taken. Please pick another.", s.label)) } else { e.into() })?;
    }
    tx.commit().await?;
    Ok(Json(load(&app.db, &pnr).await?))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    pnr: String,
    trip_id: i64,
    status: String,
    board: i64,
    drop: i64,
    phone: String,
    email: String,
    flexi: bool,
    dinner: bool,
    base: i64,
    gst: i64,
    total: i64,
    utr: String,
    note: String,
    hold_until: i64,
    created_at: i64,
    confirmed_at: Option<i64>,
    refund: i64,
    refunded_at: Option<i64>,
    customer: String,
    stars: Option<i64>,
    upi: String,
    agency_phone: String,
}
/// Bookings matching a `WHERE …`, newest first. `k` is a bookings row, `t` its trip, `b` the bus, `u` the traveller.
pub async fn list(db: &SqlitePool, filter: &str, binds: &[Option<String>]) -> Result<Vec<Booking>, sqlx::Error> {
    let sql = format!(
        "SELECT k.*, u.name AS customer, (SELECT stars FROM reviews WHERE booking_id = k.id) AS stars, a.upi, a.phone AS agency_phone
         FROM bookings k JOIN users u ON u.id = k.user_id JOIN trips t ON t.id = k.trip_id JOIN buses b ON b.id = t.bus_id
         JOIN agencies a ON a.id = b.agency_id WHERE {filter} ORDER BY k.id DESC LIMIT 200"
    );
    let mut q = sqlx::query_as::<_, Row>(&sql);
    for b in binds {
        q = q.bind(b);
    }
    let mut out = vec![];
    // ponytail: two small lookups per booking, at most 200 of them; join them in one query if this list gets slow
    for k in q.fetch_all(db).await? {
        let trip = find(db, k.trip_id).await?;
        let route = slim(route(db, trip.route_id).await?);
        let seats = sqlx::query_as("SELECT id, label, name, age, gender, fare, boarded FROM seats WHERE booking_id = ? ORDER BY id")
            .bind(k.id)
            .fetch_all(db)
            .await?;
        out.push(Booking {
            pnr: k.pnr,
            status: k.status,
            trip,
            route,
            seats,
            board: k.board as usize,
            drop: k.drop as usize,
            customer: k.customer,
            phone: k.phone,
            email: k.email,
            flexi: k.flexi,
            dinner: k.dinner,
            base: k.base,
            gst: k.gst,
            total: k.total,
            utr: k.utr,
            note: k.note,
            hold_until: k.hold_until,
            created_at: k.created_at,
            verified: k.confirmed_at.is_some(),
            refund: k.refund,
            refunded: k.refunded_at.is_some(),
            stars: k.stars,
            upi: k.upi,
            agency_phone: k.agency_phone,
        });
    }
    Ok(out)
}
pub async fn load(db: &SqlitePool, pnr: &str) -> Result<Booking, sqlx::Error> {
    list(db, "k.pnr = ?", &[Some(pnr.into())]).await?.pop().ok_or(sqlx::Error::RowNotFound)
}
/// A traveller only ever sees their own bookings; someone else's PNR looks like it doesn't exist.
async fn own(db: &SqlitePool, me: &Me, pnr: &str) -> Result<Booking, Fail> {
    let mut b = list(db, "k.pnr = ? AND k.user_id = CAST(? AS INTEGER)", &[Some(pnr.into()), Some(me.id.to_string())])
        .await?
        .pop()
        .ok_or(sqlx::Error::RowNotFound)?;
    b.trip = public(b.trip);
    Ok(b)
}
pub async fn mine(State(app): Here, Who(me): Who) -> Reply<Vec<Booking>> {
    expire(&app.db).await?;
    let all = list(&app.db, "k.user_id = CAST(? AS INTEGER)", &[Some(me.id.to_string())]).await?;
    Ok(Json(
        all.into_iter()
            .map(|mut b| {
                b.trip = public(b.trip);
                b
            })
            .collect(),
    ))
}
pub async fn one(State(app): Here, Who(me): Who, Path(pnr): Path<String>) -> Reply<Booking> {
    expire(&app.db).await?;
    Ok(Json(own(&app.db, &me, &pnr).await?))
}

#[derive(Deserialize)]
pub struct Paid {
    utr: String,
}
/// "I have paid": keep the seats and ask the agency to look for the money.
pub async fn paid(State(app): Here, Who(me): Who, Path(pnr): Path<String>, Json(p): Json<Paid>) -> Reply<Booking> {
    let utr = p.utr.trim();
    if !valid_utr(utr) {
        return bad("The UPI reference (UTR) is the 12-digit number your payment app shows.");
    }
    let b = own(&app.db, &me, &pnr).await?;
    if !["held", "expired"].contains(&b.status.as_str()) || !b.utr.is_empty() {
        return Err(clash("This booking isn't waiting for a payment."));
    }
    let used = |e: sqlx::Error| if taken(&e) { clash("That UPI reference was already used for another booking.") } else { e.into() };
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let changed =
        sqlx::query("UPDATE bookings SET status = 'checking', utr = ? WHERE pnr = ? AND status IN ('held', 'expired') AND utr = ''")
            .bind(utr)
            .bind(&pnr)
            .execute(&mut *tx)
            .await
            .map_err(used)?;
    if changed.rows_affected() == 0 {
        return Err(clash("This booking isn't waiting for a payment."));
    }
    // paid after the hold ran out: take the seats back if they are still free
    let back = sqlx::query("UPDATE seats SET live = 1 WHERE booking_id = (SELECT id FROM bookings WHERE pnr = ?)")
        .bind(&pnr)
        .execute(&mut *tx)
        .await;
    let trip_open = find_status(&mut tx, b.trip.id).await? == "scheduled";
    match back {
        Ok(_) if trip_open => tx.commit().await?,
        Err(e) if !taken(&e) => return Err(e.into()),
        _ => {
            tx.rollback().await?;
            sqlx::query("UPDATE bookings SET status = 'cancelled', utr = ?, refund = total, note = 'Paid after the seats were gone' WHERE pnr = ? AND utr = ''")
                .bind(utr)
                .bind(&pnr)
                .execute(&app.db)
                .await
                .map_err(used)?;
        }
    }
    Ok(Json(own(&app.db, &me, &pnr).await?))
}
async fn find_status(tx: &mut sqlx::SqliteConnection, trip: i64) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT status FROM trips WHERE id = ?").bind(trip).fetch_one(tx).await
}

/// What comes back when the traveller cancels: everything but the add-on itself, if they bought free
/// cancellation and it is early enough. Otherwise the agency decides.
pub fn refund(b: &Booking, at: i64) -> i64 {
    match b.status.as_str() {
        "checking" | "confirmed" if b.flexi && b.trip.depart_at - at >= FLEXI_HOURS * 3600 => b.total - CANCELLATION,
        _ => 0,
    }
}
pub async fn cancel(State(app): Here, Who(me): Who, Path(pnr): Path<String>) -> Reply<Booking> {
    let b = own(&app.db, &me, &pnr).await?;
    if !["held", "checking", "confirmed"].contains(&b.status.as_str()) || b.trip.status != "scheduled" {
        return Err(clash("This booking can't be cancelled any more."));
    }
    close(&app.db, &b, refund(&b, now()), "Cancelled by the traveller").await?;
    Ok(Json(own(&app.db, &me, &pnr).await?))
}
/// End a booking and free its seats.
pub async fn close(db: &SqlitePool, b: &Booking, refund: i64, note: &str) -> Result<(), Fail> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let n = sqlx::query("UPDATE bookings SET status = 'cancelled', refund = ?, note = ? WHERE pnr = ? AND status = ?")
        .bind(refund)
        .bind(note)
        .bind(&b.pnr)
        .bind(&b.status)
        .execute(&mut *tx)
        .await?;
    if n.rows_affected() == 0 {
        return Err(clash("This booking just changed. Please look again."));
    }
    sqlx::query("UPDATE seats SET live = 0 WHERE booking_id = (SELECT id FROM bookings WHERE pnr = ?)")
        .bind(&b.pnr)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Stars {
    stars: i64,
}
pub async fn review(State(app): Here, Who(me): Who, Path(pnr): Path<String>, Json(s): Json<Stars>) -> Reply<Booking> {
    let b = own(&app.db, &me, &pnr).await?;
    if b.status != "confirmed" || b.trip.status != "done" {
        return bad("You can rate a trip once it is over.");
    }
    if !(1..=5).contains(&s.stars) {
        return bad("Give one to five stars.");
    }
    sqlx::query("INSERT INTO reviews SELECT id, ?, ?, ? FROM bookings WHERE pnr = ? ON CONFLICT (booking_id) DO UPDATE SET stars = excluded.stars, at = excluded.at")
        .bind(b.trip.bus_id)
        .bind(s.stars)
        .bind(now())
        .bind(&pnr)
        .execute(&app.db)
        .await?;
    Ok(Json(own(&app.db, &me, &pnr).await?))
}

// ---------------------------------------------------------------- tracking

pub async fn position(db: &SqlitePool, trip: i64) -> Result<Option<Position>, sqlx::Error> {
    sqlx::query_as("SELECT lat, lng, speed, at, demo FROM positions WHERE trip_id = ?").bind(trip).fetch_optional(db).await
}
pub async fn follow(db: &SqlitePool, trip: Trip, line: bool) -> Result<Track, sqlx::Error> {
    let route = route(db, trip.route_id).await?;
    let (name, phone): (String, String) =
        sqlx::query_as("SELECT name, phone FROM agencies WHERE id = ?").bind(trip.agency_id).fetch_one(db).await?;
    let driver: Option<(String, String)> =
        sqlx::query_as("SELECT name, phone FROM users WHERE id = ?").bind(trip.driver_id).fetch_optional(db).await?;
    Ok(Track {
        position: position(db, trip.id).await?,
        route: if line { route } else { slim(route) },
        driver: driver.map(|(name, phone)| Contact { name, phone }),
        agency: Contact { name, phone },
        trip,
    })
}
/// Where the bus is and who to call: only with a confirmed booking on it, and only until it has arrived.
pub async fn track(State(app): Here, Who(me): Who, Path(pnr): Path<String>) -> Reply<Track> {
    let b = own(&app.db, &me, &pnr).await?;
    if b.status != "confirmed" {
        return Err(Fail(StatusCode::FORBIDDEN, "Live tracking opens as soon as your booking is confirmed.".into()));
    }
    if !["scheduled", "running"].contains(&b.trip.status.as_str()) {
        return Err(Fail(StatusCode::FORBIDDEN, "This trip is over.".into()));
    }
    let t = find(&app.db, b.trip.id).await?;
    Ok(Json(follow(&app.db, t, true).await?))
}

/// The agency a console request may touch: `None` means every agency, for the admin.
pub fn scope(me: &Me) -> Result<Option<i64>, Fail> {
    match (me.role, me.agency_id) {
        (Role::Admin, _) => Ok(None),
        (Role::Customer, _) | (_, None) => denied(),
        (_, id) => Ok(id),
    }
}
