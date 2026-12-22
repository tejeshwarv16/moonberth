//! The pages without 3D: signing in, a traveller's trips and following the bus.

use crate::api::{self, Ui, nothing};
use crate::data::{self, Booking, Contact, Me, Role, Track, rupees};
use crate::map::{BusMap, ago, quiet};
use crate::ui::{CALL, Field, Icon, LEFT, Links, Logo, PIN, Pay, RIGHT, Ticket, Toast, by_id, colours};
use leptos::{ev, prelude::*};
use serde_json::json;

pub fn go(to: &str) {
    let _ = window().location().set_href(to);
}
pub fn sure(question: &str) -> bool {
    window().confirm_with_message(question).unwrap_or(false)
}

#[component]
pub fn Page(path: String) -> impl IntoView {
    let ui = expect_context::<Ui>();
    if let Some(l) = by_id("loader") {
        l.remove()
    }
    let _ = document().body().map(|b| b.class_list().add_1("landed"));
    // who is asking decides what to show, so wait for that
    let known = RwSignal::new(false);
    leptos::task::spawn_local(async move {
        ui.look().await;
        known.set(true);
    });
    let path = StoredValue::new(path);
    let body = move || {
        let path = path.get_value();
        let signed = ui.me.with_untracked(|m| m.is_some());
        match path.trim_end_matches('/') {
            "/login" => view! { <SignIn /> }.into_any(),
            "/agency" => view! { <Join /> }.into_any(),
            _ if !signed => view! { <SignIn stay=true /> }.into_any(),
            "/trips" => view! { <Trips /> }.into_any(),
            "/console" => view! { <crate::console::Console /> }.into_any(),
            p if p.starts_with("/track/") => view! { <Follow pnr=p["/track/".len()..].to_string() /> }.into_any(),
            _ => view! { <section class="panel"><h1>"Nothing "<i>"here"</i></h1><p>"That page doesn't exist."</p><a class="go" href="/">"See the buses"</a></section> }
                .into_any(),
        }
    };
    view! {
        <div class="page">
            <header class="bar"><Logo /><nav class="more"><a class="pill" href="/">"Buses"</a><Links /></nav></header>
            <main><Show when=move || known.get() fallback=|| view! { <p class="wait"><span class="spin"></span></p> }>{body()}</Show></main>
            <Toast />
        </div>
    }
}

// -------------------------------------------------------------------- accounts

fn long(s: &str) -> bool {
    s.len() >= 8
}

/// Sign in, or make a traveller's account.
#[component]
pub fn Account(done: Callback<()>) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let new = RwSignal::new(false);
    let [name, email, phone, password] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let busy = RwSignal::new(false);
    let send = move |e: ev::SubmitEvent| {
        e.prevent_default();
        busy.set(true);
        let body = json!({"name": name.get_untracked(), "email": email.get_untracked(), "phone": phone.get_untracked(), "password": password.get_untracked()});
        let path = if new.get_untracked() { "/signup" } else { "/login" };
        leptos::task::spawn_local(async move {
            let got = api::post::<Me>(path, &body).await;
            busy.try_set(false);
            match got {
                Ok(me) => {
                    ui.say(format!("Welcome, {}.", me.name));
                    ui.me.set(Some(me));
                    done.run(());
                }
                Err(e) => ui.say(e),
            }
        });
    };
    view! {
        <form class="account" on:submit=send>
            <div class="pill seg">
                <button type="button" aria-pressed=move || (!new.get()).to_string() on:click=move |_| new.set(false)>"Sign in"</button>
                <button type="button" aria-pressed=move || new.get().to_string() on:click=move |_| new.set(true)>"New here"</button>
            </div>
            <Show when=move || new.get()>
                <Field label="Your name" value=name fill="name" />
                <Field label="Mobile" value=phone ok=data::valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" fill="tel" />
            </Show>
            <Field label="Email" value=email ok=data::valid_email wrong="Like name@example.com" mode="email" fill="username" />
            {move || if new.get() {
                view! { <Field label="Password, 8 characters or more" value=password ok=long wrong="At least 8 characters" kind="password" fill="new-password" /> }
            } else {
                view! { <Field label="Password" value=password kind="password" fill="current-password" /> }
            }}
            <button class="go" disabled=move || busy.get()>{move || if new.get() { "Create account" } else { "Sign in" }}<Icon d=RIGHT /></button>
        </form>
    }
}

