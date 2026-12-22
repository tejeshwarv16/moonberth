//! The whole API, driven through its router with an in-memory database.

use super::*;
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use moonberth_shared::*;
use serde_json::{Value, json};
use tower::ServiceExt;

struct World {
    app: App,
    web: Router,
}
impl World {
    async fn new() -> World {
        let db = open(":memory:").await.unwrap();
        let app: App = Box::leak(Box::new(Ctx { db, demo: false, secure: false, fails: Mutex::default() }));
        World { app, web: router(app) }
    }
    /// Send a request as whoever `cookie` belongs to.
    async fn call(&self, cookie: &str, method: &str, path: &str, body: Value) -> (u16, Value, String) {
        let req = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header("content-type", "application/json")
            .header("cookie", cookie);
        let res = self.web.clone().oneshot(req.body(Body::from(body.to_string())).unwrap()).await.unwrap();
        let code = res.status().as_u16();
        let set = res.headers().get("set-cookie").map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string()).unwrap_or_default();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null), set)
    }
    async fn ok(&self, cookie: &str, method: &str, path: &str, body: Value) -> Value {
        let (code, v, _) = self.call(cookie, method, path, body).await;
        assert_eq!(code, 200, "{method} {path}: {v}");
        v
    }
    async fn traveller(&self, name: &str) -> String {
        let (code, v, cookie) = self
            .call(
                "",
                "POST",
                "/signup",
                json!({"name": name, "email": format!("{name}@mail.in"), "phone": "9876543210", "password": "long enough"}),
            )
            .await;
        assert_eq!(code, 200, "{v}");
        cookie
    }
    async fn admin(&self) -> String {
        let hash = accounts::hash("admin password".into()).await.unwrap();
        accounts::add(&self.app.db, "Boss", "boss@mail.in", "", hash, Role::Admin, None).await.unwrap();
        self.call("", "POST", "/login", json!({"email": "BOSS@mail.in", "password": "admin password"})).await.2
    }
    async fn agency(&self, name: &str) -> (String, i64) {
        let (code, v, cookie) = self
            .call("", "POST", "/agency-signup", json!({"agency": name, "city": "Pune", "upi": format!("{name}@okbank"), "name": "Owner", "email": format!("{name}@agency.in"), "phone": "9876543211", "password": "long enough"}))
            .await;
        assert_eq!(code, 200, "{v}");
        (cookie, v["agency_id"].as_i64().unwrap())
    }
    async fn staff(&self, owner: &str, role: &str, email: &str) -> (String, i64) {
        let pw =
            self.ok(owner, "POST", "/console/people", json!({"name": role, "email": email, "phone": "9876543212", "role": role})).await;
        let (code, v, cookie) = self.call("", "POST", "/login", json!({"email": email, "password": pw})).await;
        assert_eq!(code, 200, "{v}");
        (cookie, v["id"].as_i64().unwrap())
    }
    async fn bus(&self, owner: &str, reg: &str) -> i64 {
        self.ok(
            owner,
            "POST",
            "/console/buses",
            json!({"name": "orion", "reg": reg, "layout": "mixed", "livery": 2, "amenities": "Wi-Fi,Water"}),
        )
        .await
        .as_i64()
        .unwrap()
    }
}
fn tomorrow() -> String {
    date_key(now() + DAY)
}
fn new_trip(bus: i64, driver: Option<i64>, days: i64) -> Value {
    json!({"bus_id": bus, "route_id": 1, "date": tomorrow(), "time": "21:30", "days": days, "price": 1000, "upper_price": 1400, "driver_id": driver})
}
fn booking(trip: i64, labels: &[&str]) -> Value {
    let seats: Vec<Value> = labels.iter().map(|l| json!({"label": l, "name": "Asha", "age": 30, "gender": "Female", "fare": 1})).collect();
    json!({"trip": trip, "seats": seats, "board": 0, "drop": 1, "phone": "9876543210", "email": "a@b.in", "flexi": true, "dinner": false})
}
async fn search(w: &World) -> Vec<Value> {
    w.ok("", "GET", &format!("/search?route=1&date={}", tomorrow()), json!(null)).await.as_array().unwrap().clone()
}

