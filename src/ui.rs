//! The page over the 3D: bar, showroom card, seat tray, boarding pass, checkout and ticket.

use crate::data::{self, Bill, FLEET, ROUTES, rupees};
use crate::{App, Stage, scene};
use leptos::{ev, html, prelude::*};
use std::collections::BTreeMap;
use std::time::Duration;
use wasm_bindgen::JsCast;

fn app() -> App {
    expect_context()
}
fn by_id(id: &str) -> Option<web_sys::HtmlElement> {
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
fn Roll(#[prop(into)] value: Signal<i64>, #[prop(optional)] money: bool) -> impl IntoView {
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
fn Icon(d: &'static str) -> impl IntoView {
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=d /></svg> }
}
const RIGHT: &str = "M5 12h14M13 6l6 6-6 6";
const LEFT: &str = "M19 12H5M11 6l-6 6 6 6";
const SWAP: &str = "M4 9h15M15 5l4 4M20 15H5M9 19l-4-4";
const DOWN: &str = "M6 9l6 6 6-6";
const HELP: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.7.3-1 .8-1 1.6M12 16.6v.1";
const USER: &str = "M12 11.5a3.8 3.8 0 1 0 0-7.6 3.8 3.8 0 0 0 0 7.6zM5 20c.6-3.6 3.400-5.500 7-5.500s6.400 1.900 7 5.500";
const LOCK: &str = "M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3";
const PLUS: &str = "M12 5v14M5 12h14";
const CHECK: &str = "M5 12.500l4.500 4.500L19 7.500";
const SAVE: &str = "M12 4v11M7.500 11l4.500 4.500 4.500-4.500M5 20h14";
const DATE: &str = "M4 6h16v14H4zM4 10.500h16M8.500 3.500v4M15.500 3.500v4";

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

/// Departure and arrival for the current trip: ("21:30", "07:45", days later, "10h 15m").
fn times(a: App) -> (String, String, i32, String) {
    let c = &FLEET[a.coach.get()];
    let d = data::duration(a.coach.get(), a.route.get());
    let (arrive, days) = data::clock((c.depart + d) as i32);
    (data::clock(c.depart as i32).0, arrive, days, data::span(d))
}
fn night_label(a: App) -> String {
    a.nights.with_value(|n| {
        let n = &n[a.night.get()];
        format!("{}, {} {}", n.week, n.day, n.month)
    })
}
fn theme(a: App) -> String {
    let c = FLEET[a.coach.get()].css;
    format!("--c1:{};--c2:{};--soft:{};--dot:{}", c[0], c[1], c[2], c[3])
}

// -------------------------------------------------------------------- page

#[component]
pub fn Page() -> impl IntoView {
    let a = app();
    let canvas = NodeRef::<html::Canvas>::new();
    canvas.on_load(move |c| {
        leptos::task::spawn_local(async move {
            // the livery and the route board are drawn with the display face, so wait for it
            let face = document().fonts().load("64px Anton");
            let _ = wasm_bindgen_futures::JsFuture::from(face).await;
            if let Err(e) = scene::Scene::start(c, a) {
                leptos::logging::error!("3D is off: {e:?}");
                a.no_3d.set(true);
                a.arrive();
            }
        });
    });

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
        let typing = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()).is_some_and(|t| t.tag_name() == "INPUT");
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
        <canvas
            id="scene" node_ref=canvas aria-hidden="true"
            on:wheel=wheel
            on:pointerdown=move |e| {
                let _ = canvas.get_untracked().map(|c| c.set_pointer_capture(e.pointer_id()));
                scene::with(|s| s.pointer_down(e.offset_x() as f64, e.offset_y() as f64));
            }
            on:pointermove=move |e| scene::with(|s| s.pointer_move(e.offset_x() as f64, e.offset_y() as f64, e.pointer_type() == "mouse"))
            on:pointerup=move |e| scene::with(|s| s.pointer_up(e.offset_x() as f64, e.offset_y() as f64))
            on:pointercancel=move |_| scene::with(|s| s.pointer_gone())
            on:pointerleave=move |_| scene::with(|s| s.pointer_gone())
        ></canvas>
        <main class="ui" style=move || theme(a) data-stage=move || format!("{:?}", a.stage.get())>
            <Bar />
            <Show when=move || a.no_3d.get()>
                <p class="note">"This browser can't show the 3D view (WebGL 2 is off), but you can still book from the seat map."</p>
            </Show>
            {move || match a.stage.get() {
                Stage::Showroom => view! { <Showroom /> }.into_any(),
                Stage::Cabin => view! { <Cabin /> }.into_any(),
                Stage::Seat => view! { <Pass /> }.into_any(),
                Stage::Checkout | Stage::Paying => ().into_any(),
                _ => ().into_any(),
            }}
            <Booking />
            <Tip />
            <div class="toast" class:on=move || a.toast.get().is_some() role="status">{move || a.toast.get()}</div>
        </main>
        <div class="dip" class:on=move || a.dip.get()></div>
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
    let soon = move |_| a.say("This is a demo: accounts and saved trips aren't part of it.");
    view! {
        <header id="bar" class="bar">
            <div class="logo pill" aria-label="Moonberth Coaches" role="img">
                <svg id="nav-mark" viewBox="0 0 132 64"><use href="#mark" /></svg>
                <span class="words"><b id="nav-one">"MOONBERTH"</b><b id="nav-two">"COACHES"</b></span>
            </div>
            <Show when=inside>
                <button class="pill back" on:click=move |_| a.dip_to(Stage::Showroom, None)><Icon d=LEFT /><span>"All coaches"</span></button>
                <div class="pill which"><b>{move || FLEET[a.coach.get()].name}</b><span>{move || FLEET[a.coach.get()].kind}</span></div>
            </Show>
            <Show when=idle>
                <button class="pill trip" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                    <span>{move || ROUTES[a.route.get()].from.1}</span><Icon d=SWAP /><span>{move || ROUTES[a.route.get()].to.1}</span>
                    <em>{move || match a.night.get() { 0 => "Tonight · ", 1 => "Tomorrow · ", _ => "" }}{move || night_label(a)}<Icon d=DOWN /></em>
                </button>
                <nav class="more">
                    <button class="pill mine" on:click=soon>"My trips"</button>
                    <button class="pill round" aria-label="Help" on:click=move |_| a.say("Swipe to a coach, step inside, and tap a green seat.")><Icon d=HELP /></button>
                    <button class="pill round" aria-label="Account" on:click=soon><Icon d=USER /></button>
                </nav>
            </Show>
            <Show when=move || a.stage.get() == Stage::Cabin>
                <div class="modes">
                    <div class="pill seg">
                        <button aria-pressed=move || (!a.top.get()).to_string() on:click=move |_| a.top.set(false)>"Walk inside"</button>
                        <button aria-pressed=move || a.top.get().to_string() on:click=move |_| a.top.set(true)>"Top view"</button>
                    </div>
                    <Show when=move || FLEET[a.coach.get()].layout.raised()>
                        <div class="pill seg">
                            {[0, 1].map(|d| view! {
                                <button aria-pressed=move || (a.deck.get() == d).to_string() on:click=move |_| a.deck.set(d)>
                                    {move || FLEET[a.coach.get()].layout.deck_names()[d]}
                                </button>
                            })}
                        </div>
                    </Show>
                </div>
            </Show>
        </header>
        <Show when=move || open.get() && idle()>
            <div class="scrim" on:click=move |_| open.set(false)></div>
            <section class="picker card" aria-label="Choose a trip">
                <h2 class="tag">"Where to?"</h2>
                {ROUTES.iter().enumerate().map(|(i, r)| view! {
                    <button class="route" aria-pressed=move || (a.route.get() == i).to_string() on:click=move |_| a.change_trip(i, a.night.get_untracked())>
                        <b>{r.from.0}<i>"→"</i>{r.to.0}</b><span>{r.from.1}" → "{r.to.1}</span><small>{r.km}" km"</small>
                    </button>
                }).collect_view()}
                <h2 class="tag">"When?"</h2>
                <div class="nights">
                    {a.nights.get_value().into_iter().enumerate().map(|(i, n)| view! {
                        <button aria-pressed=move || (a.night.get() == i).to_string() on:click=move |_| { a.change_trip(a.route.get_untracked(), i); open.set(false) }>
                            <small>{n.week}</small><b>{n.day}</b><small>{n.month}</small>
                        </button>
                    }).collect_view()}
                </div>
            </section>
        </Show>
    }
}