#[component]
fn SignIn(
    /// Come back to the page that asked for it.
    #[prop(optional)]
    stay: bool,
) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let [old, new] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let done = Callback::new(move |()| {
        if stay {
            return drop(window().location().reload());
        }
        go(if ui.me.with_untracked(|m| m.as_ref().is_some_and(|m| m.role != Role::Customer)) { "/console" } else { "/trips" })
    });
    let out = move |_| {
        leptos::task::spawn_local(async move {
            match api::post::<()>("/logout", &nothing()).await {
                Ok(()) => go("/"),
                Err(e) => ui.say(e),
            }
        })
    };
    let change = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let body = json!({"old": old.get_untracked(), "new": new.get_untracked()});
        leptos::task::spawn_local(async move {
            match api::post::<()>("/password", &body).await {
                Ok(()) => {
                    old.set(String::new());
                    new.set(String::new());
                    ui.say("Password changed. Your other devices are signed out.");
                }
                Err(e) => ui.say(e),
            }
        });
    };
    // read once: signing in here moves on to another page
    match ui.me.get_untracked() {
        None => view! {
            <section class="panel narrow"><h1>"Sign "<i>"in"</i></h1>
                <p class="demo">"Travellers, agency staff and the admin all sign in here."</p>
                <Account done />
                <p class="demo">"Do you run buses? "<a href="/agency">"List your agency"</a></p>
            </section>
        }
        .into_any(),
        Some(me) => view! {
            <section class="panel narrow"><p class="tag">{me.role.name()}{me.agency.map(|a| format!(" · {a}"))}</p><h1>{me.name}</h1>
                <p>{me.email}<br />{me.phone}</p>
                <button class="pill" on:click=out>"Sign out"</button>
                <form class="account" on:submit=change>
                    <h2 class="tag">"Change password"</h2>
                    <Field label="Current password" value=old kind="password" fill="current-password" />
                    <Field label="New password" value=new ok=long wrong="At least 8 characters" kind="password" fill="new-password" />
                    <button class="pill">"Change it"</button>
                </form>
            </section>
        }
        .into_any(),
    }
}

/// An agency asks to join.
#[component]
fn Join() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let [agency, city, upi, name, email, phone, password] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let send = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let v = |s: RwSignal<String>| s.get_untracked();
        let body = json!({"agency": v(agency), "city": v(city), "upi": v(upi), "name": v(name), "email": v(email), "phone": v(phone), "password": v(password)});
        leptos::task::spawn_local(async move {
            match api::post::<Me>("/agency-signup", &body).await {
                Ok(_) => go("/console"),
                Err(e) => ui.say(e),
            }
        });
    };
    view! {
        <section class="panel narrow"><h1>"List your "<i>"agency"</i></h1>
            <p class="demo">"Add your buses, drivers and trips straight away. They go on sale once the admin approves the agency."</p>
            <form class="account" on:submit=send>
                <Field label="Agency name" value=agency fill="organization" />
                <Field label="City" value=city fill="address-level2" />
                <Field label="UPI ID, where travellers pay you" value=upi ok=|s| data::valid_upi(s.trim()) wrong="Like name@bank" />
                <Field label="Your name" value=name fill="name" />
                <Field label="Mobile" value=phone ok=data::valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" fill="tel" />
                <Field label="Email" value=email ok=data::valid_email wrong="Like name@example.com" mode="email" fill="username" />
                <Field label="Password, 8 characters or more" value=password ok=long wrong="At least 8 characters" kind="password" fill="new-password" />
                <button class="go">"Ask to join"<Icon d=RIGHT /></button>
            </form>
        </section>
    }
}

// -------------------------------------------------------------------- a traveller's trips