#[tokio::test]
async fn from_sign_up_to_arrival() {
    let w = World::new().await;
    let admin = w.admin().await;
    let (owner, agency) = w.agency("comet").await;
    let (driver, driver_id) = w.staff(&owner, "driver", "driver@agency.in").await;
    let bus = w.bus(&owner, "MH 12 AB 1234").await;
    assert_eq!(w.ok(&owner, "POST", "/console/trips", new_trip(bus, Some(driver_id), 2)).await, 2);

    // nothing is on sale until the admin says so
    assert!(search(&w).await.is_empty());
    assert_eq!(w.call(&owner, "POST", &format!("/console/agencies/{agency}/status"), json!({"status": "approved"})).await.0, 403);
    w.ok(&admin, "POST", &format!("/console/agencies/{agency}/status"), json!({"status": "approved"})).await;
    let found = search(&w).await;
    assert_eq!((found.len(), &found[0]["name"], &found[0]["driver"]), (1, &json!("ORION"), &Value::Null));
    let trip = found[0]["id"].as_i64().unwrap();

    let asha = w.traveller("asha").await;
    assert_eq!(w.call("", "POST", "/bookings", booking(trip, &["1A"])).await.0, 401);
    let b = w.ok(&asha, "POST", "/bookings", booking(trip, &["1A", "U1"])).await;
    // priced here: the browser said ₹1
    assert_eq!((&b["base"], &b["total"], &b["status"]), (&json!(2400), &json!(2400 + 120 + CANCELLATION), &json!("held")));
    let pnr = b["pnr"].as_str().unwrap().to_string();

    // no tracking and no driver until the agency has seen the money
    let track = format!("/track/{pnr}");
    assert_eq!(w.call(&asha, "GET", &track, json!(null)).await.0, 403);
    assert_eq!(w.call(&asha, "POST", &format!("/bookings/{pnr}/paid"), json!({"utr": "123"})).await.0, 400);
    w.ok(&asha, "POST", &format!("/bookings/{pnr}/paid"), json!({"utr": "412345678901"})).await;
    assert_eq!(w.call(&asha, "GET", &track, json!(null)).await.0, 403);
    assert_eq!(w.call(&driver, "POST", &format!("/console/bookings/{pnr}/confirm"), json!({})).await.0, 403);
    w.ok(&owner, "POST", &format!("/console/bookings/{pnr}/confirm"), json!({})).await;

    let t = w.ok(&asha, "GET", &track, json!(null)).await;
    assert_eq!((&t["driver"]["phone"], &t["position"]), (&json!("9876543212"), &Value::Null));
    assert!(t["route"]["line"].as_array().unwrap().len() > 50);
    let ravi = w.traveller("ravi").await;
    assert_eq!(w.call(&ravi, "GET", &track, json!(null)).await.0, 404, "someone else's ticket");

    // the driver sees who is on board, starts, and the bus shows up for everyone allowed
    let list = w.ok(&driver, "GET", &format!("/console/bookings?trip={trip}"), json!(null)).await;
    let seat = list[0]["seats"][0]["id"].as_i64().unwrap();
    let here = format!("/console/trips/{trip}/position");
    assert_eq!(w.call(&driver, "POST", &here, json!({"lat": 13.0, "lng": 77.5})).await.0, 409, "not started");
    sqlx::query("UPDATE trips SET depart_at = ? WHERE id = ?").bind(now() + 600).bind(trip).execute(&w.app.db).await.unwrap();
    w.ok(&driver, "POST", &format!("/console/trips/{trip}/start"), json!({})).await;
    w.ok(&driver, "POST", &format!("/console/seats/{seat}/boarded"), json!({"on": true})).await;
    w.ok(&driver, "POST", &here, json!({"lat": 13.0, "lng": 77.5, "speed": 60.0})).await;
    assert_eq!(w.call(&driver, "POST", &here, json!({"lat": 913.0, "lng": 77.5})).await.0, 400);
    assert_eq!(w.call(&owner, "POST", &here, json!({"lat": 1.0, "lng": 1.0})).await.0, 403, "only the driver's phone");
    assert_eq!(w.ok(&asha, "GET", &track, json!(null)).await["position"]["lat"], 13.0);
    for who in [&admin, &owner, &driver] {
        assert_eq!(w.ok(who, "GET", "/console/live", json!(null)).await.as_array().unwrap().len(), 1);
    }
    assert_eq!(w.call(&asha, "GET", "/console/live", json!(null)).await.0, 403);

    // over: rate it once, and the position is gone
    assert_eq!(w.call(&asha, "POST", &format!("/bookings/{pnr}/review"), json!({"stars": 5})).await.0, 400);
    w.ok(&driver, "POST", &format!("/console/trips/{trip}/finish"), json!({})).await;
    assert_eq!(w.call(&asha, "GET", &track, json!(null)).await.0, 403);
    w.ok(&asha, "POST", &format!("/bookings/{pnr}/review"), json!({"stars": 5})).await;
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM positions").fetch_one(&w.app.db).await.unwrap();
    assert_eq!(left, 0);
}

