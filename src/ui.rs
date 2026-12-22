//! The page over the 3D: bar, showroom card, seat tray, boarding pass, checkout and ticket.

use crate::api::{self, Ui};
use crate::data::{self, Bill, Booking, DAY, MONTH, NewBooking, Role, Route, Seat, Trip, WEEK, rupees};
use crate::pages::Account;
use crate::{App, Sort, Stage, scene};
use leptos::{ev, html, prelude::*};
use std::collections::BTreeMap;
use std::time::Duration;
use wasm_bindgen::JsCast;

fn app() -> App {
    expect_context()
}
pub fn by_id(id: &str) -> Option<web_sys::HtmlElement> {
    document().get_element_by_id(id)?.dyn_into().ok()
}
fn calm() -> bool {
    window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches())
}

// -------------------------------------------------------------------- loader

/// Lift the white, then send the mark and the two words to their places in the bar.
pub fn lift_loader() {
    let Some(loader) = by_id("loader") else { return };
    let _ = loader.class_list().add_1("lift");
    let done = |after: u64| {
        set_timeout(
            || {
                let _ = document().body().map(|b| b.class_list().add_1("landed"));
                if let Some(l) = by_id("loader") {
                    l.remove();
                }
            },
            Duration::from_millis(after),
        )
    };
    if calm() {
        return done(350);
    }
    set_timeout(
        move || {
            for part in ["mark", "one", "two"] {
                let (Some(a), Some(b)) = (by_id(&format!("load-{part}")), by_id(&format!("nav-{part}"))) else { continue };
                let (r, t) = (a.get_bounding_client_rect(), b.get_bounding_client_rect());
                let dx = t.left() + t.width() / 2.0 - r.left() - r.width() / 2.0;
                let dy = t.top() + t.height() / 2.0 - r.top() - r.height() / 2.0;
                for (k, v) in
                    [("--dx", format!("{dx}px")), ("--dy", format!("{dy}px")), ("--s", format!("{}", t.width() / r.width().max(1.0)))]
                {
                    let _ = web_sys::HtmlElement::style(&a).set_property(k, &v);
                }
            }
            let _ = loader.class_list().add_1("fly");
            done(960);
        },
        Duration::from_millis(380),
    );
}

// -------------------------------------------------------------------- pieces

/// A number that rolls to its new value.
#[component]
pub fn Roll(#[prop(into)] value: Signal<i64>, #[prop(optional)] money: bool) -> impl IntoView {
    let shown = RwSignal::new(value.get_untracked() * 6 / 10);
    let run = StoredValue::new(0u32);
    Effect::new(move |_| {
        let (from, to) = (shown.get_untracked(), value.get());
        run.update_value(|r| *r += 1);
        let mine = run.get_value();
        if calm() || from == to {
            return shown.set(to);
        }
        fn step(from: i64, to: i64, k: u32, mine: u32, run: StoredValue<u32>, shown: RwSignal<i64>) {
            if run.try_get_value() != Some(mine) {
                return;
            }
            let t = 1.0 - (1.0 - k as f64 / 32.0).powi(3);
            shown.try_set(from + ((to - from) as f64 * t).round() as i64);
            if k < 32 {
                set_timeout(move || step(from, to, k + 1, mine, run, shown), Duration::from_millis(17));
            }
        }
        step(from, to, 1, mine, run, shown);
    });
    move || if money { rupees(shown.get()) } else { shown.get().to_string() }
}

#[component]
pub fn Icon(d: &'static str) -> impl IntoView {
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=d /></svg> }
}
pub const RIGHT: &str = "M5 12h14M13 6l6 6-6 6";
pub const LEFT: &str = "M19 12H5M11 6l-6 6 6 6";
pub const SWAP: &str = "M4 9h15M15 5l4 4M20 15H5M9 19l-4-4";
const DOWN: &str = "M6 9l6 6 6-6";
pub const USER: &str = "M12 11.5a3.8 3.8 0 1 0 0-7.6 3.8 3.8 0 0 0 0 7.6zM5 20c.6-3.6 3.400-5.500 7-5.500s6.400 1.900 7 5.500";
pub const LOCK: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
pub const PLUS: &str = "M12 5v14M5 12h14";
pub const CHECK: &str = "M5 12.500l4.500 4.500L19 7.500";
pub const SAVE: &str = "M12 4v11M7.500 11l4.500 4.500 4.500-4.500M5 20h14";
pub const PIN: &str = "M12 21s7-6.200 7-11.500a7 7 0 1 0-14 0C5 14.800 12 21 12 21zM12 12a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z";
pub const CALL: &str = "M6 3.500h3.200l1.600 4.300-2.100 1.500a12 12 0 0 0 5.900 5.900l1.500-2.100 4.300 1.600V18a2.500 2.500 0 0 1-2.700 2.500A16 16 0 0 1 3.500 6.200 2.500 2.500 0 0 1 6 3.500z";
pub const LIST: &str = "M8 6h12M8 12h12M8 18h12M4 6h.1M4 12h.1M4 18h.1";
pub const DATE: &str = "M4 6h16v14H4zM4 10.500h16M8.500 3.500v4M15.500 3.500v4";

#[component]
fn Bars(text: String, count: usize) -> impl IntoView {
    let mut x = 0;
    let bars: Vec<_> = data::bars(&text, count * 2)
        .chunks(2)
        .map(|w| {
            let r = view! { <rect x=x y="0" width=w[0] height="30" /> };
            x += w[0] + w[1];
            r
        })
        .collect();
    view! { <svg class="bars" viewBox=format!("0 0 {x} 30") preserveAspectRatio="none" aria-hidden="true">{bars}</svg> }
}

fn here(a: App) -> Option<Route> {
    a.routes.with(|r| r.get(a.route.get()).cloned())
}
/// "Tonight", "Tomorrow" or the date.
fn when(a: App) -> String {
    match a.night.get() {
        0 => "Today · ",
        1 => "Tomorrow · ",
        _ => "",
    }
    .to_string()
        + &data::nice_date(a.day())
}
pub fn colours(t: &Trip) -> String {
    let c = t.paint().css;
    format!("--c1:{};--c2:{};--soft:{};--dot:{}", c[0], c[1], c[2], c[3])
}
pub fn stars(t: &Trip) -> String {
    match t.rating {
        Some(r) => format!("★ {r:.1} ({})", t.reviews),
        None => "New".into(),
    }
}
fn plus(days: i64) -> Option<String> {
    (days > 0).then(|| format!("+{days}"))
}
fn meter(t: &Trip, left: i64) -> String {
    format!("width:{}%", left * 100 / t.total().max(1))
}

// -------------------------------------------------------------------- page

