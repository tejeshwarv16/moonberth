//! The live map's Rust side; `assets/map.js` does the drawing.

use crate::api;
use crate::data::Track;
use leptos::{html, prelude::*};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/assets/map.js")]
extern "C" {
    #[wasm_bindgen(js_name = open, catch)]
    async fn js_open(el: &web_sys::HtmlElement, pick: &JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = close)]
    fn js_close(map: &JsValue);
    #[wasm_bindgen(js_name = buses)]
    fn js_buses(map: &JsValue, json: &str);
    #[wasm_bindgen(js_name = road)]
    fn js_road(map: &JsValue, json: &str, colour: &str);
    #[wasm_bindgen(js_name = fit)]
    fn js_fit(map: &JsValue, json: &str);
    #[wasm_bindgen(js_name = watch)]
    fn js_watch(got: &JsValue, failed: &JsValue) -> js_sys::Function;
}

/// No news for this long means the driver's phone has lost its signal.
const QUIET: i64 = 120;
pub fn quiet(at: i64) -> bool {
    api::now() - at > QUIET
}
pub fn ago(at: i64) -> String {
    match api::now() - at {
        s if s < 10 => "just now".into(),
        s if s < 90 => format!("{s} s ago"),
        s if s < 5400 => format!("{} min ago", (s + 30) / 60),
        s => format!("{} h ago", (s + 1800) / 3600),
    }
}

/// Buses on a map. With `chosen`, that one's road is drawn; `mine` marks the traveller's own two stops.
#[component]
pub fn BusMap(
    #[prop(into)] buses: Signal<Vec<Track>>,
    #[prop(into)] road: Signal<Option<Track>>,
    #[prop(optional)] mine: Vec<String>,
    pick: Callback<i64>,
) -> impl IntoView {
    let el = NodeRef::<html::Div>::new();
    let map = RwSignal::new_local(None::<JsValue>);
    let failed = RwSignal::new(false);
    let mine = StoredValue::new(mine);
    el.on_load(move |el| {
        let tap = Closure::<dyn Fn(f64)>::new(move |id: f64| pick.run(id as i64)).into_js_value();
        leptos::task::spawn_local(async move {
            match js_open(&el, &tap).await {
                Ok(m) if !m.is_null() => {
                    // the page may have moved on while the map was loading
                    if map.try_set(Some(m.clone())).is_some() {
                        js_close(&m)
                    }
                }
                Ok(_) => {}
                Err(_) => drop(failed.try_set(true)),
            }
        });
    });
    let framed = StoredValue::new(false);
    Effect::new(move |_| {
        let Some(m) = map.get() else { return };
        let list: Vec<_> = buses.with(|v| {
            v.iter()
                .filter_map(|t| t.position.as_ref().map(|p| (t, p)))
                .map(|(t, p)| json!({"id": t.trip.id, "name": t.trip.name, "lat": p.lat, "lng": p.lng, "colour": t.trip.paint().css[1], "old": quiet(p.at)}))
                .collect()
        });
        js_buses(&m, &json!(list).to_string());
        if road.with_untracked(|r| r.is_none()) && !framed.get_value() && !list.is_empty() {
            framed.set_value(true);
            js_fit(&m, &json!(list.iter().map(|b| [b["lng"].clone(), b["lat"].clone()]).collect::<Vec<_>>()).to_string());
        }
    });
    // redraw the road only when it is another bus's
    let id = Memo::new(move |_| road.with(|r| r.as_ref().map(|r| r.trip.id)));
    Effect::new(move |_| {
        let Some(m) = map.get() else { return };
        id.get();
        let Some(t) = road.get_untracked() else { return js_road(&m, r#"{"line":[],"stops":[]}"#, "#000") };
        let r = &t.route;
        let stops: Vec<_> = r
            .board
            .iter()
            .chain(&r.drop)
            .map(|s| json!({"name": s.name, "lat": s.lat, "lng": s.lng, "mine": mine.with_value(|m| m.contains(&s.name))}))
            .collect();
        js_road(&m, &json!({"line": r.line, "stops": stops}).to_string(), t.trip.paint().css[1]);
        js_fit(&m, &json!(r.line).to_string());
    });
    on_cleanup(move || {
        if let Some(m) = map.get_untracked() {
            js_close(&m)
        }
    });
    view! {
        <div class="map-box" node_ref=el></div>
        <Show when=move || failed.get()><p class="demo">"The map couldn't load. The details still update."</p></Show>
    }
}

/// Watch this phone's position until the returned function is called.
pub fn watch(got: impl Fn(f64, f64, Option<f64>) + 'static, failed: impl Fn(String) + 'static) -> js_sys::Function {
    let got = Closure::<dyn Fn(f64, f64, f64)>::new(move |lat, lng, speed: f64| got(lat, lng, (speed >= 0.0).then_some(speed)));
    let failed = Closure::<dyn Fn(String)>::new(failed);
    js_watch(&got.into_js_value(), &failed.into_js_value())
}