/// An approved agency with one bus on sale: owner, agency, bus and trip.
async fn on_sale(w: &World, name: &str, reg: &str) -> (String, i64, i64, i64) {
    let (owner, agency) = w.agency(name).await;
    sqlx::query("UPDATE agencies SET status = 'approved' WHERE id = ?").bind(agency).execute(&w.app.db).await.unwrap();
    let bus = w.bus(&owner, reg).await;
    w.ok(&owner, "POST", "/console/trips", new_trip(bus, None, 1)).await;
    let trip = sqlx::query_scalar("SELECT id FROM trips WHERE bus_id = ?").bind(bus).fetch_one(&w.app.db).await.unwrap();
    (owner, agency, bus, trip)
}

#[tokio::test]
async fn a_seat_sells_once() {
    let w = World::new().await;
    let (_, _, _, trip) = on_sale(&w, "comet", "MH 12 AB 1234").await;
    let (a, b) = (w.traveller("asha").await, w.traveller("ravi").await);
    let first = w.ok(&a, "POST", "/bookings", booking(trip, &["1A"])).await["pnr"].as_str().unwrap().to_string();
    let (code, v, _) = w.call(&b, "POST", "/bookings", booking(trip, &["1B", "1A"])).await;
    assert_eq!((code, v["error"].as_str().unwrap().contains("1A")), (409, true));
    assert_eq!(w.ok("", "GET", &format!("/trips/{trip}"), json!(null)).await, json!(["1A"]), "a refused booking holds nothing");
    for bad in [booking(trip, &["9Z"]), booking(trip, &[]), booking(trip, &["1A", "1B", "1C", "2A", "2B", "2C", "3A"])] {
        assert_eq!(w.call(&b, "POST", "/bookings", bad).await.0, 400);
    }

    // the hold runs out, so the seat is free again, and the late payer is owed the money
    sqlx::query("UPDATE bookings SET hold_until = 0").execute(&w.app.db).await.unwrap();
    let second = w.ok(&b, "POST", "/bookings", booking(trip, &["1A"])).await["pnr"].as_str().unwrap().to_string();
    let late = w.ok(&a, "POST", &format!("/bookings/{first}/paid"), json!({"utr": "412345678901"})).await;
    assert_eq!((&late["status"], &late["refund"]), (&json!("cancelled"), &late["total"]));
    let (code, v, _) = w.call(&b, "POST", &format!("/bookings/{second}/paid"), json!({"utr": "412345678901"})).await;
    assert_eq!(code, 409, "one payment, one booking: {v}");

    // paid late, but nobody took the seat: it's still theirs
    let third = w.ok(&a, "POST", "/bookings", booking(trip, &["2A"])).await["pnr"].as_str().unwrap().to_string();
    sqlx::query("UPDATE bookings SET hold_until = 0 WHERE pnr = ?").bind(&third).execute(&w.app.db).await.unwrap();
    travel::expire(&w.app.db).await.unwrap();
    assert_eq!(w.ok(&a, "POST", &format!("/bookings/{third}/paid"), json!({"utr": "412345678902"})).await["status"], "checking");
    assert_eq!(w.ok("", "GET", &format!("/trips/{trip}"), json!(null)).await, json!(["1A", "2A"]));
}

