//! Talking to the server. Errors come back as sentences that can be shown as they are.

use gloo_net::http::{Method, RequestBuilder};
use leptos::prelude::*;
use moonberth_shared::Me;
use serde::{Serialize, de::DeserializeOwned};
use std::time::Duration;

async fn send<T: DeserializeOwned>(method: Method, path: &str, body: Option<String>) -> Result<T, String> {
    let lost = |_| "Can't reach the server. Check your connection and try again.".to_string();
    let req = RequestBuilder::new(&format!("/api{path}")).method(method);
    let res = match body {
        Some(b) => req.header("content-type", "application/json").body(b).map_err(lost)?.send().await,
        None => req.send().await,
    }
    .map_err(lost)?;
    if res.ok() {
        return res.json().await.map_err(|_| "The server sent something unexpected.".into());
    }
    #[derive(serde::Deserialize)]
    struct Fail {
        error: String,
    }
    Err(res.json::<Fail>().await.map_or("Something went wrong. Please try again.".into(), |f| f.error))
}
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    send(Method::GET, path, None).await
}
pub async fn post<T: DeserializeOwned>(path: &str, body: &impl Serialize) -> Result<T, String> {
    send(Method::POST, path, serde_json::to_string(body).ok()).await
}
pub async fn put<T: DeserializeOwned>(path: &str, body: &impl Serialize) -> Result<T, String> {
    send(Method::PUT, path, serde_json::to_string(body).ok()).await
}
/// An empty body, for actions whose address says it all.
pub fn nothing() -> serde_json::Value {
    serde_json::json!({})
}

pub fn now() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

/// Who is signed in, and the message line. Every page has one.
#[derive(Clone, Copy)]
pub struct Ui {
    pub me: RwSignal<Option<Me>>,
    pub toast: RwSignal<Option<String>>,
}
impl Ui {
    pub fn new() -> Self {
        Ui { me: RwSignal::new(None), toast: RwSignal::new(None) }
    }
    pub fn say(&self, text: impl Into<String>) {
        let (toast, text) = (self.toast, text.into());
        let stay = 2400 + 35 * text.len() as u64;
        toast.set(Some(text.clone()));
        set_timeout(
            move || {
                if toast.with_untracked(|t| t.as_ref() == Some(&text)) {
                    toast.set(None)
                }
            },
            Duration::from_millis(stay),
        );
    }
    pub async fn look(&self) {
        if let Ok(me) = get::<Option<Me>>("/me").await {
            self.me.set(me);
        }
    }
}
/// Reload `f` now and every `secs` seconds, until the component goes away.
pub fn every(secs: u64, f: impl Fn() + Clone + 'static) {
    f();
    if let Ok(h) = set_interval_with_handle(f, Duration::from_secs(secs)) {
        on_cleanup(move || h.clear());
    }
}
