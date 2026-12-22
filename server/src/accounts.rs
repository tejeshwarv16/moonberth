//! Sign-up, sign-in and sessions.

use crate::{App, Fail, Here, Reply, Who, bad, clash, now, set_cookie, taken};
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use moonberth_shared::{DAY, Me, Role, valid_email, valid_mobile, valid_upi};
use rand::Rng;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

const STAY: i64 = 30 * DAY;

/// Argon2 takes tens of milliseconds, so it runs off the async threads.
pub async fn hash(password: String) -> Result<String, Fail> {
    tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng)).map(|h| h.to_string())
    })
    .await
    .ok()
    .and_then(Result::ok)
    .ok_or(Fail(StatusCode::INTERNAL_SERVER_ERROR, "Couldn't save that password.".into()))
}
async fn matches(password: String, stored: String) -> bool {
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&stored).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
    })
    .await
    .unwrap_or(false)
}
pub fn secret(len: usize) -> String {
    const SET: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::rng();
    (0..len).map(|_| SET[rng.random_range(0..SET.len())] as char).collect()
}
fn digest(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn cookie(headers: &HeaderMap) -> Option<String> {
    let all = headers.get(header::COOKIE)?.to_str().ok()?;
    all.split(';').find_map(|c| c.trim().strip_prefix("mb=")).map(digest)
}
/// The signed-in person, if the cookie is good, they are still active and their agency isn't suspended.
pub async fn session(app: App, headers: &HeaderMap) -> Result<Option<Me>, Fail> {
    let Some(token) = cookie(headers) else { return Ok(None) };
    let id: Option<i64> = sqlx::query_scalar("SELECT user_id FROM sessions WHERE token = ? AND expires_at > ?")
        .bind(token)
        .bind(now())
        .fetch_optional(&app.db)
        .await?;
    match id {
        Some(id) => person(&app.db, id).await,
        None => Ok(None),
    }
}
type Row = (i64, String, String, String, Role, Option<i64>, Option<String>, Option<String>);
async fn person(db: &SqlitePool, id: i64) -> Result<Option<Me>, Fail> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT u.id, u.name, u.email, u.phone, u.role, u.agency_id, a.name, a.status FROM users u LEFT JOIN agencies a ON a.id = u.agency_id
         WHERE u.id = ? AND u.active = 1 AND COALESCE(a.status, '') <> 'suspended'",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(id, name, email, phone, role, agency_id, agency, agency_status)| Me {
        id,
        name,
        email,
        phone,
        role,
        agency_id,
        agency,
        agency_status,
    }))
}
async fn welcome(app: App, id: i64) -> Result<impl IntoResponse + use<>, Fail> {
    let me = person(&app.db, id).await?.ok_or(Fail(StatusCode::FORBIDDEN, "This account is switched off.".into()))?;
    let token = secret(43);
    sqlx::query("DELETE FROM sessions WHERE expires_at < ?").bind(now()).execute(&app.db).await?;
    sqlx::query("INSERT INTO sessions VALUES (?, ?, ?)").bind(digest(&token)).bind(id).bind(now() + STAY).execute(&app.db).await?;
    Ok((set_cookie(&token, STAY, app.secure), Json(me)))
}

pub async fn me(State(app): Here, headers: HeaderMap) -> Reply<Option<Me>> {
    Ok(Json(session(app, &headers).await?))
}

#[derive(Deserialize)]
pub struct NewPerson {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub password: String,
}
/// Check and tidy the details every account needs.
pub fn tidy(name: &str, email: &str, phone: &str) -> Result<(String, String, String), Fail> {
    let (name, email, phone) = (name.trim(), email.trim().to_lowercase(), phone.trim());
    if name.is_empty() || name.len() > 80 {
        return bad("Please give a name.");
    }
    if !valid_email(&email) || email.len() > 120 {
        return bad("That email address doesn't look right.");
    }
    if !valid_mobile(phone) || phone.len() > 20 {
        return bad("Mobile numbers have ten digits, starting 6 to 9.");
    }
    Ok((name.into(), email, phone.into()))
}
fn strong(password: &str) -> Result<(), Fail> {
    if (8..=200).contains(&password.len()) { Ok(()) } else { bad("Passwords need at least 8 characters.") }
}