#[tokio::test]
async fn agencies_cannot_see_each_other() {
    let w = World::new().await;
    let (comet, comet_id, bus, trip) = on_sale(&w, "comet", "MH 12 AB 1234").await;
    let (rival, _, rival_bus, _) = on_sale(&w, "rival", "MH 12 AB 9999").await;
    let asha = w.traveller("asha").await;
    let pnr = w.ok(&asha, "POST", "/bookings", booking(trip, &["1A"])).await["pnr"].as_str().unwrap().to_string();
    w.ok(&asha, "POST", &format!("/bookings/{pnr}/paid"), json!({"utr": "412345678901"})).await;

    for (path, count) in
        [("/console/bookings", 0), ("/console/buses", 1), ("/console/trips", 1), ("/console/people", 1), ("/console/agencies", 1)]
    {
        assert_eq!(w.ok(&rival, "GET", path, json!(null)).await.as_array().unwrap().len(), count, "{path}");
    }
    let edited = json!({"name": "STOLEN", "reg": "MH 12 AB 1234", "layout": "mixed", "livery": 2, "amenities": "", "status": "active"});
    for (method, path, body) in [
        ("POST", format!("/console/bookings/{pnr}/confirm"), json!({})),
        ("POST", format!("/console/trips/{trip}/cancel"), json!({})),
        ("POST", format!("/console/trips/{trip}/driver"), json!({"driver_id": null})),
        ("GET", format!("/console/live/{trip}"), json!(null)),
        ("PUT", format!("/console/buses/{bus}"), edited),
        ("PUT", format!("/console/agencies/{comet_id}"), json!({"phone": "9876543210", "city": "X", "upi": "thief@okbank"})),
        ("POST", "/console/jobs".into(), json!({"bus_id": bus, "title": "x", "blocks": true})),
        ("POST", "/console/trips".into(), new_trip(bus, None, 1)),
    ] {
        assert_eq!(w.call(&rival, method, &path, body).await.0, 404, "{path}");
    }
    // staff can't be planted in another agency either
    w.ok(
        &rival,
        "POST",
        "/console/people",
        json!({"name": "Spy", "email": "spy@x.in", "phone": "9876543219", "role": "manager", "agency_id": comet_id}),
    )
    .await;
    assert_eq!(w.ok(&comet, "GET", "/console/people", json!(null)).await.as_array().unwrap().len(), 1);
    assert_eq!(
        w.call(&rival, "POST", "/console/people", json!({"name": "Spy", "email": "s2@x.in", "phone": "9876543219", "role": "admin"}))
            .await
            .0,
        400
    );
    let _ = rival_bus;
}