#[component]
fn Showroom() -> impl IntoView {
    let a = app();
    let c = move || &FLEET[a.coach.get()];
    let left = Signal::derive(move || a.booked.with(|b| b.iter().filter(|t| !**t).count() as i64));
    let all = move || a.places.with(|p| p.len());
    view! {
        <p class="hint">"Drag · scroll · swipe"</p>
        <button class="pill round arrow prev" aria-label="Previous coach" on:click=move |_| a.swipe(-1)><Icon d="M15 5l-7 7 7 7" /></button>
        <button class="pill round arrow next" aria-label="Next coach" on:click=move |_| a.swipe(1)><Icon d="M9 5l7 7-7 7" /></button>
        <section id="panel" class="card show" aria-label="Coach">
            <div class="head">
                <div class="intro">
                    <p class="tag count"><b>"0"{move || a.coach.get() + 1}</b>" / 05"
                        <span class="dots">{(0..5).map(|i| view! { <i class:on=move || a.coach.get() == i></i> }).collect_view()}</span>
                        <span class="star">"★ "{move || c().rating}</span>" ("{move || c().reviews}" reviews)"</p>
                    <h1>{move || c().tagline.0}" "<i>{move || c().tagline.1}</i></h1>
                    <p class="blurb">{move || c().blurb}</p>
                    <p class="has">{move || c().amenities.iter().take(4).copied().collect::<Vec<_>>().join(" · ")}<em>" +"{move || c().amenities.len() - 4}</em></p>
                </div>
                <div class="pick" role="group" aria-label="Coaches">
                    {FLEET.iter().enumerate().map(|(i, f)| view! {
                        <button class="chip" id=format!("chip-{i}") aria-pressed=move || (a.coach.get() == i).to_string()
                            style=format!("--dot:{}", f.css[3]) on:click=move |_| a.show(i)><i></i>{f.title}</button>
                    }).collect_view()}
                </div>
                <button class="go" disabled=move || a.moving.get() on:click=move |_| a.enter()>"Step inside "{move || c().title}<Icon d=RIGHT /></button>
            </div>
            <dl class="facts">
                <div class="wide"><dt>"Coach"</dt><dd>{move || c().kind}</dd><small>{move || c().axle}</small></div>
                <div class="wide"><dt>"Layout"</dt><dd>{move || c().layout_label}</dd><small>{move || c().layout_note}</small></div>
                <div><dt>"Departs → arrives"</dt><dd>{move || times(a).0}" → "{move || times(a).1}<sup>{move || match times(a).2 { 0 => String::new(), d => format!("+{d}") }}</sup></dd>
                    <small>{move || ROUTES[a.route.get()].from.0}" → "{move || ROUTES[a.route.get()].to.0}</small></div>
                <div><dt>"Duration"</dt><dd>{move || times(a).3}</dd><small>{move || ROUTES[a.route.get()].km}" km"</small></div>
                <div><dt>"Seats left"</dt><dd class="big"><Roll value=left /></dd>
                    <span class="meter"><i style=move || format!("width:{}%", left.get() as usize * 100 / all().max(1))></i></span><small>"of "{all}</small></div>
                <div><dt>"Fare from"</dt><dd class="big fare"><Roll value=Signal::derive(move || data::fare_from(a.coach.get(), a.route.get())) money=true /></dd><small>"per place · incl. A/C"</small></div>
            </dl>
        </section>
    }
}

