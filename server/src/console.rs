//! What agencies and the admin do. One set of handlers: `scope` limits staff to their own agency, the admin sees all.

use crate::{
    App, Fail, Here, Reply, Who,
    accounts::{add, hash, secret, tidy},
    bad, clash, denied, note, now, taken,
    travel::{TRIP, add_route, close, find, follow, list, load, scope},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post, put},
};
use moonberth_shared::*;
use serde::Deserialize;

pub fn router() -> Router<App> {
    Router::new()
        .route("/overview", get(overview))
        .route("/live", get(live))
        .route("/live/{trip}", get(live_one))
        .route("/agencies", get(agencies))
        .route("/agencies/{id}", put(edit_agency))
        .route("/agencies/{id}/status", post(agency_status))
        .route("/people", get(people).post(hire))
        .route("/people/{id}/active", post(set_active))
        .route("/buses", get(buses).post(add_bus))
        .route("/buses/{id}", put(edit_bus))
        .route("/trips", get(trips).post(add_trips))
        .route("/trips/{id}/driver", post(set_driver))
        .route("/trips/{id}/cancel", post(cancel_trip))
        .route("/trips/{id}/start", post(start))
        .route("/trips/{id}/finish", post(finish))
        .route("/trips/{id}/position", post(position))
        .route("/bookings", get(bookings))
        .route("/bookings/{pnr}/{what}", post(settle))
        .route("/seats/{id}/boarded", post(boarded))
        .route("/jobs", get(jobs).post(open_job))
        .route("/jobs/{id}/close", post(close_job))
        .route("/routes", post(new_route))
        .route("/events", get(events))
}

/// Fail unless `agency` is one this person may touch.
fn within(me: &Me, agency: i64) -> Result<(), Fail> {
    match scope(me)? {
        Some(mine) if mine != agency => Err(sqlx::Error::RowNotFound.into()),
        _ => Ok(()),
    }
}
fn need(ok: bool) -> Result<(), Fail> {
    if ok { Ok(()) } else { denied() }
}

async fn overview(State(app): Here, Who(me): Who) -> Reply<Overview> {
    need(me.role.runs())?;
    let today = parse_date(&date_key(now())).unwrap_or(0);
    Ok(Json(
        sqlx::query_as(
            "WITH t AS (SELECT t.*, b.agency_id FROM trips t JOIN buses b ON b.id = t.bus_id WHERE ?1 IS NULL OR b.agency_id = ?1),
                  k AS (SELECT k.* FROM bookings k JOIN t ON t.id = k.trip_id)
             SELECT (SELECT COUNT(*) FROM t WHERE status = 'running') AS running,
               (SELECT COUNT(*) FROM t WHERE status = 'scheduled' AND depart_at BETWEEN ?2 AND ?2 + 86400) AS upcoming,
               (SELECT COUNT(*) FROM k WHERE status = 'checking') AS to_check,
               (SELECT COUNT(*) FROM k WHERE status = 'cancelled' AND refund > 0 AND refunded_at IS NULL) AS refunds,
               (SELECT COUNT(*) FROM k JOIN seats s ON s.booking_id = k.id WHERE k.status = 'confirmed' AND k.confirmed_at >= ?3) AS sold_today,
               (SELECT COALESCE(SUM(total), 0) FROM k WHERE status = 'confirmed' AND confirmed_at >= ?3) AS earned_today,
               (SELECT COALESCE(SUM(total), 0) FROM k WHERE status = 'confirmed' AND confirmed_at >= ?2 - 30 * 86400) AS earned_month,
               (SELECT COUNT(*) FROM jobs j JOIN buses b ON b.id = j.bus_id WHERE j.closed_at IS NULL AND (?1 IS NULL OR b.agency_id = ?1)) AS open_jobs,
               (SELECT COUNT(*) FROM agencies WHERE status = 'pending' AND ?1 IS NULL) AS pending_agencies,
               (SELECT COUNT(DISTINCT user_id) FROM k) AS travellers",
        )
        .bind(scope(&me)?)
        .bind(now())
        .bind(today)
        .fetch_one(&app.db)
        .await?,
    ))
}