#[tokio::test]
async fn every_role_has_its_limits() {
    let w = World::new().await;
    let (owner, agency, bus, trip) = on_sale(&w, "comet", "MH 12 AB 1234").await;
    let (manager, _) = w.staff(&owner, "manager", "m@agency.in").await;
    let (driver, driver_id) = w.staff(&owner, "driver", "d@agency.in").await;
    let (fixer, fixer_id) = w.staff(&owner, "maintenance", "f@agency.in").await;
    let asha = w.traveller("asha").await;
    let hire = json!({"name": "x", "email": "x@x.in", "phone": "9876543219", "role": "driver"});
    let details = json!({"phone": "9876543210", "city": "Pune", "upi": "me@okbank"});
    // who may do what: owner, manager, driver, maintenance, traveller, nobody
    for (method, path, body, codes) in [
        ("GET", "/console/overview".into(), json!(null), [200, 200, 403, 403, 403, 401]),
        ("GET", "/console/bookings".into(), json!(null), [200, 200, 404, 403, 403, 401]),
        ("GET", "/console/buses".into(), json!(null), [200, 200, 403, 200, 403, 401]),
        ("GET", "/console/live".into(), json!(null), [200, 200, 200, 200, 403, 401]),
        ("GET", "/console/events".into(), json!(null), [200, 403, 403, 403, 403, 401]),
        ("PUT", format!("/console/agencies/{agency}"), details, [200, 403, 403, 403, 403, 401]),
        ("POST", "/console/people".into(), hire, [200, 403, 403, 403, 403, 401]),
        (
            "POST",
            "/console/routes".into(),
            json!({"from": "X", "from_name": "", "to": "Y", "to_name": "", "km": 1, "minutes": 1, "board": [], "drop": []}),
            [403, 403, 403, 403, 403, 401],
        ),
    ] {
        for (who, code) in [&owner, &manager, &driver, &fixer, &asha, &String::new()].into_iter().zip(codes) {
            assert_eq!(w.call(who, method, &path, body.clone()).await.0, code, "{method} {path} {code}");
        }
    }
    assert_eq!(w.call(&owner, "POST", "/bookings", booking(trip, &["1A"])).await.0, 403, "staff don't book as travellers");

    // a serious fault takes the bus off sale until it is fixed; a driver can report but not decide
    let report = |blocks| json!({"bus_id": bus, "title": "Brakes squeal", "blocks": blocks});
    w.ok(&driver, "POST", "/console/jobs", report(true)).await;
    assert_eq!(search(&w).await.len(), 1);
    w.ok(&fixer, "POST", "/console/jobs", report(true)).await;
    assert!(search(&w).await.is_empty());
    assert_eq!(w.call(&asha, "POST", "/bookings", booking(trip, &["1A"])).await.0, 409);
    let jobs = w.ok(&fixer, "GET", "/console/jobs", json!(null)).await;
    let serious = jobs.as_array().unwrap().iter().find(|j| j["blocks"] == true).unwrap()["id"].as_i64().unwrap();
    assert_eq!(w.call(&driver, "POST", &format!("/console/jobs/{serious}/close"), json!({})).await.0, 403);
    w.ok(&fixer, "POST", &format!("/console/jobs/{serious}/close"), json!({})).await;
    assert_eq!(search(&w).await.len(), 1);

    // one bus or driver, one place
    let (code, v, _) = w.call(&manager, "POST", "/console/trips", new_trip(bus, None, 3)).await;
    assert_eq!((code, v["error"].as_str().unwrap().contains("bus")), (409, true));
    let other = w.bus(&owner, "MH 12 AB 7777").await;
    w.ok(&manager, "POST", &format!("/console/trips/{trip}/driver"), json!({"driver_id": driver_id})).await;
    assert_eq!(w.call(&manager, "POST", "/console/trips", new_trip(other, Some(driver_id), 1)).await.0, 409);
    assert_eq!(w.call(&manager, "POST", "/console/trips", new_trip(other, Some(fixer_id), 1)).await.0, 400, "not a driver");

    // the model must suit the seats, and booked seats can't vanish with a shorter one
    let look = |body, layout| json!({"name": "ORION", "reg": "MH 12 AB 1234", "layout": layout, "body": body, "livery": 2, "amenities": "", "status": "active"});
    let at = format!("/console/buses/{bus}");
    assert_eq!(w.call(&owner, "PUT", &at, look("midi", "mixed")).await.0, 400, "no berths in a midi");
    assert_eq!(w.call(&owner, "PUT", &at, look("spaceship", "mixed")).await.0, 422);
    assert_eq!(w.call(&owner, "PUT", &at, look("express", "mixed")).await.0, 409, "fewer seats while trips are on sale");
    w.ok(&manager, "PUT", &at, look("double", "mixed")).await;
    assert_eq!(search(&w).await[0]["body"], "double");
    let short = json!({"name": "HILL", "reg": "MH 12 AB 8888", "layout": "seats22", "body": "hill", "livery": 1, "amenities": ""});
    w.ok(&owner, "POST", "/console/buses", short).await;

    // switched off means signed out
    w.ok(&owner, "POST", &format!("/console/people/{fixer_id}/active"), json!({"on": false})).await;
    assert_eq!(w.call(&fixer, "GET", "/console/buses", json!(null)).await.0, 401);
    let admin = w.admin().await;
    w.ok(&admin, "POST", &format!("/console/agencies/{agency}/status"), json!({"status": "suspended"})).await;
    assert_eq!(w.call(&owner, "GET", "/console/buses", json!(null)).await.0, 401);
    assert!(search(&w).await.is_empty());
}