fn fares(a: App) -> Vec<i64> {
    a.places.with(|ps| a.picks.with(|v| v.iter().map(|&i| data::fare(a.coach.get(), a.route.get(), &ps[i])).collect()))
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
                <p class="tag"><span>{move || if FLEET[a.coach.get()].layout.raised() { FLEET[a.coach.get()].layout.deck_names()[a.deck.get()] } else { "Seat map" }}</span><span>"Front →"</span></p>
                <div class="deck">
                    {move || {
                        let (deck, coach, route) = (a.deck.get(), a.coach.get(), a.route.get());
                        a.places.get().into_iter().enumerate().filter(|(_, p)| p.deck == deck).map(|(i, p)| {
                            let long = p.kind != data::Kind::Recliner;
                            let (w, h) = (if long { 14.4 } else { 5.6 }, p.width / 2.5 * 100.0);
                            let place = format!("left:{}%;top:{}%;width:{w}%;height:{h}%", (p.x + 6.4) / 12.2 * 100.0 - w / 2.0, (p.z + 1.25) / 2.5 * 100.0 - h / 2.0);
                            let price = rupees(data::fare(coach, route, &p));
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
                            format!("left:{}%;top:{}%", (x + 6.4) / 12.2 * 100.0, (FLEET[a.coach.get()].layout.aisle() + 1.25) / 2.5 * 100.0)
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
        let taken = a.booked.with(|b| b[i]);
        let price = if taken { "Booked".to_string() } else { rupees(data::fare(a.coach.get(), a.route.get(), &p)) };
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
        let (coach, route) = (a.coach.get_untracked(), a.route.get_untracked());
        let (c, r) = (&FLEET[coach], &ROUTES[route]);
        let price = rupees(data::fare(coach, route, &p));
        let (dep, arr, days, dur) = untrack(|| times(a));
        let next = (coach + 1 < FLEET.len()).then_some(coach + 1);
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
                        <p class="strip tag">"Boarding pass · "<b>{c.name}</b><span>{p.describe()}</span></p>
                        <div class="cities">
                            <div><b>{r.from.0}</b><small>{r.from.1}" · "{dep}</small></div>
                            <div class="way tag"><span>{dur}</span><i></i></div>
                            <div><b>{r.to.0}</b><small>{r.to.1}" · "{arr}{(days > 0).then(|| format!(" +{days}"))}</small></div>
                        </div>
                        <dl><div><dt>"Date"</dt><dd>{untrack(|| night_label(a))}</dd></div><div><dt>"Boarding"</dt><dd>{r.board[0].0}</dd></div>
                            <div><dt>"Fare"</dt><dd class="big">{price.clone()}</dd></div></dl>
                    </div>
                    <div class="stub">
                        <p class="strip tag">{if p.deck == 1 { "Upper deck" } else { "Lower deck" }}</p>
                        <span class="tag">{p.noun()}</span><b>{p.label.clone()}</b><Bars text=format!("{}{}", c.name, p.label) count=26 />
                    </div>
                </div>
                <div class="acts">
                    <button class="go" on:click=move |_| if a.pick() { a.dip_to(Stage::Checkout, None) }>"Book "{p.label.clone()}" · "{price}<Icon d=RIGHT /></button>
                    <button class="pill" on:click=move |_| if a.pick() { a.stand() }><Icon d=PLUS />"Add & pick more"</button>
                    <button class="pill" on:click=move |_| a.stand()><Icon d=LEFT />"Back to aisle"</button>
                    {next.map(|n| view! {
                        <button class="pill" on:click=move |_| a.dip_to(Stage::Cabin, Some(n))><span class="ask">"Not "<i>"satisfied?"</i></span>"See "{FLEET[n].title}<Icon d=RIGHT /></button>
                    })}
                </div>
            </section>
        }
    })
}

// -------------------------------------------------------------------- checkout and ticket

#[derive(Clone, Default, PartialEq)]
struct Person {
    name: String,
    age: String,
    who: &'static str,
}

#[derive(Clone)]
struct Order {
    pnr: String,
    people: Vec<(String, String, String)>,
    paid: i64,
    board: (&'static str, String),
    drop: &'static str,
    contact: String,
}

/// Everything typed at checkout. Lives above the stages, so going back to the seats keeps it.
#[derive(Clone, Copy)]
struct Form {
    board: RwSignal<usize>,
    drop: RwSignal<usize>,
    people: RwSignal<BTreeMap<usize, Person>>,
    mobile: RwSignal<String>,
    email: RwSignal<String>,
    addons: [RwSignal<bool>; 3],
    pay: RwSignal<usize>,
    upi: RwSignal<String>,
    card: RwSignal<String>,
    expiry: RwSignal<String>,
    bank: RwSignal<usize>,
}

fn good_age(s: &str) -> bool {
    s.parse::<u32>().is_ok_and(|n| (1..=120).contains(&n))
}
fn good_upi(s: &str) -> bool {
    s.split_once('@').is_some_and(|(a, b)| a.len() > 1 && b.len() > 1 && !b.contains('@')) && !s.contains(' ')
}
const BANKS: [&str; 4] = ["State Bank", "HDFC", "ICICI", "Axis"];

#[component]
fn Booking() -> impl IntoView {
    let a = app();
    let f = Form {
        board: RwSignal::new(0),
        drop: RwSignal::new(1),
        people: RwSignal::new(BTreeMap::new()),
        mobile: RwSignal::new(String::new()),
        email: RwSignal::new(String::new()),
        addons: [RwSignal::new(true), RwSignal::new(false), RwSignal::new(false)],
        pay: RwSignal::new(0),
        upi: RwSignal::new(String::new()),
        card: RwSignal::new(String::new()),
        expiry: RwSignal::new(String::new()),
        bank: RwSignal::new(0),
    };
    let order = RwSignal::new(None::<Order>);
    // other points on another route; other people in other seats
    Effect::new(move |_| {
        a.route.track();
        f.board.set(0);
        f.drop.set(1);
    });
    Effect::new(move |_| {
        a.coach.track();
        f.people.set(BTreeMap::new());
    });
    view! {
        {move || match a.stage.get() {
            Stage::Checkout => Some(view! { <Checkout f order /> }.into_any()),
            Stage::Paying => Some(view! { <Paying /> }.into_any()),
            Stage::Ticket => order.get().map(|o| view! { <Ticket o order /> }.into_any()),
            _ => None,
        }}
    }
}

#[component]
fn Field(
    label: &'static str,
    value: RwSignal<String>,
    ok: fn(&str) -> bool,
    wrong: &'static str,
    #[prop(default = "text")] mode: &'static str,
    #[prop(optional)] shape: Option<fn(&str) -> String>,
    #[prop(default = "off")] fill: &'static str,
) -> impl IntoView {
    let bad = move || value.with(|v| !v.is_empty() && !ok(v));
    view! {
        <label class="field" class:bad=bad><span>{label}</span>
            <input type="text" inputmode=mode autocomplete=fill aria-invalid=move || bad().to_string() prop:value=move || value.get()
                on:input:target=move |e| {
                    let raw = e.target().value();
                    let v = shape.map_or(raw.clone(), |s| s(&raw));
                    if v != raw { e.target().set_value(&v); }
                    value.set(v);
                } />
            <Show when=bad><small>{wrong}</small></Show>
        </label>
    }
}

#[component]
fn Checkout(f: Form, order: RwSignal<Option<Order>>) -> impl IntoView {
    let a = app();
    let bill = Memo::new(move |_| Bill::new(&fares(a), f.addons[0].get(), f.addons[1].get(), f.addons[2].get()));
    let line = move |get: fn(&Bill) -> i64| Signal::derive(move || get(&bill.get()));
    let r = &ROUTES[a.route.get_untracked()];
    let c = &FLEET[a.coach.get_untracked()];
    let (dep, arr, days, dur) = untrack(|| times(a));
    let trip = data::duration(a.coach.get_untracked(), a.route.get_untracked()) as i32;
    let start = c.depart as i32;
    let seats: Vec<(usize, String)> =
        a.places.with_untracked(|p| a.picks.with_untracked(|v| v.iter().map(|&i| (i, p[i].label.clone())).collect()));
    let points = |name: &'static str, list: &'static [(&'static str, i32); 3], base: i32, chosen: RwSignal<usize>| {
        list.iter().enumerate().map(move |(i, (place, off))| view! {
            <label class="point"><input type="radio" name=name prop:checked=move || chosen.get() == i on:change=move |_| chosen.set(i) /><span>{*place}</span><small>{data::clock(base + off).0}</small></label>
        }).collect_view()
    };
    let addon = |k: usize, title: &'static str, text: &'static str| {
        view! {
            <label class="point"><input type="checkbox" prop:checked=move || f.addons[k].get() on:change:target=move |e| f.addons[k].set(e.target().checked()) /><span>{title}<em>{text}</em></span></label>
        }
    };

    let pay = move |_| {
        let blank_or = |s: RwSignal<String>, ok: fn(&str) -> bool| s.with_untracked(|v| v.is_empty() || ok(v));
        let ages = f.people.with_untracked(|m| m.values().all(|p| p.age.is_empty() || good_age(&p.age)));
        let method = match f.pay.get_untracked() {
            0 => blank_or(f.upi, good_upi),
            1 => blank_or(f.card, |s| s.len() == 19) && blank_or(f.expiry, good_expiry),
            _ => true,
        };
        if !(ages && method && blank_or(f.mobile, data::valid_mobile) && blank_or(f.email, data::valid_email)) {
            // focusing also scrolls it into view
            if let Some(el) = document().query_selector(".sheet .bad input").ok().flatten() {
                let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
            }
            return a.say("One of the fields needs a second look.");
        }
        let people = a.places.with_untracked(|ps| {
            a.picks.with_untracked(|v| {
                v.iter()
                    .enumerate()
                    .map(|(n, &i)| {
                        let who = f.people.with_untracked(|m| m.get(&i).cloned().unwrap_or_default());
                        let name = if who.name.trim().is_empty() { format!("Passenger {}", n + 1) } else { who.name.trim().to_string() };
                        (ps[i].label.clone(), name, ps[i].describe().to_string())
                    })
                    .collect()
            })
        });
        let contact = [f.mobile, f.email].iter().map(|s| s.get_untracked()).find(|s| !s.is_empty()).unwrap_or_else(|| "—".into());
        let (place, off) = r.board[f.board.get_untracked()];
        order.set(Some(Order {
            pnr: data::pnr(js_sys::Math::random),
            people,
            paid: bill.get_untracked().total(),
            board: (place, data::clock(start + off).0),
            drop: r.drop[f.drop.get_untracked()].0,
            contact,
        }));
        a.stage.set(Stage::Paying);
        set_timeout(move || a.stage.set(Stage::Ticket), Duration::from_millis(3000));
    };

    view! {
        <section id="panel" class="card sheet" aria-label="Review and pay">
            <header><div><p class="tag">"Step 2 of 2"</p><h1>"Review "<i>"& pay"</i></h1></div>
                <button class="pill" on:click=move |_| a.dip_to(Stage::Cabin, None)><Icon d=LEFT />"Seats"</button></header>
            <div class="scroll">
                <div class="trip box">
                    <p class="tag"><span>{c.name}" · "{c.kind}</span><span>{untrack(|| night_label(a))}</span></p>
                    <div class="cities"><div><b>{dep}</b><small>{r.from.1}</small></div><div class="way tag"><i></i><span>{dur}</span></div>
                        <div><b>{arr}<sup>{(days > 0).then(|| format!("+{days}"))}</sup></b><small>{r.to.1}</small></div></div>
                    <div class="tags">{seats.iter().map(|(_, l)| view! { <span class="seat">{l.clone()}</span> }).collect_view()}</div>
                </div>
                <fieldset><legend>"Boarding point"</legend>{points("board", &r.board, start, f.board)}</fieldset>
                <fieldset><legend>"Dropping point"</legend>{points("drop", &r.drop, start + trip, f.drop)}</fieldset>
                <fieldset><legend>"Passengers"</legend>
                    {seats.iter().map(|(i, label)| {
                        let i = *i;
                        let get = move |g: fn(&Person) -> String| f.people.with(|m| m.get(&i).map(g).unwrap_or_default());
                        let old = move || !get(|p| p.age.clone()).is_empty() && !good_age(&get(|p| p.age.clone()));
                        view! {
                            <div class="person box"><b class="seat">{label.clone()}</b>
                                <label class="field"><span>"Full name"</span><input type="text" autocomplete="off" maxlength="40" prop:value=move || get(|p| p.name.clone())
                                    on:input:target=move |e| f.people.update(|m| m.entry(i).or_default().name = e.target().value()) /></label>
                                <label class="field age" class:bad=old><span>"Age"</span><input type="text" inputmode="numeric" maxlength="3" autocomplete="off" aria-invalid=move || old().to_string() prop:value=move || get(|p| p.age.clone())
                                    on:input:target=move |e| f.people.update(|m| m.entry(i).or_default().age = e.target().value()) /></label>
                                <div class="who" role="group" aria-label="Gender">{["Male", "Female", "Other"].map(|w| view! {
                                    <button type="button" class="chip" aria-pressed=move || f.people.with(|m| m.get(&i).is_some_and(|p| p.who == w)).to_string()
                                        on:click=move |_| f.people.update(|m| m.entry(i).or_default().who = w)>{w}</button>
                                })}</div>
                            </div>
                        }
                    }).collect_view()}
                </fieldset>
                <fieldset><legend>"Contact"</legend><div class="two">
                    <Field label="Mobile number" value=f.mobile ok=data::valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" />
                    <Field label="Email for the e-ticket" value=f.email ok=data::valid_email wrong="Like name@example.com" mode="email" />
                </div></fieldset>
                <fieldset><legend>"Add-ons"</legend>
                    {addon(0, "Travel insurance", "₹29 per passenger")}
                    {addon(1, "Free cancellation", "₹99, until 6 hours before")}
                    {addon(2, "Dinner box", "₹149 per passenger")}
                </fieldset>
                <fieldset><legend>"Pay with"</legend>
                    <div class="seg pill">{["UPI", "Card", "Net banking"].into_iter().enumerate().map(|(k, n)| view! {
                        <button type="button" aria-pressed=move || (f.pay.get() == k).to_string() on:click=move |_| f.pay.set(k)>{n}</button>
                    }).collect_view()}</div>
                    {move || match f.pay.get() {
                        0 => view! { <Field label="UPI ID" value=f.upi ok=good_upi wrong="Like name@bank" /> }.into_any(),
                        1 => view! { <div class="two"><Field label="Card number" value=f.card ok=|s| s.len() == 19 wrong="Sixteen digits" mode="numeric" shape=data::group_card />
                            <Field label="Expiry (MM/YY)" value=f.expiry ok=good_expiry wrong="Month, then year" mode="numeric" shape=data::group_expiry /></div> }.into_any(),
                        _ => view! { <div class="who">{BANKS.into_iter().enumerate().map(|(k, b)| view! {
                            <button type="button" class="chip" aria-pressed=move || (f.bank.get() == k).to_string() on:click=move |_| f.bank.set(k)>{b}</button>
                        }).collect_view()}</div> }.into_any(),
                    }}
                    <p class="demo">"Demo checkout: no real payment is taken and nothing you type is sent. Every field is optional, so please don't use real card details."</p>
                </fieldset>
                <dl class="bill box">
                    <div><dt>"Base fare"</dt><dd><Roll value=line(|b| b.base) money=true /></dd></div>
                    <div><dt>"Add-ons"</dt><dd><Roll value=line(|b| b.addons) money=true /></dd></div>
                    <div><dt>"GST (5%)"</dt><dd><Roll value=line(|b| b.gst) money=true /></dd></div>
                    <div><dt>"Convenience fee"</dt><dd><Roll value=line(|b| b.fee) money=true /></dd></div>
                </dl>
            </div>
            <footer><div class="sum"><span class="tag">"To pay"</span><b><Roll value=line(Bill::total) money=true /></b></div>
                <button class="go" on:click=pay><Icon d=LOCK />"Pay securely"</button></footer>
        </section>
    }
}

fn good_expiry(s: &str) -> bool {
    s.len() == 5 && s[..2].parse::<u32>().is_ok_and(|m| (1..=12).contains(&m))
}

#[component]
fn Paying() -> impl IntoView {
    view! {
        <section class="card paying" role="status">
            <h1>"Confirming your "<i>"journey"</i></h1>
            {["Payment authorised", "Seats locked on the coach", "Issuing your e-ticket"].into_iter().enumerate().map(|(k, t)| view! {
                <p style=format!("--at:{}s", [0.7, 1.5, 2.3][k])><span><Icon d=CHECK /></span>{t}</p>
            }).collect_view()}
        </section>
    }
}

#[component]
fn Ticket(o: Order, order: RwSignal<Option<Order>>) -> impl IntoView {
    let a = app();
    let (coach, route) = (a.coach.get_untracked(), a.route.get_untracked());
    let (c, r) = (&FLEET[coach], &ROUTES[route]);
    let (dep, arr, days, dur) = untrack(|| times(a));
    let date = untrack(|| night_label(a));
    let seats = o.people.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" ");
    let h = data::hash(&o.pnr);
    let plate = format!("KA 01 {} {:04}", o.pnr[..2].replace(|c: char| c.is_ascii_digit(), "D"), 1000 + h % 9000);

    // QR as one path of unit squares
    let (side, path) =
        qrcode::QrCode::new(format!("{}|{}|{}-{}|{}|{seats}", o.pnr, c.name, r.from.0, r.to.0, a.date_key(a.night.get_untracked())))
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

    // a floating-time event, so it lands at the right local hour whatever the device's zone
    let key = a.date_key(a.night.get_untracked()).replace('-', "");
    let end_key = a.nights.with_value(|n| n.get(a.night.get_untracked() + days as usize).map(|n| n.key.replace('-', "")));
    let stamp = |day: &str, t: &str| format!("{day}T{}00", t.replace(':', ""));
    let finish = match end_key {
        Some(k) => format!("DTEND:{}", stamp(&k, &arr)),
        None => format!("DURATION:PT{}M", data::duration(coach, route)),
    };
    let ics = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Moonberth//EN\r\nBEGIN:VEVENT\r\nUID:{0}@moonberth\r\nDTSTAMP:{6}\r\nDTSTART:{1}\r\n{finish}\r\nSUMMARY:{2} {3} to {4}\r\nLOCATION:{5}\r\nDESCRIPTION:PNR {0}\\, seats {seats}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        o.pnr,
        stamp(&key, &dep),
        c.title,
        r.from.1,
        r.to.1,
        o.board.0,
        String::from(js_sys::Date::new_0().to_iso_string())[..19].replace(['-', ':'], "") + "Z"
    );
    let calendar = format!("data:text/calendar;charset=utf-8,{}", String::from(js_sys::encode_uri_component(&ics)));
    let again = move |_| {
        a.picks.set(vec![]);
        a.seat.set(None);
        a.stage.set(Stage::Showroom);
        order.set(None);
    };
    view! {
        <section class="done" aria-label="Your e-ticket">
            <div class="paper ticket">
                <div class="body">
                    <div class="strip"><div><p class="tag">"E-ticket · "{c.kind}</p><b>{c.name}</b></div><span class="ok"><i><Icon d=CHECK /></i>"Booking confirmed"</span></div>
                    <div class="cities">
                        <div><b>{r.from.0}</b><small>{r.from.1}" · "{dep}</small></div>
                        <div class="way tag"><i></i><span>{dur}<br />{r.km}" km"</span></div>
                        <div><b>{r.to.0}</b><small>{r.to.1}" · "{arr}{(days > 0).then(|| format!(" +{days}"))}</small></div>
                    </div>
                    <dl>
                        <div><dt>"Date"</dt><dd>{date}</dd></div><div><dt>"Boarding at"</dt><dd>{o.board.0}" · "{o.board.1}</dd></div><div><dt>"Dropping at"</dt><dd>{o.drop}</dd></div>
                        <div><dt>"Coach"</dt><dd>{plate}</dd></div><div><dt>"Amount paid"</dt><dd>{rupees(o.paid)}</dd></div><div><dt>"Contact"</dt><dd class="cut">{o.contact}</dd></div>
                    </dl>
                    <ul>{o.people.into_iter().map(|(seat, name, what)| view! { <li><b>{seat}</b><span>{name}</span><small>{what}</small></li> }).collect_view()}</ul>
                </div>
                <div class="stub">
                    <div class="strip"><p class="tag">"PNR"</p><code>{o.pnr.clone()}</code></div>
                    <svg class="qr" viewBox=format!("-2 -2 {0} {0}", side + 4) role="img" aria-label="QR code with your booking"><path d=path /></svg>
                    <small>"Show this at the door. Boarding closes 10 min before departure."</small>
                    <Bars text=o.pnr count=34 />
                </div>
            </div>
            <div class="acts">
                <button class="go" on:click=again>"Book another trip"<Icon d=RIGHT /></button>
                <button class="pill" on:click=move |_| { let _ = window().print(); }><Icon d=SAVE />"Download / print"</button>
                <a class="pill" href=calendar download="coach-trip.ics"><Icon d=DATE />"Add to calendar"</a>
            </div>
        </section>
    }
}