pub async fn signup(State(app): Here, Json(p): Json<NewPerson>) -> Result<impl IntoResponse, Fail> {
    let (name, email, phone) = tidy(&p.name, &p.email, &p.phone)?;
    strong(&p.password)?;
    let id = add(&app.db, &name, &email, &phone, hash(p.password).await?, Role::Customer, None).await?;
    welcome(app, id).await
}
pub async fn add(
    db: &SqlitePool,
    name: &str,
    email: &str,
    phone: &str,
    hash: String,
    role: Role,
    agency: Option<i64>,
) -> Result<i64, Fail> {
    sqlx::query("INSERT INTO users (name, email, phone, password, role, agency_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(name)
        .bind(email)
        .bind(phone)
        .bind(hash)
        .bind(role)
        .bind(agency)
        .bind(now())
        .execute(db)
        .await
        .map(|r| r.last_insert_rowid())
        .map_err(|e| if taken(&e) { clash("That email already has an account. Try signing in.") } else { e.into() })
}

#[derive(Deserialize)]
pub struct NewAgency {
    pub agency: String,
    pub city: String,
    pub upi: String,
    #[serde(flatten)]
    pub owner: NewPerson,
}
/// An agency starts out pending: its owner can set everything up, but nothing is on sale until the admin approves.
pub async fn agency_signup(State(app): Here, Json(a): Json<NewAgency>) -> Result<impl IntoResponse, Fail> {
    let (name, email, phone) = tidy(&a.owner.name, &a.owner.email, &a.owner.phone)?;
    strong(&a.owner.password)?;
    let (agency, city) = (a.agency.trim(), a.city.trim());
    if !(3..=40).contains(&agency.len()) || city.is_empty() || city.len() > 60 {
        return bad("Please give the agency's name (3 to 40 letters) and city.");
    }
    if !valid_upi(a.upi.trim()) {
        return bad("The UPI ID looks like name@bank. Travellers pay to it directly.");
    }
    let hash = hash(a.owner.password).await?;
    let mut tx = app.db.begin().await?;
    let agency_id = sqlx::query("INSERT INTO agencies (name, phone, email, city, upi, created_at) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(agency)
        .bind(&phone)
        .bind(&email)
        .bind(city)
        .bind(a.upi.trim())
        .bind(now())
        .execute(&mut *tx)
        .await
        .map_err(|e| if taken(&e) { clash("An agency with that name is already here.") } else { e.into() })?
        .last_insert_rowid();
    let id =
        sqlx::query("INSERT INTO users (name, email, phone, password, role, agency_id, created_at) VALUES (?, ?, ?, ?, 'owner', ?, ?)")
            .bind(name)
            .bind(email)
            .bind(phone)
            .bind(hash)
            .bind(agency_id)
            .bind(now())
            .execute(&mut *tx)
            .await
            .map_err(|e| if taken(&e) { clash("That email already has an account. Try signing in.") } else { e.into() })?
            .last_insert_rowid();
    tx.commit().await?;
    welcome(app, id).await
}

#[derive(Deserialize)]
pub struct Login {
    email: String,
    password: String,
}
pub async fn login(State(app): Here, Json(l): Json<Login>) -> Result<impl IntoResponse, Fail> {
    let email = l.email.trim().to_lowercase();
    {
        // ponytail: counted in memory, so a restart forgets; move to the database if there is ever more than one server
        let mut fails = app.fails.lock().unwrap();
        if fails.len() > 10_000 {
            fails.clear();
        }
        fails.retain(|_, (_, since)| *since > now() - 900);
        if fails.get(&email).is_some_and(|f| f.0 >= 6) {
            return Err(Fail(StatusCode::TOO_MANY_REQUESTS, "Too many wrong passwords. Please wait 15 minutes.".into()));
        }
    }
    let row: Option<(i64, String)> =
        sqlx::query_as("SELECT id, password FROM users WHERE email = ? AND active = 1").bind(&email).fetch_optional(&app.db).await?;
    // an unknown email takes as long as a wrong password, so the answer doesn't tell which it was
    let id = match row {
        Some((id, stored)) => matches(l.password, stored).await.then_some(id),
        None => hash(l.password).await.map(|_| None)?,
    };
    let Some(id) = id else {
        app.fails.lock().unwrap().entry(email).or_insert((0, now())).0 += 1;
        return Err(Fail(StatusCode::UNAUTHORIZED, "That email and password don't match.".into()));
    };
    app.fails.lock().unwrap().remove(&email);
    welcome(app, id).await
}
pub async fn logout(State(app): Here, headers: HeaderMap) -> Result<impl IntoResponse, Fail> {
    if let Some(token) = cookie(&headers) {
        sqlx::query("DELETE FROM sessions WHERE token = ?").bind(token).execute(&app.db).await?;
    }
    Ok((set_cookie("", 0, app.secure), Json(())))
}

#[derive(Deserialize)]
pub struct Change {
    old: String,
    new: String,
}
/// Changing the password signs every other device out.
pub async fn password(State(app): Here, Who(me): Who, headers: HeaderMap, Json(c): Json<Change>) -> Reply<()> {
    strong(&c.new)?;
    let stored: String = sqlx::query_scalar("SELECT password FROM users WHERE id = ?").bind(me.id).fetch_one(&app.db).await?;
    if !matches(c.old, stored).await {
        return bad("Your current password isn't right.");
    }
    sqlx::query("UPDATE users SET password = ? WHERE id = ?").bind(hash(c.new).await?).bind(me.id).execute(&app.db).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token <> ?").bind(me.id).bind(cookie(&headers)).execute(&app.db).await?;
    Ok(Json(()))
}

/// `moonberth-server add-admin <email> <name>`: the only way to become an admin.
pub async fn add_admin(db: &SqlitePool, email: &str, name: &str) -> Result<(), String> {
    if !valid_email(email) {
        return Err("that email address doesn't look right".into());
    }
    let password = secret(16);
    let hash = hash(password.clone()).await.map_err(|e| e.1)?;
    add(db, name, &email.to_lowercase(), "", hash, Role::Admin, None).await.map_err(|e| e.1)?;
    println!("Admin added. Sign in as {email} with this password, then change it: {password}");
    Ok(())
}