#[tokio::test]
async fn cancelling_and_refunds() {
    let w = World::new().await;
    let (owner, _, _, trip) = on_sale(&w, "comet", "MH 12 AB 1234").await;
    let asha = w.traveller("asha").await;
    let mut pnrs = vec![];
    for (k, seat) in ["1A", "1B", "1C"].iter().enumerate() {
        let pnr = w.ok(&asha, "POST", "/bookings", booking(trip, &[seat])).await["pnr"].as_str().unwrap().to_string();
        w.ok(&asha, "POST", &format!("/bookings/{pnr}/paid"), json!({"utr": format!("41234567890{k}")})).await;
        pnrs.push(pnr);
    }
    assert_eq!(w.call(&asha, "POST", "/bookings", booking(trip, &["2A"])).await.0, 409, "three unpaid at most");
    // free cancellation gives back all but its own price
    let b = w.ok(&asha, "POST", &format!("/bookings/{}/cancel", pnrs[0]), json!({})).await;
    assert_eq!(b["refund"].as_i64().unwrap(), b["total"].as_i64().unwrap() - CANCELLATION);
    let r = w.ok(&owner, "POST", &format!("/console/bookings/{}/reject", pnrs[1]), json!({})).await;
    assert_eq!((&r["status"], &r["refund"]), (&json!("cancelled"), &json!(0)));
    // the agency calls the trip off: everything back
    assert_eq!(w.ok(&owner, "POST", &format!("/console/trips/{trip}/cancel"), json!({})).await, 1);
    let owed = w.ok(&owner, "GET", "/console/bookings?show=refund", json!(null)).await;
    assert_eq!(owed.as_array().unwrap().len(), 2);
    let done = format!("/console/bookings/{}/refunded", pnrs[2]);
    w.ok(&owner, "POST", &done, json!({})).await;
    assert_eq!(w.call(&owner, "POST", &done, json!({})).await.0, 409, "only once");
    assert_eq!(w.ok("", "GET", &format!("/trips/{trip}"), json!(null)).await, json!([]));
}

#[tokio::test]
async fn passwords() {
    let w = World::new().await;
    let asha = w.traveller("asha").await;
    let login = |p: &str| json!({"email": "asha@mail.in", "password": p});
    let phone = w.call("", "POST", "/login", login("long enough")).await.2;
    assert_eq!(
        w.call("", "POST", "/signup", json!({"name": "a", "email": "ASHA@mail.in", "phone": "9876543210", "password": "long enough"}))
            .await
            .0,
        409
    );
    assert_eq!(w.call(&asha, "POST", "/password", json!({"old": "wrong", "new": "even longer"})).await.0, 400);
    w.ok(&asha, "POST", "/password", json!({"old": "long enough", "new": "even longer"})).await;
    assert_eq!(w.ok(&phone, "GET", "/me", json!(null)).await, Value::Null, "other devices are signed out");
    assert_eq!(w.ok(&asha, "GET", "/me", json!(null)).await["role"], "customer");
    w.ok(&asha, "POST", "/logout", json!({})).await;
    assert_eq!(w.ok(&asha, "GET", "/me", json!(null)).await, Value::Null);
    for _ in 0..6 {
        assert_eq!(w.call("", "POST", "/login", login("nope")).await.0, 401);
    }
    assert_eq!(w.call("", "POST", "/login", login("even longer")).await.0, 429);
}

#[tokio::test]
async fn the_demo_world_runs() {
    let w = World::new().await;
    let dir = std::env::temp_dir().join(format!("moonberth-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("x.db");
    demo::seed(&w.app.db, file.to_str().unwrap()).await.unwrap();
    demo::beat(&w.app.db, 0).await.unwrap();
    let text = std::fs::read_to_string(dir.join("demo-logins.txt")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let password = text.lines().find_map(|l| l.strip_prefix("Password for all of them: ")).unwrap();
    for id in 1..=16 {
        let list = w.ok("", "GET", &format!("/search?route={id}&date={}", tomorrow()), json!(null)).await;
        assert_eq!(list.as_array().unwrap().len(), 7, "seven agencies on route {id}");
    }
    let me = w.call("", "POST", "/login", json!({"email": "traveller@demo.moonberth.test", "password": password})).await.2;
    let mine = w.ok(&me, "GET", "/bookings", json!(null)).await;
    let track = w.ok(&me, "GET", &format!("/track/{}", mine[0]["pnr"].as_str().unwrap()), json!(null)).await;
    assert_eq!(track["position"]["demo"], true);
    // a second start adds nothing
    let trips: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM trips").fetch_one(&w.app.db).await.unwrap();
    demo::seed(&w.app.db, "unused").await.unwrap();
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM trips").fetch_one(&w.app.db).await.unwrap(), trips);
}

#[test]
fn halfway_is_halfway() {
    let line = [[77.0, 13.0], [77.0, 14.0], [77.0, 16.0]];
    assert_eq!(demo::along(&line, 0.5), Some([77.0, 14.5]));
    assert_eq!(demo::along(&line, 9.0), Some([77.0, 16.0]));
    assert_eq!(demo::along(&[], 0.5), None);
}