/// The word for a booking's state, and its colour.
pub fn state(b: &Booking) -> (&'static str, &'static str) {
    match (b.status.as_str(), b.trip.status.as_str()) {
        ("confirmed", "running") => ("On the road", "good"),
        ("confirmed", "done") => ("Travelled", ""),
        ("confirmed", _) => ("Confirmed", "good"),
        ("held", _) => ("Not paid yet", "warn"),
        ("checking", _) => ("Checking payment", "warn"),
        ("cancelled", _) if b.refund > 0 && !b.refunded => ("Refund due", "warn"),
        ("cancelled", _) if b.refunded => ("Refunded", ""),
        ("cancelled", _) => ("Cancelled", "bad"),
        _ => ("Expired", ""),
    }
}

#[component]
fn Trips() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let list = RwSignal::new(None::<Vec<Booking>>);
    let open = RwSignal::new(None::<Booking>);
    let load = move || {
        leptos::task::spawn_local(async move {
            match api::get::<Vec<Booking>>("/bookings").await {
                Ok(v) => list.set(Some(v)),
                Err(e) => ui.say(e),
            }
        })
    };
    load();
    let send = move |path: String, body: serde_json::Value| {
        leptos::task::spawn_local(async move {
            match api::post::<Booking>(&path, &body).await {
                Ok(b) if b.refund > 0 => ui.say(format!("Cancelled. {} owes you {}.", b.trip.agency, rupees(b.refund))),
                Ok(_) => ui.say("Done."),
                Err(e) => ui.say(e),
            }
            load();
        })
    };
    let row = move |b: Booking| {
        let (word, tone) = state(&b);
        let ahead = b.trip.status == "scheduled" && ["held", "checking", "confirmed"].contains(&b.status.as_str());
        let follow = b.status == "confirmed" && ["scheduled", "running"].contains(&b.trip.status.as_str());
        let rate = b.status == "confirmed" && b.trip.status == "done" && b.stars.is_none();
        let unpaid = ["held", "checking"].contains(&b.status.as_str());
        let path = StoredValue::new(format!("/bookings/{}", b.pnr));
        let ask = match b.status.as_str() {
            "held" => "Give these seats back?".to_string(),
            _ if b.flexi => format!(
                "Cancel this trip? You bought free cancellation: up to {} hours before departure you get back {}. Later than that, nothing.",
                data::FLEXI_HOURS,
                rupees(b.total - data::CANCELLATION)
            ),
            _ => "Cancel this trip? It was booked without free cancellation, so nothing is refunded.".into(),
        };
        let kept = StoredValue::new(b.clone());
        view! {
            <li class="box" style=colours(&b.trip)>
                <div class="what"><b>{b.route.from_name.clone()}" → "{b.route.to_name.clone()}</b>
                    <small>{data::nice_date(b.trip.depart_at)}" · "{data::hhmm(b.trip.depart_at)}" · "{b.trip.agency.clone()}" · "{b.trip.name.clone()}</small></div>
                <div class="what"><span class=format!("badge {tone}")>{word}</span><small>{b.pnr.clone()}" · seats "{b.labels()}" · "{rupees(b.total)}</small></div>
                {(!b.note.is_empty()).then(|| view! { <p class="demo">{b.note.clone()}</p> })}
                <div class="acts">
                    {follow.then(|| view! { <a class="go" href=format!("/track/{}", b.pnr)><Icon d=PIN />"Track the bus"</a> })}
                    {(b.status == "confirmed" || unpaid).then(|| view! { <button class="pill" on:click=move |_| open.set(Some(kept.get_value()))>{if unpaid { "Pay" } else { "Ticket" }}</button> })}
                    {ahead.then(|| view! { <button class="plain" on:click=move |_| if sure(&ask) { send(format!("{}/cancel", path.get_value()), nothing()) }>"Cancel"</button> })}
                    {rate.then(|| view! { <span class="rate" role="group" aria-label="Rate this trip">"How was it? "{(1..=5).map(|n| view! {
                        <button aria-label=format!("{n} stars") on:click=move |_| send(format!("{}/review", path.get_value()), json!({"stars": n}))>"★"</button> }).collect_view()}</span> })}
                    {b.stars.map(|n| view! { <span class="star">{"★".repeat(n as usize)}</span> })}
                </div>
            </li>
        }
    };
    view! {
        <Show when=move || open.with(|o| o.is_none()) fallback=move || {
            let b = open.get_untracked();
            view! {
                <button class="pill" on:click=move |_| { open.set(None); load() }><Icon d=LEFT />"My trips"</button>
                {b.map(|b| if b.status == "confirmed" {
                    view! { <Ticket b /> }.into_any()
                } else {
                    view! { <section class="card paying still"><Pay b done=Callback::new(move |b: Booking| { load(); open.set((b.status == "confirmed").then_some(b)) }) /></section> }.into_any()
                })}
            }
        }>
            <h1>"My "<i>"trips"</i></h1>
            <ul class="rows trips">{move || list.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
            <Show when=move || list.with(|l| l.as_ref().is_some_and(|l| l.is_empty()))><p>"No trips yet."</p><a class="go" href="/">"Find a bus"<Icon d=RIGHT /></a></Show>
        </Show>
    }
}