#[component]
pub fn Page() -> impl IntoView {
    let a = app();
    let canvas = NodeRef::<html::Canvas>::new();
    canvas.on_load(move |c| {
        leptos::task::spawn_local(async move {
            // the livery and the route board are drawn with the display face, so wait for it
            a.begin().await;
            let face = document().fonts().load("64px Anton");
            let _ = wasm_bindgen_futures::JsFuture::from(face).await;
            if let Err(e) = scene::Scene::start(c, a) {
                leptos::logging::error!("3D is off: {e:?}");
                a.no_3d.set(true);
                a.arrive();
            }
        });
    });

    leptos::task::spawn_local(async move { a.ui.look().await });
    let last_wheel = StoredValue::new(0.0f64);
    let wheel = move |e: ev::WheelEvent| match a.stage.get_untracked() {
        Stage::Showroom => {
            let now = js_sys::Date::now();
            if e.delta_y().abs().max(e.delta_x().abs()) > 14.0 && now - last_wheel.get_value() > 1300.0 {
                last_wheel.set_value(now);
                a.swipe(if e.delta_y() + e.delta_x() > 0.0 { 1 } else { -1 });
            }
        }
        Stage::Cabin if !a.top.get_untracked() => a.aisle.update(|x| *x = (*x - e.delta_y() * 0.0011).clamp(0.0, 1.0)),
        _ => {}
    };
    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            .is_some_and(|t| ["INPUT", "SELECT"].contains(&t.tag_name().as_str()));
        if typing {
            return;
        }
        match (a.stage.get_untracked(), e.key().as_str()) {
            (Stage::Showroom, "ArrowRight") => a.swipe(1),
            (Stage::Showroom, "ArrowLeft") => a.swipe(-1),
            (Stage::Cabin, "ArrowUp" | "w" | "W") => a.aisle.update(|x| *x = (*x - 0.09).max(0.0)),
            (Stage::Cabin, "ArrowDown" | "s" | "S") => a.aisle.update(|x| *x = (*x + 0.09).min(1.0)),
            (Stage::Seat, "Escape") => a.stand(),
            _ => {}
        }
    });
    on_cleanup(move || keys.remove());

    view! {
        <Canvas canvas on:wheel=wheel />
        <main class="ui" style=move || a.now.with(colours) data-stage=move || format!("{:?}", a.stage.get())>
            <Bar />
            <Show when=move || a.no_3d.get()>
                <p class="note">"This browser can't show the 3D view (WebGL 2 is off), but you can still book from the seat map."</p>
            </Show>
            {move || match a.stage.get() {
                Stage::Showroom => view! { <Showroom /> }.into_any(),
                Stage::Cabin => view! { <Cabin /> }.into_any(),
                Stage::Seat => view! { <Pass /> }.into_any(),
                _ => ().into_any(),
            }}
            <Buy />
            <Tip />
            <Toast />
        </main>
        <div class="dip" class:on=move || a.dip.get()></div>
    }
}

#[component]
pub fn Toast() -> impl IntoView {
    let ui = expect_context::<Ui>();
    view! { <div class="toast" class:on=move || ui.toast.get().is_some() role="status">{move || ui.toast.get()}</div> }
}

#[component]
pub fn Logo() -> impl IntoView {
    view! {
        <a class="logo pill" href="/" aria-label="Moonberth, home">
            <svg id="nav-mark" viewBox="0 0 132 64"><use href="#mark" /></svg>
            <span class="words"><b id="nav-one">"MOONBERTH"</b><b id="nav-two">"TICKETS"</b></span>
        </a>
    }
}

/// My trips or the console, and the account.
#[component]
pub fn Links() -> impl IntoView {
    let ui = expect_context::<Ui>();
    move || match ui.me.get() {
        Some(me) if me.role == Role::Customer => view! {
            <a class="pill mine" href="/trips">"My trips"</a>
            <a class="pill round" href="/login" aria-label=format!("Account: {}", me.name)><Icon d=USER /></a>
        }
        .into_any(),
        Some(me) => view! {
            <a class="pill" href="/console">{if me.role == Role::Admin { "Admin" } else { "Console" }}</a>
            <a class="pill round" href="/login" aria-label=format!("Account: {}", me.name)><Icon d=USER /></a>
        }
        .into_any(),
        None => view! { <a class="pill" href="/login"><Icon d=USER />"Sign in"</a> }.into_any(),
    }
}

#[component]
fn Bar() -> impl IntoView {
    let a = app();
    let open = RwSignal::new(false);
    let inside = move || matches!(a.stage.get(), Stage::Cabin | Stage::Seat);
    let idle = move || a.stage.get() == Stage::Showroom;
    Effect::new(move |_| {
        if !idle() {
            open.set(false)
        }
    });
    view! {
        <header id="bar" class="bar">
            <Logo />
            <Show when=inside>
                <button class="pill back" on:click=move |_| a.dip_to(Stage::Showroom, None)><Icon d=LEFT /><span>"All buses"</span></button>
                <div class="pill which"><b>{move || a.now.with(|t| t.name.clone())}</b><span>{move || a.now.with(|t| t.agency.clone())}</span></div>
            </Show>
            <Show when=idle>
                <button class="pill trip" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                    <span>{move || here(a).map(|r| r.from_name)}</span><Icon d=RIGHT /><span>{move || here(a).map(|r| r.to_name)}</span>
                    <em>{move || when(a)}<Icon d=DOWN /></em>
                </button>
                <nav class="more"><Links /></nav>
            </Show>
            <Show when=move || a.stage.get() == Stage::Cabin>
                <div class="modes">
                    <div class="pill seg">
                        <button aria-pressed=move || (!a.top.get()).to_string() on:click=move |_| a.top.set(false)>"Walk inside"</button>
                        <button aria-pressed=move || a.top.get().to_string() on:click=move |_| a.top.set(true)>"Top view"</button>
                    </div>
                    <Show when=move || a.now.with(|t| t.layout.raised())>
                        <div class="pill seg">
                            {[0, 1].map(|d| view! {
                                <button aria-pressed=move || (a.deck.get() == d).to_string() on:click=move |_| a.deck.set(d)>
                                    {move || a.now.with(|t| t.layout.deck_names()[d])}
                                </button>
                            })}
                        </div>
                    </Show>
                </div>
            </Show>
        </header>
        <Show when=move || open.get() && idle()>
            <div class="scrim" on:click=move |_| open.set(false)></div>
            <Picker open />
        </Show>
    }
}