/// Every bus on the road right now. Tracking is for all roles.
async fn live(State(app): Here, Who(me): Who) -> Reply<Vec<Track>> {
    let trips: Vec<Trip> =
        sqlx::query_as(&format!("{TRIP} WHERE t.status = 'running' AND (?1 IS NULL OR b.agency_id = ?1) ORDER BY t.depart_at LIMIT 500"))
            .bind(scope(&me)?)
            .fetch_all(&app.db)
            .await?;
    let mut out = vec![];
    for t in trips {
        out.push(follow(&app.db, t, false).await?);
    }
    Ok(Json(out))
}
async fn live_one(State(app): Here, Who(me): Who, Path(trip): Path<i64>) -> Reply<Track> {
    let t = find(&app.db, trip).await?;
    within(&me, t.agency_id)?;
    Ok(Json(follow(&app.db, t, true).await?))
}

// ---------------------------------------------------------------- agencies and people

async fn agencies(State(app): Here, Who(me): Who) -> Reply<Vec<Agency>> {
    need(me.role.runs())?;
    Ok(Json(
        sqlx::query_as(
            "SELECT a.*, (SELECT COUNT(*) FROM buses WHERE agency_id = a.id AND status <> 'retired') AS buses,
               (SELECT COUNT(*) FROM users WHERE agency_id = a.id AND active = 1) AS staff,
               (SELECT COUNT(*) FROM seats s JOIN bookings k ON k.id = s.booking_id JOIN trips t ON t.id = k.trip_id JOIN buses b ON b.id = t.bus_id
                 WHERE b.agency_id = a.id AND k.status = 'confirmed') AS sold,
               (SELECT COALESCE(SUM(k.total), 0) FROM bookings k JOIN trips t ON t.id = k.trip_id JOIN buses b ON b.id = t.bus_id
                 WHERE b.agency_id = a.id AND k.status = 'confirmed') AS earned
             FROM agencies a WHERE ?1 IS NULL OR a.id = ?1 ORDER BY a.status = 'pending' DESC, a.name",
        )
        .bind(scope(&me)?)
        .fetch_all(&app.db)
        .await?,
    ))
}
#[derive(Deserialize)]
struct Details {
    phone: String,
    city: String,
    upi: String,
}
async fn edit_agency(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(d): Json<Details>) -> Reply<()> {
    need(me.role.owns())?;
    within(&me, id)?;
    let (phone, city, upi) = (d.phone.trim(), d.city.trim(), d.upi.trim());
    if !valid_mobile(phone) || phone.len() > 20 || city.is_empty() || city.len() > 60 || !valid_upi(upi) {
        return bad("Check the phone number, the city and the UPI ID (like name@bank).");
    }
    sqlx::query("UPDATE agencies SET phone = ?, city = ?, upi = ? WHERE id = ?")
        .bind(phone)
        .bind(city)
        .bind(upi)
        .bind(id)
        .execute(&app.db)
        .await?;
    note(&app.db, &me, Some(id), format!("Changed the agency's details; travellers now pay to {upi}")).await?;
    Ok(Json(()))
}
#[derive(Deserialize)]
struct Word {
    status: String,
}
async fn agency_status(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(w): Json<Word>) -> Reply<()> {
    need(me.role == Role::Admin)?;
    if !["approved", "suspended"].contains(&w.status.as_str()) {
        return bad("Approve or suspend.");
    }
    let name: String = sqlx::query_scalar("UPDATE agencies SET status = ? WHERE id = ? RETURNING name")
        .bind(&w.status)
        .bind(id)
        .fetch_one(&app.db)
        .await?;
    note(&app.db, &me, Some(id), format!("{name} is now {}", w.status)).await?;
    Ok(Json(()))
}

