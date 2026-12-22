//! Moonberth's server: the API under `/api`, the built website, and the map file.

mod accounts;
mod console;
mod demo;
mod travel;

use axum::{
    Json, Router,
    extract::{FromRequestParts, State},
    http::{HeaderName, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use moonberth_shared::Me;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use std::{collections::HashMap, path::PathBuf, sync::Mutex, time::Duration};
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

pub struct Ctx {
    pub db: SqlitePool,
    pub demo: bool,
    /// Send the session cookie over HTTPS only.
    pub secure: bool,
    /// Wrong passwords per email, and when the count started.
    pub fails: Mutex<HashMap<String, (u32, i64)>>,
}
pub type App = &'static Ctx;
pub type Reply<T> = Result<Json<T>, Fail>;

/// What went wrong, in words the person can act on.
#[derive(Debug)]
pub struct Fail(pub StatusCode, pub String);
impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}
impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        if matches!(e, sqlx::Error::RowNotFound) {
            return Fail(StatusCode::NOT_FOUND, "That isn't here any more.".into());
        }
        eprintln!("database: {e}");
        Fail(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on our side. Please try again.".into())
    }
}
pub fn bad<T>(why: impl Into<String>) -> Result<T, Fail> {
    Err(Fail(StatusCode::BAD_REQUEST, why.into()))
}
pub fn clash(why: impl Into<String>) -> Fail {
    Fail(StatusCode::CONFLICT, why.into())
}
pub fn denied<T>() -> Result<T, Fail> {
    Err(Fail(StatusCode::FORBIDDEN, "Your account can't do that.".into()))
}
/// Did a unique index refuse this write?
pub fn taken(e: &sqlx::Error) -> bool {
    e.as_database_error().is_some_and(|d| d.is_unique_violation())
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Whoever is signed in. A handler that takes this can't be reached without a session.
pub struct Who(pub Me);
impl FromRequestParts<App> for Who {
    type Rejection = Fail;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Fail> {
        accounts::session(app, &parts.headers).await?.map(Who).ok_or(Fail(StatusCode::UNAUTHORIZED, "Please sign in first.".into()))
    }
}

pub async fn note(db: &SqlitePool, me: &Me, agency: Option<i64>, what: impl Into<String>) -> Result<(), Fail> {
    sqlx::query("INSERT INTO events (at, agency_id, who, what) VALUES (?, ?, ?, ?)")
        .bind(now())
        .bind(agency.or(me.agency_id))
        .bind(format!("{} ({})", me.name, me.role.name()))
        .bind(what.into())
        .execute(db)
        .await?;
    Ok(())
}

pub async fn open(file: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(file)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    // every connection to ":memory:" would be its own empty database
    let size = if file == ":memory:" { 1 } else { 8 };
    let db = SqlitePoolOptions::new().max_connections(size).idle_timeout(None).max_lifetime(None).connect_with(options).await?;
    sqlx::migrate!().run(&db).await?;
    travel::seed_routes(&db).await?;
    Ok(db)
}

pub fn router(app: App) -> Router {
    let api = Router::new()
        .route("/me", get(accounts::me))
        .route("/signup", post(accounts::signup))
        .route("/agency-signup", post(accounts::agency_signup))
        .route("/login", post(accounts::login))
        .route("/logout", post(accounts::logout))
        .route("/password", post(accounts::password))
        .route("/routes", get(travel::routes))
        .route("/search", get(travel::search))
        .route("/trips/{id}", get(travel::trip))
        .route("/bookings", get(travel::mine).post(travel::book))
        .route("/bookings/{pnr}", get(travel::one))
        .route("/bookings/{pnr}/paid", post(travel::paid))
        .route("/bookings/{pnr}/cancel", post(travel::cancel))
        .route("/bookings/{pnr}/review", post(travel::review))
        .route("/track/{pnr}", get(travel::track))
        .nest("/console", console::router())
        .fallback(async || Fail(StatusCode::NOT_FOUND, "No such address.".into()));
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let dist = PathBuf::from(env("MOONBERTH_DIST", "dist"));
    let header =
        |k: &'static str, v: &'static str| SetResponseHeaderLayer::overriding(HeaderName::from_static(k), HeaderValue::from_static(v));
    Router::new()
        .nest("/api", api)
        .route_service("/maps/india-details.pmtiles", ServeFile::new(env("MOONBERTH_MAP", "maps/india-details.pmtiles")))
        .fallback_service(ServeDir::new(&dist).fallback(ServeFile::new(dist.join("index.html"))))
        .with_state(app)
        .layer(CompressionLayer::new())
        .layer(header("x-content-type-options", "nosniff"))
        .layer(header("referrer-policy", "same-origin"))
        .layer(header("permissions-policy", "geolocation=(self), camera=(), microphone=()"))
        .layer(header(
            "content-security-policy",
            "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; \
             img-src 'self' data: blob: https://tiles.openfreemap.org; connect-src 'self' https://tiles.openfreemap.org; \
             worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        ))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let file = env("MOONBERTH_DB", "data/moonberth.db");
    if let Some(dir) = PathBuf::from(&file).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let db = open(&file).await?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["add-admin", email, name] => return Ok(accounts::add_admin(&db, email, name).await?),
        [] | ["--demo"] => {}
        _ => return Err("usage: moonberth-server [--demo] | add-admin <email> <name>".into()),
    }

    let demo = !args.is_empty();
    if demo {
        demo::seed(&db, &file).await?;
    }
    let app: App = Box::leak(Box::new(Ctx { db, demo, secure: env("MOONBERTH_HTTPS", "0") == "1", fails: Mutex::default() }));
    tokio::spawn(async move {
        let mut beat = 0u64;
        loop {
            if let Err(e) = travel::expire(&app.db).await {
                eprintln!("holds: {e:?}");
            }
            if app.demo
                && let Err(e) = demo::beat(&app.db, beat).await
            {
                eprintln!("demo: {e}");
            }
            beat += 1;
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
    let at = env("MOONBERTH_ADDR", "127.0.0.1:8090");
    let listener = tokio::net::TcpListener::bind(&at).await?;
    println!(
        "Moonberth is at http://{at}{}",
        if demo { "  (demo data; sign-ins are in demo-logins.txt next to the database)" } else { "" }
    );
    axum::serve(listener, router(app)).with_graceful_shutdown(async { drop(tokio::signal::ctrl_c().await) }).await?;
    Ok(())
}

pub fn set_cookie(value: &str, age: i64, secure: bool) -> [(HeaderName, String); 1] {
    [(header::SET_COOKIE, format!("mb={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={age}{}", if secure { "; Secure" } else { "" }))]
}

/// Put `State` in scope for the modules without each importing axum's.
pub type Here = State<App>;

#[cfg(test)]
mod tests;