/// From, to and when.
#[component]
fn Picker(open: RwSignal<bool>) -> impl IntoView {
    let a = app();
    let mut cities: Vec<(String, String)> = a.routes.with_untracked(|r| r.iter().map(|r| (r.from.clone(), r.from_name.clone())).collect());
    cities.sort_by(|a, b| a.1.cmp(&b.1));
    cities.dedup();
    let from = RwSignal::new(a.routes.with_untracked(|r| r.get(a.route.get_untracked()).map(|r| r.from.clone())).unwrap_or_default());
    let swap = move |_| {
        let back = a.routes.with_untracked(|v| {
            let r = v.get(a.route.get_untracked())?;
            v.iter().position(|b| b.from == r.to && b.to == r.from)
        });
        match back {
            Some(i) => {
                from.set(a.routes.with_untracked(|r| r[i].from.clone()));
                a.change_trip(i, a.night.get_untracked());
            }
            None => a.say("Nobody runs that way back yet."),
        }
    };
    let today = data::day_no(api::now());
    view! {
        <section class="picker card" aria-label="Choose a trip">
            <h2 class="tag split">"Leaving from"<button class="chip" on:click=swap><Icon d=SWAP />"Swap"</button></h2>
            <div class="who">{cities.into_iter().map(|(code, name)| {
                let mine = code.clone();
                view! { <button class="chip" aria-pressed=move || (from.get() == mine).to_string() on:click=move |_| {
                    from.set(code.clone());
                    // a new city brings its first road along, so a date on its own already searches from there
                    if let Some(i) = a.routes.with_untracked(|v| v.iter().position(|r| r.from == code)) {
                        a.change_trip(i, a.night.get_untracked())
                    }
                }>{name}</button> }
            }).collect_view()}</div>
            <h2 class="tag">"Going to"</h2>
            {move || a.routes.with(|v| v.iter().enumerate().filter(|(_, r)| r.from == from.get()).map(|(i, r)| view! {
                <button class="route" aria-pressed=move || (a.route.get() == i).to_string() on:click=move |_| a.change_trip(i, a.night.get_untracked())>
                    <b>{r.from.clone()}<i>"→"</i>{r.to.clone()}</b><span>{r.to_name.clone()}</span><small>{r.km}" km"</small>
                </button>
            }).collect_view())}
            <h2 class="tag">"When?"</h2>
            <div class="nights">
                {(0..7).map(|k| {
                    let ts = (today + k) * DAY;
                    let label = data::nice_date(ts);
                    let (week, day) = label.split_once(", ").map(|(w, d)| (w.to_string(), d.to_string())).unwrap_or_default();
                    let (day, month) = day.split_once(' ').map(|(d, m)| (d.to_string(), m.to_string())).unwrap_or_default();
                    debug_assert!(WEEK.contains(&week.as_str()) && MONTH.contains(&month.as_str()));
                    view! {
                        <button aria-pressed=move || (a.night.get() == k).to_string() on:click=move |_| { a.change_trip(a.route.get_untracked(), k); open.set(false) }>
                            <small>{week}</small><b>{day}</b><small>{month}</small>
                        </button>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

/// Every bus on this route and day, from every agency.
#[component]
fn Results(open: RwSignal<bool>) -> impl IntoView {
    let a = app();
    let chip = move |label: &'static str, on: Signal<bool>, act: Callback<()>| {
        view! { <button class="chip" aria-pressed=move || on.get().to_string() on:click=move |_| act.run(())>{label}</button> }
    };
    let sort = move |label, s| chip(label, Signal::derive(move || a.sort.get() == s), Callback::new(move |()| a.sort.set(s)));
    let beds = move |label, b| {
        chip(
            label,
            Signal::derive(move || a.beds.get() == Some(b)),
            Callback::new(move |()| a.beds.update(|v| *v = if *v == Some(b) { None } else { Some(b) })),
        )
    };
    view! {
        <div class="scrim" on:click=move |_| open.set(false)></div>
        <section class="card sheet results" aria-label="Buses">
            <header><div><p class="tag">{move || when(a)}</p><h1>{move || here(a).map(|r| format!("{} → ", r.from_name))}<i>{move || here(a).map(|r| r.to_name)}</i></h1></div>
                <button class="pill" on:click=move |_| open.set(false)>"Close"</button></header>
            <div class="scroll">
                <div class="who">{sort("Earliest", Sort::Early)}{sort("Cheapest", Sort::Cheap)}{sort("Best rated", Sort::Loved)}{beds("Sleeper", true)}{beds("Seater", false)}</div>
                <Show when=move || a.list.with(|l| l.is_empty())><p class="demo">{move || if a.found.get().is_none() { "Looking…" } else { "No buses like that on this day." }}</p></Show>
                {move || a.list.get().into_iter().map(|t| {
                    let id = t.id;
                    view! {
                        <button class="offer box" style=colours(&t) aria-pressed=move || (a.coach.get() == id).to_string()
                            on:click=move |_| { open.set(false); a.show(id) }>
                            <span class="who-runs"><b>{t.agency.clone()}</b><small>{t.name.clone()}" · "{t.body.name()}" · "{t.layout.kind()}</small></span>
                            <span class="fee"><b>{rupees(t.from_price())}</b><small class="star">{stars(&t)}</small></span>
                            <span class="hours"><b>{data::hhmm(t.depart_at)}</b><i>{data::span(t.minutes as u32)}</i><b>{data::hhmm(t.arrive_at())}<sup>{plus(t.later_days())}</sup></b></span>
                            <small class="has">{t.has().collect::<Vec<_>>().join(" · ")}</small>
                            <small class="left" class:few=t.left() < 10>{t.left()}" left"</small>
                        </button>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

/// Where the 3D is drawn, and the pointer that turns the bus or looks around.
#[component]
pub fn Canvas(canvas: NodeRef<leptos::html::Canvas>) -> impl IntoView {
    view! {
        <canvas
            id="scene" node_ref=canvas aria-hidden="true"
            on:pointerdown=move |e| {
                let _ = canvas.get_untracked().map(|c| c.set_pointer_capture(e.pointer_id()));
                scene::with(|s| s.pointer_down(e.offset_x() as f64, e.offset_y() as f64));
            }
            on:pointermove=move |e| scene::with(|s| s.pointer_move(e.offset_x() as f64, e.offset_y() as f64, e.pointer_type() == "mouse"))
            on:pointerup=move |e| scene::with(|s| s.pointer_up(e.offset_x() as f64, e.offset_y() as f64))
            on:pointercancel=move |_| scene::with(|s| s.pointer_gone())
            on:pointerleave=move |_| scene::with(|s| s.pointer_gone())
        ></canvas>
    }
}

#[component]
fn Showroom() -> impl IntoView {
    let a = app();
    let all = RwSignal::new(false);
    let t = move || a.now.get();
    let left = Signal::derive(move || a.now.with(Trip::left));
    let sale = move || a.coach.get() != 0;
    let at = move || a.list.with(|l| l.iter().position(|t| t.id == a.coach.get()).map_or(0, |i| i + 1));
    let count = move || a.list.with(|l| l.len());
    view! {
        <p class="hint">"Drag to turn it · scroll for the next"</p>
        <button class="pill round arrow prev" aria-label="Previous bus" on:click=move |_| a.swipe(-1)><Icon d="M15 5l-7 7 7 7" /></button>
        <button class="pill round arrow next" aria-label="Next bus" on:click=move |_| a.swipe(1)><Icon d="M9 5l7 7-7 7" /></button>
        <Show when=move || all.get()><Results open=all /></Show>
        <section id="panel" class="card show" aria-label="Bus">
            <Show when=sale fallback=move || view! {
                <div class="none"><h1>{move || if a.found.get().is_none() { "Looking for buses…" } else { "No buses on sale " }}<i>{move || a.found.get().is_some().then_some("that day.")}</i></h1>
                    <p class="blurb">"Pick another day or another road at the top."</p></div>
            }>
                <div class="head">
                    <div class="intro">
                        <p class="tag count"><b>{move || format!("{:02}", at())}</b>{move || format!(" / {:02}", count())}<span class="star">{move || a.now.with(stars)}</span></p>
                        <h1>{move || t().agency}</h1>
                        <p class="kind">{move || t().body.name()}" · "{move || t().layout.kind()}" · "{move || t().layout.label()}{move || t().demo.then(|| view! { <span class="sham" title="A made-up agency, for looking around">"Demo"</span> })}</p>
                        <p class="has">{move || t().has().take(4).collect::<Vec<_>>().join(" · ")}</p>
                    </div>
                    <div class="pick" role="group" aria-label="Buses">
                        {move || a.list.get().into_iter().map(|t| {
                            let id = t.id;
                            view! {
                                <button class="chip two-line" aria-pressed=move || (a.coach.get() == id).to_string()
                                    style=format!("--dot:{}", t.paint().css[3]) on:click=move |_| a.show(id)><i></i><span>{t.name.clone()}<small>{t.agency.clone()}</small></span><b>{rupees(t.from_price())}</b></button>
                            }
                        }).collect_view()}
                    </div>
                    <div class="do">
                        <button class="go" disabled=move || a.moving.get() on:click=move |_| a.enter()>"Step inside"<Icon d=RIGHT /></button>
                        <button class="pill" on:click=move |_| all.set(true)><Icon d=LIST />"Compare all "{move || a.found.with(|f| f.as_ref().map_or(0, |f| f.len()))}</button>
                    </div>
                </div>
                <dl class="facts">
                    <div class="wide"><dt>"Bus"</dt><dd>{move || t().name}</dd><small>{move || format!("{} · {}", t().body.name(), t().reg)}</small></div>
                    <div class="wide"><dt>"Layout"</dt><dd>{move || t().layout.label()}</dd><small>{move || t().layout.note()}</small></div>
                    <div><dt>"Departs → arrives"</dt><dd>{move || data::hhmm(t().depart_at)}" → "{move || data::hhmm(t().arrive_at())}<sup>{move || plus(t().later_days())}</sup></dd>
                        <small>{move || here(a).map(|r| format!("{} → {}", r.from, r.to))}</small></div>
                    <div><dt>"Duration"</dt><dd>{move || data::span(t().minutes as u32)}</dd><small>{move || here(a).map(|r| r.km)}" km"</small></div>
                    <div><dt>"Seats left"</dt><dd class="big"><Roll value=left /></dd>
                        <span class="meter"><i style=move || a.now.with(|t| meter(t, t.left()))></i></span><small>"of "{move || t().total()}</small></div>
                    <div><dt>"Fare from"</dt><dd class="big fare"><Roll value=Signal::derive(move || a.now.with(Trip::from_price)) money=true /></dd><small>"per place · + 5% GST"</small></div>
                </dl>
            </Show>
        </section>
    }
}

fn fares(a: App) -> Vec<i64> {
    a.places.with(|ps| a.picks.with(|v| v.iter().map(|&i| a.now.with(|t| t.fare(&ps[i]))).collect()))
}

/// The seat map runs from just behind the last row to the driver.
fn back_of(body: data::Body) -> f32 {
    body.tail() + 1.05
}
fn span(body: data::Body) -> f32 {
    5.8 - back_of(body)
}

#[component]
fn Cabin() -> impl IntoView {
    let a = app();
    let free = Signal::derive(move || a.booked.with(|b| b.iter().filter(|t| !**t).count() as i64));
    let all = move || a.places.with(|p| p.len());
    let none = move || a.picks.with(|p| p.is_empty());
    view! {
        <aside class="legend">
            <p><i class="free"></i>"Available"</p><p><i class="taken"></i>"Booked"</p><p><i class="mine"></i>"Your pick"</p>
            <div><span class="tag">"Seats left"</span><b><Roll value=free /></b><small>" / "{all}</small>
                <span class="meter"><i style=move || format!("width:{}%", free.get() as usize * 100 / all().max(1))></i></span></div>
        </aside>
        <p class="tell pill tag">{move || if a.top.get() { "Click a green seat to sit in it" } else { "Drag to look around · scroll to walk" }}</p>
        <section id="panel" class="card tray" aria-label="Seat map">
            <div class="map">
                <p class="tag"><span>{move || a.now.with(|t| if t.layout.raised() { t.layout.deck_names()[a.deck.get()] } else { "Seat map" })}</span><span>"Front →"</span></p>
                <div class="deck">
                    {move || {
                        let (deck, trip) = (a.deck.get(), a.now.get());
                        a.places.get().into_iter().enumerate().filter(|(_, p)| p.deck == deck).map(|(i, p)| {
                            let long = p.kind != data::Kind::Recliner;
                            let (w, h) = (if long { 1.76 } else { 0.68 } / span(trip.body) * 100.0, p.width / 2.5 * 100.0);
                            let place = format!("left:{}%;top:{}%;width:{w}%;height:{h}%", (p.x - back_of(trip.body)) / span(trip.body) * 100.0 - w / 2.0, (p.z + 1.25) / 2.5 * 100.0 - h / 2.0);
                            let price = rupees(trip.fare(&p));
                            let label = p.label.clone();
                            view! {
                                <button style=place class:mine=move || a.picks.with(|v| v.contains(&i))
                                    class:taken=move || a.booked.with(|b| b.get(i).copied().unwrap_or(false))
                                    aria-label=move || format!("{} {label}, {}, {}", p.noun(), p.describe(), if a.booked.with(|b| b.get(i).copied().unwrap_or(false)) { "booked".into() } else { price.clone() })
                                    on:click=move |_| a.sit(i)></button>
                            }
                        }).collect_view()
                    }}
                    <Show when=move || !a.top.get()>
                        <span class="me" style=move || {
                            let back = a.places.with(|p| p.last().map_or(-4.0, |p| p.x)) as f64;
                            let x = back + (4.75 - back) * a.aisle.get();
                            let body = a.now.with(|t| t.body);
                            format!("left:{}%;top:{}%", (x - back_of(body) as f64) / span(body) as f64 * 100.0, (a.now.with(|t| t.layout.aisle()) + 1.25) / 2.5 * 100.0)
                        }></span>
                    </Show>
                </div>
                <Show when=move || !a.top.get()>
                    <input type="range" min="0" max="1" step="0.005" aria-label="Walk along the aisle" prop:value=move || a.aisle.get().to_string()
                        on:input:target=move |e| a.aisle.set(e.target().value().parse().unwrap_or(1.0)) />
                </Show>
            </div>
            <div class="picked">
                <p class="tag">{move || match a.picks.with(|p| p.len()) { 0 => "No seats picked yet".to_string(), 1 => "1 seat picked".into(), n => format!("{n} seats picked") }}</p>
                {move || if none() {
                    view! { <p class="ask"><i class="free"></i>"Tap a green seat to sit in it"</p> }.into_any()
                } else {
                    view! { <div class="tags">{a.picks.get().into_iter().map(|i| {
                        let label = a.places.with(|p| p[i].label.clone());
                        view! { <button class="seat" aria-label=format!("Remove {label}") on:click=move |_| a.picks.update(|p| p.retain(|x| *x != i))>{label.clone()}<i>"×"</i></button> }
                    }).collect_view()}</div> }.into_any()
                }}
            </div>
            <div class="sum"><span class="tag">"Total"</span><b><Roll value=Signal::derive(move || fares(a).iter().sum()) money=true /></b></div>
            <button class="go" disabled=none on:click=move |_| a.dip_to(Stage::Checkout, None)>"Continue"<Icon d=RIGHT /></button>
        </section>
    }
}

#[component]
fn Tip() -> impl IntoView {
    let a = app();
    move || {
        let (i, x, y) = a.tip.get()?;
        let p = a.places.with(|v| v.get(i).cloned())?;
        let taken = a.booked.with(|b| b.get(i).copied().unwrap_or(false));
        let price = if taken { "Booked".to_string() } else { rupees(a.now.with(|t| t.fare(&p))) };
        Some(view! {
            <div class="tip" style=format!("transform:translate({x}px,{y}px)")><div><b>{p.label.clone()}</b><span>{p.describe()}</span><em class:taken=taken>{price}</em></div></div>
        })
    }
}

#[component]
fn Pass() -> impl IntoView {
    let a = app();
    let tilt = RwSignal::new((0.0, 0.0));
    let card = NodeRef::<html::Div>::new();
    let place = a.seat.get_untracked().and_then(|i| a.places.with_untracked(|v| v.get(i).cloned()));
    place.map(|p| {
        let t = a.now.get_untracked();
        let r = untrack(|| here(a)).unwrap_or_else(blank);
        let price = rupees(t.fare(&p));
        let next = a.list.with_untracked(|l| {
            let at = l.iter().position(|x| x.id == t.id)?;
            l.get(at + 1).map(|n| (n.id, n.name.clone()))
        });
        view! {
            <p class="tell pill tag">"Drag to look around · this is your view"</p>
            <section class="seatside" aria-label="Boarding pass">
                <div class="paper pass" node_ref=card
                    style=move || format!("--rx:{}deg;--ry:{}deg", tilt.get().1, tilt.get().0)
                    on:pointermove=move |e| if e.pointer_type() == "mouse" && !calm() && let Some(el) = card.get_untracked() {
                        let b = el.get_bounding_client_rect();
                        tilt.set((((e.client_x() as f64 - b.left()) / b.width() - 0.5) * 12.0, (0.5 - (e.client_y() as f64 - b.top()) / b.height()) * 12.0));
                    }
                    on:pointerleave=move |_| tilt.set((0.0, 0.0))>
                    <div class="body">
                        <p class="strip tag">"Boarding pass · "<b>{t.name.clone()}</b><span>{p.describe()}</span></p>
                        <div class="cities">
                            <div><b>{r.from}</b><small>{r.from_name}" · "{data::hhmm(t.depart_at)}</small></div>
                            <div class="way tag"><span>{data::span(t.minutes as u32)}</span><i></i></div>
                            <div><b>{r.to}</b><small>{r.to_name}" · "{data::hhmm(t.arrive_at())}" "{plus(t.later_days())}</small></div>
                        </div>
                        <dl><div><dt>"Date"</dt><dd>{data::nice_date(t.depart_at)}</dd></div><div><dt>"Run by"</dt><dd>{t.agency.clone()}</dd></div>
                            <div><dt>"Fare"</dt><dd class="big">{price.clone()}</dd></div></dl>
                    </div>
                    <div class="stub">
                        <p class="strip tag">{if p.deck == 1 { "Upper deck" } else { "Lower deck" }}</p>
                        <span class="tag">{p.noun()}</span><b>{p.label.clone()}</b><Bars text=format!("{}{}", t.name, p.label) count=26 />
                    </div>
                </div>
                <div class="acts">
                    <button class="go" on:click=move |_| if a.pick() { a.dip_to(Stage::Checkout, None) }>"Book "{p.label.clone()}" · "{price}<Icon d=RIGHT /></button>
                    <button class="pill" on:click=move |_| if a.pick() { a.stand() }><Icon d=PLUS />"Add & pick more"</button>
                    <button class="pill" on:click=move |_| a.stand()><Icon d=LEFT />"Back to aisle"</button>
                    {next.map(|(id, name)| view! {
                        <button class="pill" on:click=move |_| a.dip_to(Stage::Cabin, Some(id))><span class="ask">"Not "<i>"satisfied?"</i></span>"See "{name}<Icon d=RIGHT /></button>
                    })}
                </div>
            </section>
        }
    })
}

fn blank() -> Route {
    Route {
        id: 0,
        from: String::new(),
        from_name: String::new(),
        to: String::new(),
        to_name: String::new(),
        km: 0,
        minutes: 0,
        board: vec![],
        drop: vec![],
        line: vec![],
    }
}

// -------------------------------------------------------------------- checkout

#[derive(Clone, Default, PartialEq)]
struct Person {
    name: String,
    age: String,
    who: &'static str,
}

/// Everything typed at checkout. Lives above the stages, so going back to the seats keeps it.
#[derive(Clone, Copy)]
struct Form {
    board: RwSignal<usize>,
    drop: RwSignal<usize>,
    people: RwSignal<BTreeMap<String, Person>>,
    mobile: RwSignal<String>,
    email: RwSignal<String>,
    flexi: RwSignal<bool>,
    dinner: RwSignal<bool>,
    /// Pay was pressed, so show what is missing.
    tried: RwSignal<bool>,
    busy: RwSignal<bool>,
}

pub fn good_age(s: &str) -> bool {
    s.parse::<u32>().is_ok_and(|n| (1..=120).contains(&n))
}

#[component]
fn Buy() -> impl IntoView {
    let a = app();
    let f = Form {
        board: RwSignal::new(0),
        drop: RwSignal::new(1),
        people: RwSignal::new(BTreeMap::new()),
        mobile: RwSignal::new(String::new()),
        email: RwSignal::new(String::new()),
        flexi: RwSignal::new(false),
        dinner: RwSignal::new(false),
        tried: RwSignal::new(false),
        busy: RwSignal::new(false),
    };
    let order = RwSignal::new(None::<Booking>);
    // other points on another route; other people on another bus
    Effect::new(move |_| {
        a.route.track();
        f.board.set(0);
        f.drop.set(1);
    });
    Effect::new(move |_| {
        a.coach.track();
        f.people.set(BTreeMap::new());
        f.tried.set(false);
    });
    Effect::new(move |_| {
        if let Some(me) = a.ui.me.get() {
            f.mobile.update(|m| {
                if m.is_empty() && data::valid_mobile(&me.phone) {
                    *m = me.phone.clone()
                }
            });
            f.email.update(|m| {
                if m.is_empty() {
                    *m = me.email.clone()
                }
            });
        }
    });
    let over = move || {
        a.picks.set(vec![]);
        a.look();
    };
    view! {
        {move || match a.stage.get() {
            Stage::Checkout => Some(view! { <Checkout f order /> }.into_any()),
            Stage::Paying => order.get_untracked().map(|b| view! {
                <section class="card paying" aria-label="Pay">
                    <Pay b done=Callback::new(move |b: Booking| {
                        let sold = b.status == "confirmed";
                        order.set(Some(b));
                        over();
                        if sold { a.stage.set(Stage::Ticket) } else { a.dip_to(Stage::Cabin, None) }
                    }) />
                </section>
            }.into_any()),
            Stage::Ticket => order.get_untracked().map(|b| view! {
                <section class="done late" aria-label="Your e-ticket">
                    <Ticket b />
                    <div class="acts"><button class="pill" on:click=move |_| { a.seat.set(None); a.stage.set(Stage::Showroom); order.set(None) }>"Book another trip"</button></div>
                </section>
            }.into_any()),
            _ => None,
        }}
    }
}

#[component]
pub fn Field(
    #[prop(into)] label: String,
    value: RwSignal<String>,
    #[prop(default = |_| true)] ok: fn(&str) -> bool,
    #[prop(default = "Please check this")] wrong: &'static str,
    #[prop(default = "text")] kind: &'static str,
    #[prop(default = "text")] mode: &'static str,
    #[prop(default = "off")] fill: &'static str,
    /// Complain about an empty field too.
    #[prop(optional, into)]
    strict: Signal<bool>,
) -> impl IntoView {
    let bad = move || value.with(|v| (strict.get() || !v.is_empty()) && !ok(v));
    view! {
        <label class="field" class:bad=bad><span>{label}</span>
            <input type=kind inputmode=mode autocomplete=fill aria-invalid=move || bad().to_string() prop:value=move || value.get()
                on:input:target=move |e| value.set(e.target().value()) />
            <Show when=bad><small>{wrong}</small></Show>
        </label>
    }
}

#[component]
fn Checkout(f: Form, order: RwSignal<Option<Booking>>) -> impl IntoView {
    let a = app();
    let bill = Memo::new(move |_| Bill::new(&fares(a), f.flexi.get(), f.dinner.get()));
    let line = move |get: fn(&Bill) -> i64| Signal::derive(move || get(&bill.get()));
    let t = a.now.get_untracked();
    let r = untrack(|| here(a)).unwrap_or_else(blank);
    let (trip, demo) = (t.id, t.demo);
    let labels: Vec<String> = a.places.with_untracked(|p| a.picks.with_untracked(|v| v.iter().map(|&i| p[i].label.clone()).collect()));
    let points = |name: &'static str, list: &[data::Stop], base: i64, chosen: RwSignal<usize>| {
        list.iter().enumerate().map(|(i, s)| view! {
            <label class="point"><input type="radio" name=name prop:checked=move || chosen.get() == i on:change=move |_| chosen.set(i) /><span>{s.name.clone()}</span><small>{data::hhmm(base + s.off * 60)}</small></label>
        }).collect_view()
    };
    let addon = |on: RwSignal<bool>, title: &'static str, text: String| {
        view! {
            <label class="point"><input type="checkbox" prop:checked=move || on.get() on:change:target=move |e| on.set(e.target().checked()) /><span>{title}<em>{text}</em></span></label>
        }
    };
    let traveller = Signal::derive(move || a.ui.me.with(|m| m.as_ref().is_some_and(|m| m.role == Role::Customer)));
    let sold_to = labels.clone();
    let pay = move |_| {
        f.tried.set(true);
        let whole = f.people.with_untracked(|m| {
            sold_to.iter().all(|l| m.get(l).is_some_and(|p| !p.name.trim().is_empty() && good_age(&p.age) && !p.who.is_empty()))
        });
        if !(whole && f.mobile.with_untracked(|v| data::valid_mobile(v)) && f.email.with_untracked(|v| data::valid_email(v))) {
            // once the page has marked them; focusing also scrolls it into view
            request_animation_frame(|| {
                if let Some(el) = document().query_selector(".sheet .bad :is(input, button)").ok().flatten() {
                    let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
                }
            });
            return a.say("A few details are still missing.");
        }
        let new = NewBooking {
            trip,
            seats: f.people.with_untracked(|m| {
                sold_to
                    .iter()
                    .filter_map(|l| {
                        m.get(l).map(|p| Seat {
                            id: 0,
                            label: l.clone(),
                            name: p.name.trim().into(),
                            age: p.age.parse().unwrap_or(0),
                            gender: p.who.into(),
                            fare: 0,
                            boarded: false,
                        })
                    })
                    .collect()
            }),
            board: f.board.get_untracked(),
            drop: f.drop.get_untracked(),
            phone: f.mobile.get_untracked(),
            email: f.email.get_untracked(),
            flexi: f.flexi.get_untracked(),
            dinner: f.dinner.get_untracked(),
        };
        f.busy.set(true);
        leptos::task::spawn_local(async move {
            match api::post::<Booking>("/bookings", &new).await {
                Ok(b) => {
                    order.set(Some(b));
                    a.stage.set(Stage::Paying);
                }
                Err(e) => {
                    a.say(e);
                    a.look();
                }
            }
            f.busy.set(false);
        });
    };

    view! {
        <section id="panel" class="card sheet" aria-label="Review and book">
            <header><div><p class="tag">"Step 2 of 3"</p><h1>"Review "<i>"& book"</i></h1></div>
                <button class="pill" on:click=move |_| a.dip_to(Stage::Cabin, None)><Icon d=LEFT />"Seats"</button></header>
            <div class="scroll">
                <div class="trip box">
                    <p class="tag"><span>{t.agency.clone()}" · "{t.name.clone()}</span><span>{data::nice_date(t.depart_at)}</span></p>
                    <div class="cities"><div><b>{data::hhmm(t.depart_at)}</b><small>{r.from_name.clone()}</small></div><div class="way tag"><i></i><span>{data::span(t.minutes as u32)}</span></div>
                        <div><b>{data::hhmm(t.arrive_at())}<sup>{plus(t.later_days())}</sup></b><small>{r.to_name.clone()}</small></div></div>
                    <div class="tags">{labels.iter().map(|l| view! { <span class="seat">{l.clone()}</span> }).collect_view()}</div>
                </div>
                <Show when=move || !traveller.get()>
                    <fieldset><legend>"Your account"</legend>
                        <p class="demo">"The ticket, live tracking and any refund are tied to your account."</p>
                        <Show when=move || a.ui.me.with(|m| m.is_none()) fallback=|| view! { <p class="demo">"You are signed in as staff. Sign out and use a traveller account to book."</p> }><Account done=Callback::new(|()| ()) /></Show>
                    </fieldset>
                </Show>
                <fieldset><legend>"Boarding point"</legend>{points("board", &r.board, t.depart_at, f.board)}</fieldset>
                <fieldset><legend>"Dropping point"</legend>{points("drop", &r.drop, t.arrive_at(), f.drop)}</fieldset>
                <fieldset><legend>"Passengers"</legend>
                    {labels.iter().map(|label| {
                        let key = StoredValue::new(label.clone());
                        let get = move |g: fn(&Person) -> String| f.people.with(|m| m.get(&key.get_value()).map(g).unwrap_or_default());
                        let set = move |g: &dyn Fn(&mut Person)| f.people.update(|m| g(m.entry(key.get_value()).or_default()));
                        let unnamed = move || f.tried.get() && get(|p| p.name.trim().into()).is_empty();
                        let ageless = move || { let v = get(|p| p.age.clone()); (f.tried.get() || !v.is_empty()) && !good_age(&v) };
                        let unsaid = move || f.tried.get() && get(|p| p.who.into()).is_empty();
                        view! {
                            <div class="person box"><b class="seat">{label.clone()}</b>
                                <label class="field" class:bad=unnamed><span>"Full name"</span><input type="text" autocomplete="off" maxlength="60" prop:value=move || get(|p| p.name.clone())
                                    on:input:target=move |e| { let v = e.target().value(); set(&move |p| p.name = v.clone()) } /></label>
                                <label class="field age" class:bad=ageless><span>"Age"</span><input type="text" inputmode="numeric" maxlength="3" autocomplete="off" aria-invalid=move || ageless().to_string() prop:value=move || get(|p| p.age.clone())
                                    on:input:target=move |e| { let v = e.target().value(); set(&move |p| p.age = v.clone()) } /></label>
                                <div class="who" class:bad=unsaid role="group" aria-label="Gender">{["Male", "Female", "Other"].map(|w| view! {
                                    <button type="button" class="chip" aria-pressed=move || (get(|p| p.who.into()) == w).to_string()
                                        on:click=move |_| set(&|p| p.who = w)>{w}</button>
                                })}</div>
                            </div>
                        }
                    }).collect_view()}
                </fieldset>
                <fieldset><legend>"Contact"</legend><div class="two">
                    <Field label="Mobile, for the driver" value=f.mobile ok=data::valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" fill="tel" strict=f.tried />
                    <Field label="Email" value=f.email ok=data::valid_email wrong="Like name@example.com" mode="email" fill="email" strict=f.tried />
                </div></fieldset>
                <fieldset><legend>"Extras"</legend>
                    {addon(f.flexi, "Free cancellation", format!("{}, until {} hours before. Without it, cancelling isn't refunded.", rupees(data::CANCELLATION), data::FLEXI_HOURS))}
                    {addon(f.dinner, "Dinner box", format!("{} per passenger", rupees(data::DINNER)))}
                </fieldset>
                <dl class="bill box">
                    <div><dt>"Fare"</dt><dd><Roll value=line(|b| b.base) money=true /></dd></div>
                    <div><dt>"Extras"</dt><dd><Roll value=line(|b| b.addons) money=true /></dd></div>
                    <div><dt>"GST (5%)"</dt><dd><Roll value=line(|b| b.gst) money=true /></dd></div>
                </dl>
                <p class="demo">{if demo { "This is a made-up demo agency, so no money changes hands." } else { "Next, you pay the agency directly from any UPI app. Moonberth adds no fee." }}</p>
            </div>
            <footer><div class="sum"><span class="tag">"To pay"</span><b><Roll value=line(Bill::total) money=true /></b></div>
                <button class="go" disabled=move || !traveller.get() || f.busy.get() on:click=pay><Icon d=LOCK />{move || if traveller.get() { "Hold seats & pay" } else { "Sign in to book" }}</button></footer>
        </section>
    }
}

// -------------------------------------------------------------------- payment

/// Any text as a QR code, drawn as one path of unit squares.
#[component]
pub fn Qr(text: String, label: &'static str) -> impl IntoView {
    let (side, path) = qrcode::QrCode::new(text)
        .map(|q| {
            let w = q.width();
            let d: String = q
                .to_colors()
                .iter()
                .enumerate()
                .filter(|(_, c)| **c == qrcode::Color::Dark)
                .map(|(k, _)| format!("M{} {}h1v1h-1z", k % w, k / w))
                .collect();
            (w, d)
        })
        .unwrap_or_default();
    view! { <svg class="qr" viewBox=format!("-2 -2 {0} {0}", side + 4) role="img" aria-label=label><path d=path /></svg> }
}

/// Pay the agency by UPI, say so, and wait for them to see it. `done` gets the booking once it is settled either way.
#[component]
pub fn Pay(b: Booking, done: Callback<Booking>) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let b = StoredValue::new(b);
    let status = RwSignal::new(b.with_value(|b| b.status.clone()));
    let utr = RwSignal::new(String::new());
    let left = RwSignal::new(0i64);
    let busy = RwSignal::new(false);
    let pnr = b.with_value(|b| b.pnr.clone());
    let path = StoredValue::new(format!("/bookings/{pnr}"));
    api::every(1, move || left.set(b.with_value(|b| b.hold_until) - api::now()));
    api::every(4, move || {
        if status.get_untracked() != "checking" {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(now) = api::get::<Booking>(&path.get_value()).await
                && now.status != "checking"
                && status.try_get_untracked().is_some()
            {
                if now.status != "confirmed" {
                    ui.say(if now.note.is_empty() { "This booking was closed.".into() } else { now.note.clone() });
                }
                done.run(now);
            }
        });
    });
    let act = move |what: &'static str, body: serde_json::Value| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match api::post::<Booking>(&format!("{}/{what}", path.get_value()), &body).await {
                Ok(now) if now.status == "checking" => status.set("checking".into()),
                Ok(now) => {
                    ui.say(if now.note.is_empty() { "Done.".into() } else { now.note.clone() });
                    done.run(now)
                }
                Err(e) => ui.say(e),
            }
            busy.set(false);
        });
    };
    let sent = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let v = utr.get_untracked().trim().to_string();
        if !data::valid_utr(&v) {
            return ui.say("The UPI reference is the 12-digit number your payment app shows.");
        }
        act("paid", serde_json::json!({ "utr": v }));
    };
    let v = b.get_value();
    let (link, demo) = (v.upi_link(), v.trip.demo);
    view! {
        <Show when=move || status.get() == "held" fallback=move || view! {
            <div class="wait" role="status"><span class="spin"></span><h1>"Waiting for "<i>{b.with_value(|b| b.trip.agency.clone())}</i></h1>
                <p>"They are checking that your payment arrived. Your seats are kept meanwhile, and the ticket opens here by itself."</p>
                <p class="demo">{if demo { "Demo agencies say yes after about 15 seconds." } else { "You can close this page: the booking is in My trips." }}</p>
                <a class="pill" href="/trips">"My trips"</a></div>
        }>
            <p class="tag split"><span>"Booking "{v.pnr.clone()}</span>
                <span class="clock" class:few=move || left.get() < 120>{move || if left.get() > 0 { format!("Seats held {}:{:02}", left.get() / 60, left.get() % 60) } else { "The hold ran out".into() }}</span></p>
            <h1>"Pay "<i>{rupees(v.total)}</i></h1>
            <p>"to "<b>{v.trip.agency.clone()}</b>", from any UPI app"</p>
            {demo.then(|| view! { <p class="sham big-note">"Demo agency: please don't pay. Type any 12 digits below."</p> })}
            <Qr text=link.clone() label="UPI payment code" />
            <p class="upi"><code>{v.upi.clone()}</code>{(!demo).then(|| view! { <a class="chip" href=link.clone()>"Open my UPI app"</a> })}</p>
            <form on:submit=sent>
                <Field label="Then type the 12-digit UPI reference (UTR)" value=utr ok=|s| data::valid_utr(s.trim()) wrong="12 digits, from the payment's details" mode="numeric" />
                <button class="go" disabled=move || busy.get()>"I have paid"<Icon d=RIGHT /></button>
            </form>
            <button class="plain" disabled=move || busy.get() on:click=move |_| act("cancel", api::nothing())>"Cancel and give the seats back"</button>
        </Show>
    }
}

// -------------------------------------------------------------------- ticket

#[component]
pub fn Ticket(b: Booking) -> impl IntoView {
    let (t, r) = (b.trip.clone(), b.route.clone());
    let ((from, at), (to, _)) = (b.boarding(), b.dropping());
    let (from, to, seats) = (from.to_string(), to.to_string(), b.labels());
    let stamp = |ts: i64| String::from(js_sys::Date::new(&((ts * 1000) as f64).into()).to_iso_string())[..19].replace(['-', ':'], "") + "Z";
    let plain = |s: &str| s.replace(['\\', ',', ';', '\n', '\r'], " ");
    let ics = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Moonberth//EN\r\nBEGIN:VEVENT\r\nUID:{0}@moonberth\r\nDTSTAMP:{1}\r\nDTSTART:{2}\r\nDTEND:{3}\r\nSUMMARY:{4} to {5} with {6}\r\nLOCATION:{7}\r\nDESCRIPTION:PNR {0}\\, seats {seats}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        b.pnr,
        stamp(api::now()),
        stamp(at),
        stamp(t.arrive_at()),
        plain(&r.from_name),
        plain(&r.to_name),
        plain(&t.agency),
        plain(&from),
    );
    let calendar = format!("data:text/calendar;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&ics)));
    let open = ["scheduled", "running"].contains(&t.status.as_str());
    view! {
        <div class="paper ticket" style=colours(&t)>
            <div class="body">
                <div class="strip"><div><p class="tag">{t.name.clone()}" · "{t.body.name()}" · "{t.layout.kind()}</p><b>{t.agency.clone()}</b></div><span class="ok"><i><Icon d=CHECK /></i>"Booking confirmed"</span></div>
                <div class="cities">
                    <div><b>{r.from}</b><small>{r.from_name}" · "{data::hhmm(t.depart_at)}</small></div>
                    <div class="way tag"><i></i><span>{data::span(t.minutes as u32)}<br />{r.km}" km"</span></div>
                    <div><b>{r.to}</b><small>{r.to_name}" · "{data::hhmm(t.arrive_at())}" "{plus(t.later_days())}</small></div>
                </div>
                <dl>
                    <div><dt>"Date"</dt><dd>{data::nice_date(t.depart_at)}</dd></div><div><dt>"Boarding at"</dt><dd>{from}" · "{data::hhmm(at)}</dd></div><div><dt>"Dropping at"</dt><dd>{to}</dd></div>
                    <div><dt>"Bus"</dt><dd>{t.reg.clone()}</dd></div><div><dt>"Amount paid"</dt><dd>{rupees(b.total)}</dd></div><div><dt>"Agency"</dt><dd class="cut">{b.agency_phone.clone()}</dd></div>
                </dl>
                <ul>{b.seats.iter().map(|s| view! { <li><b>{s.label.clone()}</b><span>{s.name.clone()}</span><small>{s.age}" · "{s.gender.clone()}</small></li> }).collect_view()}</ul>
            </div>
            <div class="stub">
                <div class="strip"><p class="tag">"PNR"</p><code>{b.pnr.clone()}</code></div>
                <Qr text=format!("{}|{}|{}|{seats}", b.pnr, t.reg, data::date_key(t.depart_at)) label="QR code with your booking" />
                <small>"Show this at the door. Boarding closes 10 min before departure."</small>
                <Bars text=b.pnr.clone() count=34 />
            </div>
        </div>
        <div class="acts">
            {open.then(|| view! { <a class="go" href=format!("/track/{}", b.pnr)><Icon d=PIN />"Track the bus"</a> })}
            <button class="pill" on:click=move |_| { let _ = window().print(); }><Icon d=SAVE />"Download / print"</button>
            <a class="pill" href=calendar download="bus-trip.ics"><Icon d=DATE />"Add to calendar"</a>
        </div>
    }
}