async fn people(State(app): Here, Who(me): Who) -> Reply<Vec<Person>> {
    need(me.role.runs())?;
    Ok(Json(
        sqlx::query_as(
            "SELECT u.id, u.name, u.email, u.phone, u.role, a.name AS agency, u.active, u.created_at FROM users u LEFT JOIN agencies a ON a.id = u.agency_id
             WHERE ?1 IS NULL OR u.agency_id = ?1 ORDER BY u.role = 'customer', a.name, u.role, u.name LIMIT 1000",
        )
        .bind(scope(&me)?)
        .fetch_all(&app.db)
        .await?,
    ))
}
#[derive(Deserialize)]
struct Hire {
    name: String,
    email: String,
    phone: String,
    role: Role,
    agency_id: Option<i64>,
}
/// Returns a first password for the owner to pass on; it is never shown again.
async fn hire(State(app): Here, Who(me): Who, Json(h): Json<Hire>) -> Reply<String> {
    need(me.role.owns())?;
    if !Role::STAFF.contains(&h.role) {
        return bad("Pick a job in the agency.");
    }
    let Some(agency) = me.agency_id.or(h.agency_id) else { return bad("Pick an agency.") };
    let (name, email, phone) = tidy(&h.name, &h.email, &h.phone)?;
    let password = secret(12);
    add(&app.db, &name, &email, &phone, hash(password.clone()).await?, h.role, Some(agency)).await?;
    note(&app.db, &me, Some(agency), format!("Added {name} as {}", h.role.name())).await?;
    Ok(Json(password))
}
#[derive(Deserialize)]
struct On {
    on: bool,
}
async fn set_active(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(on): Json<On>) -> Reply<()> {
    need(me.role.owns())?;
    let (name, agency): (String, Option<i64>) =
        sqlx::query_as("SELECT name, agency_id FROM users WHERE id = ?").bind(id).fetch_one(&app.db).await?;
    if me.role != Role::Admin && agency != me.agency_id {
        return Err(sqlx::Error::RowNotFound.into());
    }
    if id == me.id {
        return bad("You can't switch off your own account.");
    }
    sqlx::query("UPDATE users SET active = ? WHERE id = ?").bind(on.on).bind(id).execute(&app.db).await?;
    if !on.on {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?").bind(id).execute(&app.db).await?;
    }
    note(&app.db, &me, agency, format!("Switched {name}'s account {}", if on.on { "on" } else { "off" })).await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------- buses and repairs

const BUS: &str = "SELECT b.*, a.name AS agency, (SELECT COUNT(*) FROM jobs j WHERE j.bus_id = b.id AND j.closed_at IS NULL) AS open_jobs
    FROM buses b JOIN agencies a ON a.id = b.agency_id ";

async fn buses(State(app): Here, Who(me): Who) -> Reply<Vec<Bus>> {
    need(me.role.repairs())?;
    Ok(Json(
        sqlx::query_as(&format!("{BUS} WHERE ?1 IS NULL OR b.agency_id = ?1 ORDER BY a.name, b.name, b.id"))
            .bind(scope(&me)?)
            .fetch_all(&app.db)
            .await?,
    ))
}
fn check_bus(b: &Bus) -> Result<(String, String), Fail> {
    let (name, reg) = (b.name.trim().to_uppercase(), b.reg.trim().to_uppercase());
    if !valid_bus_name(&name) {
        return bad("The name is painted on the bus: 3 to 9 letters or digits, no spaces.");
    }
    if !(6..=16).contains(&reg.len()) || !reg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b' ') {
        return bad("The registration looks like KA 01 AB 1234.");
    }
    if !b.body.fits(b.layout) {
        return bad(format!("The {} model isn't built with those seats. Pick another model or other seats.", b.body.name()));
    }
    if !(0..LIVERIES.len() as i64).contains(&b.livery) || b.amenities.len() > 200 {
        return bad("Pick a colour, and keep the amenities short.");
    }
    Ok((name, reg))
}
fn reg_taken(e: sqlx::Error) -> Fail {
    if taken(&e) { clash("A bus with that registration is already here.") } else { e.into() }
}
async fn add_bus(State(app): Here, Who(me): Who, Json(b): Json<Bus>) -> Reply<i64> {
    need(me.role.runs())?;
    let agency = me.agency_id.unwrap_or(b.agency_id);
    let (name, reg) = check_bus(&b)?;
    sqlx::query_scalar::<_, i64>("SELECT id FROM agencies WHERE id = ?").bind(agency).fetch_one(&app.db).await?;
    let id = sqlx::query("INSERT INTO buses (agency_id, name, reg, layout, body, livery, amenities) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(agency)
        .bind(&name)
        .bind(&reg)
        .bind(b.layout)
        .bind(b.body)
        .bind(b.livery)
        .bind(b.amenities.trim())
        .execute(&app.db)
        .await
        .map_err(reg_taken)?
        .last_insert_rowid();
    note(&app.db, &me, Some(agency), format!("Added bus {name} ({reg})")).await?;
    Ok(Json(id))
}
async fn edit_bus(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(b): Json<Bus>) -> Reply<()> {
    need(me.role.runs())?;
    let old: Bus = sqlx::query_as(&format!("{BUS} WHERE b.id = ?")).bind(id).fetch_one(&app.db).await?;
    within(&me, old.agency_id)?;
    let (name, reg) = check_bus(&b)?;
    if !["active", "maintenance", "retired"].contains(&b.status.as_str()) {
        return bad("A bus is active, in maintenance or retired.");
    }
    let ahead: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM trips WHERE bus_id = ? AND status IN ('scheduled', 'running')")
        .bind(id)
        .fetch_one(&app.db)
        .await?;
    // a new look is fine any time, but people have booked these seats
    let reseated = places(old.layout, old.body) != places(b.layout, b.body);
    if ahead > 0 && (reseated || b.status == "retired") {
        return Err(clash(format!(
            "This bus still has {ahead} trips ahead. Cancel them before retiring it or picking a model or seats with other places."
        )));
    }
    sqlx::query("UPDATE buses SET name = ?, reg = ?, layout = ?, body = ?, livery = ?, amenities = ?, status = ? WHERE id = ?")
        .bind(&name)
        .bind(&reg)
        .bind(b.layout)
        .bind(b.body)
        .bind(b.livery)
        .bind(b.amenities.trim())
        .bind(&b.status)
        .bind(id)
        .execute(&app.db)
        .await
        .map_err(reg_taken)?;
    note(&app.db, &me, Some(old.agency_id), format!("Changed bus {name} ({reg}), now {}", b.status)).await?;
    Ok(Json(()))
}

const JOB: &str = "SELECT j.*, b.name || ' · ' || b.reg AS bus, a.name AS agency FROM jobs j JOIN buses b ON b.id = j.bus_id JOIN agencies a ON a.id = b.agency_id ";
async fn jobs(State(app): Here, Who(me): Who) -> Reply<Vec<Job>> {
    need(me.role.repairs() || me.role == Role::Driver)?;
    Ok(Json(
        sqlx::query_as(&format!(
            "{JOB} WHERE ?1 IS NULL OR b.agency_id = ?1 ORDER BY j.closed_at IS NOT NULL, j.blocks DESC, j.id DESC LIMIT 300"
        ))
        .bind(scope(&me)?)
        .fetch_all(&app.db)
        .await?,
    ))
}
#[derive(Deserialize)]
struct NewJob {
    bus_id: i64,
    title: String,
    blocks: bool,
}
/// Anyone in the agency can report a fault; a driver can't pull the bus off sale.
async fn open_job(State(app): Here, Who(me): Who, Json(j): Json<NewJob>) -> Reply<()> {
    let agency: i64 = sqlx::query_scalar("SELECT agency_id FROM buses WHERE id = ?").bind(j.bus_id).fetch_one(&app.db).await?;
    within(&me, agency)?;
    let title = j.title.trim();
    if title.is_empty() || title.len() > 200 {
        return bad("Say what is wrong, in a line.");
    }
    let blocks = j.blocks && me.role.repairs();
    sqlx::query("INSERT INTO jobs (bus_id, title, blocks, opened_by, opened_at) VALUES (?, ?, ?, ?, ?)")
        .bind(j.bus_id)
        .bind(title)
        .bind(blocks)
        .bind(&me.name)
        .bind(now())
        .execute(&app.db)
        .await?;
    if blocks {
        sqlx::query("UPDATE buses SET status = 'maintenance' WHERE id = ? AND status = 'active'").bind(j.bus_id).execute(&app.db).await?;
    }
    note(&app.db, &me, Some(agency), format!("Reported a fault: {title}")).await?;
    Ok(Json(()))
}
async fn close_job(State(app): Here, Who(me): Who, Path(id): Path<i64>) -> Reply<()> {
    need(me.role.repairs())?;
    let (bus, agency, title): (i64, i64, String) = sqlx::query_as(
        "SELECT j.bus_id, b.agency_id, j.title FROM jobs j JOIN buses b ON b.id = j.bus_id WHERE j.id = ? AND j.closed_at IS NULL",
    )
    .bind(id)
    .fetch_one(&app.db)
    .await?;
    within(&me, agency)?;
    sqlx::query("UPDATE jobs SET closed_by = ?, closed_at = ? WHERE id = ?").bind(&me.name).bind(now()).bind(id).execute(&app.db).await?;
    // back on the road once nothing serious is left
    sqlx::query("UPDATE buses SET status = 'active' WHERE id = ?1 AND status = 'maintenance' AND NOT EXISTS (SELECT 1 FROM jobs WHERE bus_id = ?1 AND blocks = 1 AND closed_at IS NULL)")
        .bind(bus)
        .execute(&app.db)
        .await?;
    note(&app.db, &me, Some(agency), format!("Finished a repair: {title}")).await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------- trips

/// Trips from yesterday on. Drivers get only their own.
async fn trips(State(app): Here, Who(me): Who) -> Reply<Vec<Trip>> {
    need(me.role.runs() || me.role == Role::Driver)?;
    let driver = (me.role == Role::Driver).then_some(me.id);
    Ok(Json(
        sqlx::query_as(&format!(
            "{TRIP} WHERE (?1 IS NULL OR b.agency_id = ?1) AND (?2 IS NULL OR t.driver_id = ?2) AND (t.depart_at > ?3 OR t.status = 'running') ORDER BY t.depart_at LIMIT 1500"
        ))
        .bind(scope(&me)?)
        .bind(driver)
        .bind(now() - DAY)
        .fetch_all(&app.db)
        .await?,
    ))
}
async fn check_driver(app: App, id: Option<i64>, agency: i64) -> Result<(), Fail> {
    let Some(id) = id else { return Ok(()) };
    let ok: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id = ? AND agency_id = ? AND role = 'driver' AND active = 1")
        .bind(id)
        .bind(agency)
        .fetch_optional(&app.db)
        .await?;
    if ok.is_none() { bad("That driver isn't working for this agency.") } else { Ok(()) }
}
/// A bus or a driver can't be in two places at once.
const BUSY: &str = "SELECT depart_at FROM trips WHERE status IN ('scheduled', 'running') AND id <> ?1 AND depart_at < ?3 AND depart_at + minutes * 60 > ?2 AND ";

async fn add_trips(State(app): Here, Who(me): Who, Json(n): Json<NewTrip>) -> Reply<i64> {
    need(me.role.runs())?;
    let bus: Bus = sqlx::query_as(&format!("{BUS} WHERE b.id = ?")).bind(n.bus_id).fetch_one(&app.db).await?;
    within(&me, bus.agency_id)?;
    check_driver(app, n.driver_id, bus.agency_id).await?;
    let (Some(day), Some(time)) = (parse_date(&n.date), parse_time(&n.time)) else { return bad("Pick a date and a time.") };
    if !(1..=30).contains(&n.days) || !(50..=20_000).contains(&n.price) || !(50..=20_000).contains(&n.upper_price) {
        return bad("Between 1 and 30 days, and fares from ₹50 to ₹20,000.");
    }
    if bus.status == "retired" {
        return bad("That bus is retired.");
    }
    let minutes: i64 = sqlx::query_scalar("SELECT minutes FROM routes WHERE id = ?").bind(n.route_id).fetch_one(&app.db).await?;
    let first = day + time * 60;
    if first < now() || first > now() + 180 * DAY {
        return bad("The first departure has to be in the next six months.");
    }
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    for k in 0..n.days {
        let at = first + k * DAY;
        for (who, column, id) in [("bus", "bus_id", Some(n.bus_id)), ("driver", "driver_id", n.driver_id)] {
            let busy: Option<i64> = sqlx::query_scalar(&format!("{BUSY} {column} = ?4 LIMIT 1"))
                .bind(0)
                .bind(at)
                .bind(at + minutes * 60)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
            if let Some(other) = busy {
                return Err(clash(format!(
                    "On {} this {who} is still on the trip that leaves {} at {}. Nothing was added.",
                    nice_date(at),
                    nice_date(other),
                    hhmm(other)
                )));
            }
        }
        sqlx::query("INSERT INTO trips (bus_id, route_id, driver_id, depart_at, minutes, price, upper_price) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .bind(n.bus_id)
            .bind(n.route_id)
            .bind(n.driver_id)
            .bind(at)
            .bind(minutes)
            .bind(n.price)
            .bind(n.upper_price)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    note(&app.db, &me, Some(bus.agency_id), format!("Added {} trips for {} from {}", n.days, bus.name, nice_date(first))).await?;
    Ok(Json(n.days))
}
#[derive(Deserialize)]
struct Pick {
    driver_id: Option<i64>,
}
async fn set_driver(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(p): Json<Pick>) -> Reply<()> {
    need(me.role.runs())?;
    let t = find(&app.db, id).await?;
    within(&me, t.agency_id)?;
    check_driver(app, p.driver_id, t.agency_id).await?;
    if t.status != "scheduled" {
        return Err(clash("The driver can only change before the bus leaves."));
    }
    let busy: Option<i64> = sqlx::query_scalar(&format!("{BUSY} driver_id = ?4 LIMIT 1"))
        .bind(id)
        .bind(t.depart_at)
        .bind(t.arrive_at())
        .bind(p.driver_id)
        .fetch_optional(&app.db)
        .await?;
    if let Some(other) = busy {
        return Err(clash(format!("That driver is on the trip that leaves {} at {}.", nice_date(other), hhmm(other))));
    }
    sqlx::query("UPDATE trips SET driver_id = ? WHERE id = ?").bind(p.driver_id).bind(id).execute(&app.db).await?;
    Ok(Json(()))
}
/// Call a trip off: every booking on it closes, and whoever paid is owed all of it.
async fn cancel_trip(State(app): Here, Who(me): Who, Path(id): Path<i64>) -> Reply<i64> {
    need(me.role.runs())?;
    let t = find(&app.db, id).await?;
    within(&me, t.agency_id)?;
    let n = sqlx::query("UPDATE trips SET status = 'cancelled' WHERE id = ? AND status = 'scheduled'").bind(id).execute(&app.db).await?;
    if n.rows_affected() == 0 {
        return Err(clash("Only a trip that hasn't left can be cancelled."));
    }
    let open =
        list(&app.db, "k.trip_id = CAST(? AS INTEGER) AND k.status IN ('held', 'checking', 'confirmed')", &[Some(id.to_string())]).await?;
    for b in &open {
        close(&app.db, b, if b.status == "held" { 0 } else { b.total }, "The agency cancelled this trip").await?;
    }
    note(&app.db, &me, Some(t.agency_id), format!("Cancelled {} of {}; {} bookings closed", t.name, nice_date(t.depart_at), open.len()))
        .await?;
    Ok(Json(open.len() as i64))
}

async fn my_trip(app: App, me: &Me, id: i64) -> Result<Trip, Fail> {
    let t = find(&app.db, id).await?;
    if me.role != Role::Driver || t.driver_id != Some(me.id) {
        return denied();
    }
    Ok(t)
}
async fn start(State(app): Here, Who(me): Who, Path(id): Path<i64>) -> Reply<()> {
    let t = my_trip(app, &me, id).await?;
    let bus: String = sqlx::query_scalar("SELECT status FROM buses WHERE id = ?").bind(t.bus_id).fetch_one(&app.db).await?;
    if bus != "active" {
        return Err(clash("This bus is off the road for repairs."));
    }
    if t.depart_at > now() + DAY / 2 || t.arrive_at() < now() {
        return bad("You can start a trip from 12 hours before it leaves until it is due to arrive.");
    }
    let n = sqlx::query(
        "UPDATE trips SET status = 'running' WHERE id = ?1 AND status = 'scheduled' AND NOT EXISTS (SELECT 1 FROM trips WHERE status = 'running' AND (driver_id = ?2 OR bus_id = ?3))",
    )
    .bind(id)
    .bind(me.id)
    .bind(t.bus_id)
    .execute(&app.db)
    .await?;
    if n.rows_affected() == 0 {
        return Err(clash("Finish the trip that is already running first."));
    }
    note(&app.db, &me, None, format!("Started {} of {}", t.name, nice_date(t.depart_at))).await?;
    Ok(Json(()))
}
async fn finish(State(app): Here, Who(me): Who, Path(id): Path<i64>) -> Reply<()> {
    let t = find(&app.db, id).await?;
    within(&me, t.agency_id)?;
    // the office can finish a trip the driver forgot
    need(me.role.runs() || (me.role == Role::Driver && t.driver_id == Some(me.id)))?;
    let n = sqlx::query("UPDATE trips SET status = 'done' WHERE id = ? AND status = 'running'").bind(id).execute(&app.db).await?;
    if n.rows_affected() == 0 {
        return Err(clash("This trip isn't running."));
    }
    sqlx::query("DELETE FROM positions WHERE trip_id = ?").bind(id).execute(&app.db).await?;
    note(&app.db, &me, Some(t.agency_id), format!("Finished {} of {}", t.name, nice_date(t.depart_at))).await?;
    Ok(Json(()))
}
#[derive(Deserialize)]
struct Spot {
    lat: f64,
    lng: f64,
    speed: Option<f64>,
}
/// The driver's phone calls this every few seconds while the trip runs.
async fn position(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(p): Json<Spot>) -> Reply<()> {
    let t = my_trip(app, &me, id).await?;
    if t.status != "running" {
        return Err(clash("This trip isn't running."));
    }
    if !(-90.0..=90.0).contains(&p.lat) || !(-180.0..=180.0).contains(&p.lng) {
        return bad("That isn't a place on Earth.");
    }
    sqlx::query("INSERT INTO positions VALUES (?, ?, ?, ?, ?, 0) ON CONFLICT (trip_id) DO UPDATE SET lat = excluded.lat, lng = excluded.lng, speed = excluded.speed, at = excluded.at, demo = 0")
        .bind(id)
        .bind(p.lat)
        .bind(p.lng)
        .bind(p.speed.filter(|s| (0.0..250.0).contains(s)))
        .bind(now())
        .execute(&app.db)
        .await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------- bookings and money

#[derive(Deserialize)]
struct Filter {
    trip: Option<i64>,
    /// A status, or "refund" for money owed.
    show: Option<String>,
    /// PNR, name, phone, email or UPI reference.
    q: Option<String>,
}
async fn bookings(State(app): Here, Who(me): Who, Query(f): Query<Filter>) -> Reply<Vec<Booking>> {
    let agency = scope(&me)?;
    if me.role == Role::Driver {
        // the passenger list of a trip they drive, nothing else
        let t = my_trip(app, &me, f.trip.unwrap_or(0)).await?;
        return Ok(Json(list(&app.db, "k.trip_id = CAST(? AS INTEGER) AND k.status = 'confirmed'", &[Some(t.id.to_string())]).await?));
    }
    need(me.role.runs())?;
    let like = f.q.map(|q| q.trim().to_string()).filter(|q| !q.is_empty()).map(|q| format!("%{}%", q.replace(['%', '_'], "")));
    Ok(Json(
        list(
            &app.db,
            "(?1 IS NULL OR b.agency_id = CAST(?1 AS INTEGER)) AND (?2 IS NULL OR k.trip_id = CAST(?2 AS INTEGER))
             AND (?3 IS NULL OR k.status = ?3 OR (?3 = 'refund' AND k.refund > 0 AND k.refunded_at IS NULL))
             AND (?4 IS NULL OR k.pnr LIKE ?4 OR u.name LIKE ?4 OR k.phone LIKE ?4 OR k.email LIKE ?4 OR k.utr LIKE ?4)",
            &[agency.map(|a| a.to_string()), f.trip.map(|t| t.to_string()), f.show.filter(|s| !s.is_empty()), like],
        )
        .await?,
    ))
}
#[derive(Deserialize, Default)]
struct Amount {
    refund: Option<i64>,
}
/// confirm: the money is in the agency's account. reject: it isn't. cancel: call it off. refunded: the money went back.
async fn settle(State(app): Here, Who(me): Who, Path((pnr, what)): Path<(String, String)>, Json(a): Json<Amount>) -> Reply<Booking> {
    need(me.role.runs())?;
    let b = load(&app.db, &pnr).await?;
    within(&me, b.trip.agency_id)?;
    let said = match (what.as_str(), b.status.as_str()) {
        ("confirm", "checking") => {
            let n = sqlx::query("UPDATE bookings SET status = 'confirmed', confirmed_at = ? WHERE pnr = ? AND status = 'checking'")
                .bind(now())
                .bind(&pnr)
                .execute(&app.db)
                .await?;
            if n.rows_affected() == 0 {
                return Err(clash("This booking just changed. Please look again."));
            }
            format!("Confirmed {pnr}: ₹{} arrived, reference {}", b.total, b.utr)
        }
        ("reject", "checking") => {
            close(&app.db, &b, 0, "The agency couldn't find this payment").await?;
            format!("Rejected {pnr}: no payment found for reference {}", b.utr)
        }
        ("cancel", "held" | "checking" | "confirmed") => {
            let refund = if b.status == "held" { 0 } else { a.refund.unwrap_or(b.total).clamp(0, b.total) };
            close(&app.db, &b, refund, "Cancelled by the agency").await?;
            format!("Cancelled {pnr}, refund due ₹{refund}")
        }
        ("refunded", "cancelled") if b.refund > 0 && !b.refunded => {
            sqlx::query("UPDATE bookings SET refunded_at = ? WHERE pnr = ?").bind(now()).bind(&pnr).execute(&app.db).await?;
            format!("Marked ₹{} for {pnr} as sent back", b.refund)
        }
        _ => return Err(clash("That doesn't fit this booking any more. Please look again.")),
    };
    note(&app.db, &me, Some(b.trip.agency_id), said).await?;
    Ok(Json(load(&app.db, &pnr).await?))
}
async fn boarded(State(app): Here, Who(me): Who, Path(id): Path<i64>, Json(on): Json<On>) -> Reply<()> {
    let trip: i64 = sqlx::query_scalar(
        "SELECT s.trip_id FROM seats s JOIN bookings k ON k.id = s.booking_id WHERE s.id = ? AND k.status = 'confirmed'",
    )
    .bind(id)
    .fetch_one(&app.db)
    .await?;
    my_trip(app, &me, trip).await?;
    sqlx::query("UPDATE seats SET boarded = ? WHERE id = ?").bind(on.on).bind(id).execute(&app.db).await?;
    Ok(Json(()))
}

// ---------------------------------------------------------------- admin only

async fn new_route(State(app): Here, Who(me): Who, Json(mut r): Json<Route>) -> Reply<i64> {
    need(me.role == Role::Admin)?;
    let name = |s: &str| !s.trim().is_empty() && s.len() <= 60;
    let stops = |l: &[Stop]| {
        (1..=8).contains(&l.len())
            && l.iter().all(|s| name(&s.name) && (6.0..38.0).contains(&s.lat) && (68.0..98.0).contains(&s.lng) && s.off.abs() <= 600)
    };
    (r.from, r.to) = (r.from.trim().to_uppercase(), r.to.trim().to_uppercase());
    let code = |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase());
    if !code(&r.from) || !code(&r.to) || r.from == r.to || !name(&r.from_name) || !name(&r.to_name) {
        return bad("Give two different cities, each with a three-letter code.");
    }
    if !(10..=4000).contains(&r.km) || !(30..=4000).contains(&r.minutes) || !stops(&r.board) || !stops(&r.drop) {
        return bad("Check the distance, the time and the stops: each needs a name and a position inside India.");
    }
    // ponytail: straight lines between the stops; ask OSRM for the road if admins add many routes
    r.line = r.board.iter().chain(&r.drop).map(|s| [s.lng, s.lat]).collect();
    let id = add_route(&app.db, &r).await.map_err(|e| if taken(&e) { clash("That route is already here.") } else { e.into() })?;
    note(&app.db, &me, None, format!("Added the route {} to {}", r.from_name, r.to_name)).await?;
    Ok(Json(id))
}
async fn events(State(app): Here, Who(me): Who) -> Reply<Vec<Event>> {
    need(me.role.owns())?;
    Ok(Json(
        sqlx::query_as("SELECT at, who, what FROM events WHERE ?1 IS NULL OR agency_id = ?1 ORDER BY id DESC LIMIT 200")
            .bind(scope(&me)?)
            .fetch_all(&app.db)
            .await?,
    ))
}