// -------------------------------------------------------------------- following a bus

#[component]
fn Call(who: Contact, what: &'static str) -> impl IntoView {
    let tel = format!("tel:{}", who.phone.replace(' ', ""));
    view! { <a class="call box" href=tel><Icon d=CALL /><span><small>{what}</small><b>{who.name}</b></span><code>{who.phone.clone()}</code></a> }
}
/// Where the bus is, in words, and whom to call.
#[component]
pub fn BusCard(t: Track) -> impl IntoView {
    let trip = t.trip;
    let place = match &t.position {
        _ if trip.status == "scheduled" => ("Not left yet".to_string(), "warn"),
        None => ("Waiting for the driver's phone".into(), "warn"),
        Some(p) if quiet(p.at) => (format!("No signal, last seen {}", ago(p.at)), "warn"),
        Some(p) => (format!("{}{}", p.speed.map(|s| format!("{s:.0} km/h · ")).unwrap_or_default(), ago(p.at)), "good"),
    };
    let pretend = t.position.as_ref().is_some_and(|p| p.demo);
    view! {
        <div class="bus-card" style=colours(&trip)>
            <p class="tag">{trip.agency.clone()}</p>
            <h1>{trip.name.clone()}" "<i>{trip.reg.clone()}</i></h1>
            <p><span class=format!("badge {}", place.1)>{place.0}</span>{pretend.then(|| view! { <span class="sham" title="Moved along the real road by the demo, not by a phone">"Demo"</span> })}</p>
            <p><b>{t.route.from_name}" → "{t.route.to_name}</b><br />{data::nice_date(trip.depart_at)}" · "{data::hhmm(trip.depart_at)}" → "{data::hhmm(trip.arrive_at())}</p>
            {t.driver.map(|d| view! { <Call who=d what="Driver" /> })}
            <Call who=t.agency what="Agency" />
        </div>
    }
}

#[component]
fn Follow(pnr: String) -> impl IntoView {
    let track = RwSignal::new(None::<Track>);
    let failed = RwSignal::new(None::<String>);
    let path = format!("/track/{pnr}");
    let mine = RwSignal::new(None::<Vec<String>>);
    leptos::task::spawn_local(async move {
        let b = api::get::<Booking>(&format!("/bookings/{pnr}")).await;
        mine.set(Some(b.map(|b| vec![b.boarding().0.to_string(), b.dropping().0.to_string()]).unwrap_or_default()));
    });
    api::every(5, move || {
        let path = path.clone();
        leptos::task::spawn_local(async move {
            match api::get::<Track>(&path).await {
                Ok(t) => {
                    failed.try_set(None);
                    track.try_set(Some(t));
                }
                Err(e) => drop(failed.try_set(Some(e))),
            }
        })
    });
    let ready = Memo::new(move |_| track.with(|t| t.is_some()) && mine.with(|m| m.is_some()));
    view! {
        <Show when=move || failed.get().is_some()><p class="badge warn" role="status">{move || failed.get()}</p></Show>
        <Show when=move || ready.get()>
            <div class="follow">
                <BusMap buses=Signal::derive(move || track.get().into_iter().collect::<Vec<_>>()) road=track mine=mine.get_untracked().unwrap_or_default() pick=Callback::new(|_| ()) />
                <aside class="card">{move || track.get().map(|t| view! { <BusCard t /> })}</aside>
            </div>
        </Show>
        <p><a class="pill" href="/trips"><Icon d=LEFT />"My trips"</a></p>
    }
}
