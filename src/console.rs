//! The console: agencies run their buses here and the admin runs everything. The server decides who may do what;
//! this only leaves out what it would refuse.

use crate::api::{self, Ui, nothing};
use crate::data::{Track, *};
use crate::map::{self, BusMap};
use crate::pages::{BusCard, state, sure};
use crate::ui::{Field, Icon, PLUS, colours};
use leptos::{ev, prelude::*};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Home,
    Drive,
    Live,
    Bookings,
    Trips,
    Buses,
    Repairs,
    People,
    Agencies,
    Routes,
    Activity,
}
impl Tab {
    const ALL: [Tab; 11] = [
        Tab::Home,
        Tab::Drive,
        Tab::Live,
        Tab::Bookings,
        Tab::Trips,
        Tab::Buses,
        Tab::Repairs,
        Tab::People,
        Tab::Agencies,
        Tab::Routes,
        Tab::Activity,
    ];
    fn name(self, r: Role) -> &'static str {
        match self {
            Tab::Home => "Overview",
            Tab::Drive => "My drives",
            Tab::Live => "Live map",
            Tab::Bookings => "Bookings",
            Tab::Trips => "Trips",
            Tab::Buses => "Buses",
            Tab::Repairs => "Repairs",
            Tab::People => "People",
            Tab::Agencies if r == Role::Admin => "Agencies",
            Tab::Agencies => "Agency",
            Tab::Routes => "Routes",
            Tab::Activity => "Activity",
        }
    }
    fn key(self) -> String {
        format!("#{}", self.name(Role::Admin).to_lowercase().replace(' ', "-"))
    }
    fn open_to(self, r: Role) -> bool {
        match self {
            Tab::Drive => r == Role::Driver,
            Tab::Live | Tab::Repairs => true,
            Tab::Buses => r.repairs(),
            Tab::Routes => r == Role::Admin,
            Tab::Activity => r.owns(),
            _ => r.runs(),
        }
    }
}

/// Something from the server, asked for again when `path` changes or the second signal is bumped.
fn ask<T: DeserializeOwned + Clone + Send + Sync + 'static>(path: impl Fn() -> String + 'static) -> (RwSignal<Option<T>>, RwSignal<u32>) {
    let (ui, got, again, last) = (expect_context::<Ui>(), RwSignal::new(None), RwSignal::new(0u32), StoredValue::new(String::new()));
    Effect::new(move |_| {
        again.get();
        let path = path();
        last.set_value(path.clone());
        leptos::task::spawn_local(async move {
            let res = api::get::<T>(&path).await;
            if last.try_get_value() != Some(path) {
                return;
            }
            match res {
                Ok(v) => drop(got.try_set(Some(v))),
                Err(e) => ui.say(e),
            }
        });
    });
    (got, again)
}
/// Do something, say how it went, then look again.
fn act(ui: Ui, path: String, body: Value, said: &'static str, again: RwSignal<u32>) {
    leptos::task::spawn_local(async move {
        match api::post::<Value>(&path, &body).await {
            Ok(_) => ui.say(said),
            Err(e) => ui.say(e),
        }
        again.try_update(|n| *n += 1);
    });
}
fn text() -> RwSignal<String> {
    RwSignal::new(String::new())
}
fn moment(ts: i64) -> String {
    format!("{} · {}", nice_date(ts), hhmm(ts))
}
fn tel(phone: &str) -> impl IntoView + use<> {
    view! { <a href=format!("tel:{}", phone.replace(' ', ""))>{phone.to_string()}</a> }
}

#[component]
fn Select(label: &'static str, value: RwSignal<String>, #[prop(into)] options: Signal<Vec<(String, String)>>) -> impl IntoView {
    // a list that arrives late, or changes, always has something chosen
    Effect::new(move |_| {
        options.with(|o| {
            if !o.is_empty() && !o.iter().any(|(k, _)| value.with(|v| v == k)) {
                value.set(o[0].0.clone())
            }
        })
    });
    view! {
        <label class="field"><span>{label}</span>
            <select on:change:target=move |e| value.set(e.target().value())>
                {move || options.get().into_iter().map(|(k, name)| {
                    let mine = k.clone();
                    view! { <option value=k selected=move || value.with(|v| *v == mine)>{name}</option> }
                }).collect_view()}
            </select>
        </label>
    }
}
/// Chips to pick one of a few filters.
#[component]
fn Chips(value: RwSignal<&'static str>, options: Vec<(&'static str, &'static str)>) -> impl IntoView {
    view! { <div class="who">{options.into_iter().map(|(k, name)| view! {
    <button class="chip" aria-pressed=move || (value.get() == k).to_string() on:click=move |_| value.set(k)>{name}</button> }).collect_view()}</div> }
}
#[component]
fn Search(value: RwSignal<String>, hint: &'static str) -> impl IntoView {
    view! { <input class="search" type="search" placeholder=hint aria-label=hint on:change:target=move |e| value.set(e.target().value()) /> }
}
#[component]
fn Empty(when: Signal<bool>, children: ChildrenFn) -> impl IntoView {
    view! { <Show when=move || when.get()><p class="demo">{children()}</p></Show> }
}

#[component]
pub fn Console() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let Some(me) = ui.me.get_untracked().filter(|m| m.role != Role::Customer) else {
        return view! { <section class="panel narrow"><h1>"Staff "<i>"only"</i></h1><p>"Your trips are in My trips."</p><a class="go" href="/trips">"My trips"</a></section> }.into_any();
    };
    let role = me.role;
    let tabs: Vec<Tab> = Tab::ALL.into_iter().filter(|t| t.open_to(role)).collect();
    let hash = window().location().hash().unwrap_or_default();
    let tab = RwSignal::new(tabs.iter().find(|t| t.key() == hash).copied().unwrap_or(tabs[0]));
    // the tab is in the address, so a reload or the back button lands on it
    let known = tabs.clone();
    let moved = window_event_listener(ev::hashchange, move |_| {
        let hash = window().location().hash().unwrap_or_default();
        if let Some(t) = known.iter().find(|t| t.key() == hash) {
            tab.set(*t)
        }
    });
    on_cleanup(move || moved.remove());
    let share = Share { trip: RwSignal::new(None), state: RwSignal::new(String::new()) };
    provide_context(share);
    if role == Role::Driver {
        share.keep_going(ui);
    }
    view! {
        <p class="tag">{me.agency.clone().unwrap_or_else(|| "Everything".into())}" · "{role.name()}</p>
        {(me.agency_status.as_deref() == Some("pending")).then(|| view! { <p class="badge warn">"Waiting for the admin to approve your agency. You can set everything up; trips go on sale after that."</p> })}
        <nav class="tabs" aria-label="Console">{tabs.into_iter().map(|t| view! {
            <a class="chip" href=t.key() aria-current=move || (tab.get() == t).then_some("page")>{t.name(role)}</a> }).collect_view()}</nav>
        {move || match tab.get() {
            Tab::Home => view! { <Home role /> }.into_any(),
            Tab::Drive => view! { <Drive /> }.into_any(),
            Tab::Live => view! { <Live role /> }.into_any(),
            Tab::Bookings => view! { <Bookings /> }.into_any(),
            Tab::Trips => view! { <Trips /> }.into_any(),
            Tab::Buses => view! { <Buses role /> }.into_any(),
            Tab::Repairs => view! { <Repairs role /> }.into_any(),
            Tab::People => view! { <People role me=me.id /> }.into_any(),
            Tab::Agencies => view! { <Agencies role /> }.into_any(),
            Tab::Routes => view! { <Routes /> }.into_any(),
            Tab::Activity => view! { <Activity /> }.into_any(),
        }}
    }
    .into_any()
}

#[component]
fn Home(role: Role) -> impl IntoView {
    let (now, again) = ask::<Overview>(|| "/console/overview".into());
    api::every(20, move || again.update(|n| *n += 1));
    let tile = |tab: Tab, name: &'static str, value: String, warn: bool| {
        view! { <a class="tile box" class:warn=warn href=tab.key()><small>{name}</small><b>{value}</b></a> }
    };
    move || {
        now.get().map(|o| {
            view! {
                <div class="tiles">
                    {tile(Tab::Live, "On the road now", o.running.to_string(), false)}
                    {tile(Tab::Trips, "Leaving in 24 hours", o.upcoming.to_string(), false)}
                    {tile(Tab::Bookings, "Payments to check", o.to_check.to_string(), o.to_check > 0)}
                    {tile(Tab::Bookings, "Refunds to send", o.refunds.to_string(), o.refunds > 0)}
                    {tile(Tab::Bookings, "Seats sold today", o.sold_today.to_string(), false)}
                    {tile(Tab::Bookings, "Taken today", rupees(o.earned_today), false)}
                    {tile(Tab::Bookings, "Taken in 30 days", rupees(o.earned_month), false)}
                    {tile(Tab::Repairs, "Open repairs", o.open_jobs.to_string(), false)}
                    {(role == Role::Admin).then(|| tile(Tab::Agencies, "Agencies to approve", o.pending_agencies.to_string(), o.pending_agencies > 0))}
                    {tile(if role == Role::Admin { Tab::People } else { Tab::Bookings }, "Travellers so far", o.travellers.to_string(), false)}
                </div>
            }
        })
    }
}

// -------------------------------------------------------------------- the map

#[component]
fn Live(role: Role) -> impl IntoView {
    let (buses, again) = ask::<Vec<Track>>(|| "/console/live".into());
    api::every(5, move || again.update(|n| *n += 1));
    let chosen = RwSignal::new(None::<i64>);
    let road = RwSignal::new(None::<Track>);
    let ui = expect_context::<Ui>();
    Effect::new(move |_| {
        let Some(id) = chosen.get() else { return road.set(None) };
        leptos::task::spawn_local(async move {
            match api::get::<Track>(&format!("/console/live/{id}")).await {
                Ok(t) if chosen.try_get_untracked() == Some(Some(id)) => road.set(Some(t)),
                Ok(_) => {}
                Err(e) => ui.say(e),
            }
        });
    });
    let all = Signal::derive(move || buses.get().unwrap_or_default());
    let one = move || chosen.get().and_then(|id| all.with(|v| v.iter().find(|t| t.trip.id == id).cloned()));
    // one bus chosen: only that one, on its road
    let shown = Signal::derive(move || match one() {
        Some(t) => vec![t],
        None => all.get(),
    });
    let riders = Memo::new(move |_| chosen.get().filter(|_| role.runs()));
    view! {
        <div class="follow">
            <BusMap buses=shown road pick=Callback::new(move |id| chosen.set(Some(id))) />
            <aside class="card">
                {move || match one() {
                    Some(t) => view! { <button class="chip" on:click=move |_| chosen.set(None)>"All buses"</button><BusCard t /> }.into_any(),
                    None => view! {
                        <h1>{move || all.with(|v| v.len())}" "<i>"on the road"</i></h1>
                        <ul class="rows">{move || all.get().into_iter().map(|t| {
                            let id = t.trip.id;
                            let still = t.position.as_ref().is_none_or(|p| map::quiet(p.at));
                            view! { <li><button class="bus-line" style=colours(&t.trip) on:click=move |_| chosen.set(Some(id))><i class:off=still></i>
                                <span><b>{t.trip.name.clone()}</b><small>{t.trip.agency.clone()}</small></span><small>{t.route.from.clone()}" → "{t.route.to.clone()}</small></button></li> }
                        }).collect_view()}</ul>
                    }.into_any(),
                }}
                {move || riders.get().map(|id| view! { <Riders trip=id /> })}
            </aside>
        </div>
    }
}
/// The travellers on one trip, with their numbers.
#[component]
fn Riders(trip: i64, #[prop(optional)] tick: bool) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (list, again) = ask::<Vec<Booking>>(move || format!("/console/bookings?trip={trip}&show=confirmed"));
    view! {
        <h2 class="tag">"Travellers"</h2>
        <Empty when=Signal::derive(move || list.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"Nobody has booked this one yet."</Empty>
        <ul class="rows">{move || list.get().unwrap_or_default().into_iter().map(|b| {
            let (at, when) = b.boarding();
            let at = format!("{at} · {}", hhmm(when));
            view! {
                <li class="box rider"><div class="what"><b>{b.customer.clone()}</b><small>{tel(&b.phone)}" · "{at}</small></div>
                    <div class="who">{b.seats.iter().map(|s| {
                        let (id, on) = (s.id, s.boarded);
                        let name = format!("{} · {}, {}", s.label, s.name, s.age);
                        if tick {
                            view! { <button class="chip" aria-pressed=on.to_string() title="On board?" on:click=move |_| act(ui, format!("/console/seats/{id}/boarded"), json!({"on": !on}), if on { "Not on board" } else { "On board" }, again)>{name}</button> }.into_any()
                        } else {
                            view! { <span class="badge" class:good=on>{name}</span> }.into_any()
                        }
                    }).collect_view()}</div></li>
            }
        }).collect_view()}</ul>
    }
}

// -------------------------------------------------------------------- the driver

/// This phone's position, sent along while a trip runs. Lives above the tabs, so looking elsewhere doesn't stop it.
#[derive(Clone, Copy)]
struct Share {
    trip: RwSignal<Option<i64>>,
    state: RwSignal<String>,
}
impl Share {
    fn keep_going(self, ui: Ui) {
        let stop = StoredValue::new_local(None::<js_sys::Function>);
        let trip = Memo::new(move |_| self.trip.get());
        Effect::new(move |_| {
            let id = trip.get();
            stop.update_value(|s| {
                if let Some(f) = s.take() {
                    let _ = f.call0(&wasm_bindgen::JsValue::NULL);
                }
            });
            let Some(id) = id else { return self.state.set(String::new()) };
            self.state.set("Looking for this phone's position…".into());
            let off = map::watch(
                move |lat, lng, speed| {
                    leptos::task::spawn_local(async move {
                        match api::post::<()>(&format!("/console/trips/{id}/position"), &json!({"lat": lat, "lng": lng, "speed": speed}))
                            .await
                        {
                            Ok(()) => {
                                self.state.set(format!("Travellers can see the bus. Sent at {}. Keep this page open.", hhmm(api::now())))
                            }
                            Err(e) => self.state.set(e),
                        }
                    })
                },
                move |why| {
                    self.state.set(why.clone());
                    ui.say(why);
                },
            );
            stop.set_value(Some(off));
        });
        // a reload in the middle of a trip picks it up again
        leptos::task::spawn_local(async move {
            if let Ok(v) = api::get::<Vec<Trip>>("/console/trips").await {
                self.trip.set(v.iter().find(|t| t.status == "running").map(|t| t.id))
            }
        });
    }
}

#[component]
fn Drive() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let share = expect_context::<Share>();
    let (trips, again) = ask::<Vec<Trip>>(|| "/console/trips".into());
    let (routes, _) = ask::<Vec<Route>>(|| "/routes".into());
    let open = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        if let Some(v) = trips.get() {
            share.trip.set(v.iter().find(|t| t.status == "running").map(|t| t.id))
        }
    });
    view! {
        <Show when=move || !share.state.with(|s| s.is_empty())><p class="badge good" role="status">{move || share.state.get()}</p></Show>
        <Empty when=Signal::derive(move || trips.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"No trips for you yet. The office plans them."</Empty>
        <ul class="rows">{move || trips.get().unwrap_or_default().into_iter().filter(|t| ["scheduled", "running"].contains(&t.status.as_str())).take(20).map(|t| {
            let id = t.id;
            let running = t.status == "running";
            let soon = !running && t.depart_at < api::now() + DAY / 2;
            view! {
                <li class="box" style=colours(&t)>
                    <div class="what"><b>{route_name(routes, t.route_id)}</b><small>{moment(t.depart_at)}" · "{t.name.clone()}" · "{t.reg.clone()}" · "{t.taken}" seats sold"</small></div>
                    <div class="acts">
                        {soon.then(|| view! { <button class="go" on:click=move |_| act(ui, format!("/console/trips/{id}/start"), nothing(), "Trip started. Drive safely.", again)>"Start trip"</button> })}
                        {running.then(|| view! { <button class="go" on:click=move |_| if sure("Has the bus arrived? Travellers stop seeing it.") { act(ui, format!("/console/trips/{id}/finish"), nothing(), "Trip finished.", again) }>"Arrived"</button> })}
                        <button class="pill" on:click=move |_| open.update(|o| *o = if *o == Some(id) { None } else { Some(id) })>"Passengers"</button>
                    </div>
                    {move || (open.get() == Some(id)).then(|| view! { <Riders trip=id tick=true /> })}
                </li>
            }
        }).collect_view()}</ul>
    }
}
fn route_name(routes: RwSignal<Option<Vec<Route>>>, id: i64) -> String {
    routes.with(|r| r.iter().flatten().find(|r| r.id == id).map(|r| format!("{} → {}", r.from_name, r.to_name)).unwrap_or_default())
}

// -------------------------------------------------------------------- bookings and money

#[component]
fn Bookings() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let show = RwSignal::new("checking");
    let q = text();
    let (list, again) = ask::<Vec<Booking>>(move || {
        format!("/console/bookings?show={}&q={}", show.get(), String::from(js_sys::encode_uri_component(&q.get())))
    });
    let row = move |b: Booking| {
        let (word, tone) = state(&b);
        let pnr = b.pnr.clone();
        let button = move |what: &'static str, name: &'static str, ask: String, said: &'static str, main: bool| {
            let path = format!("/console/bookings/{pnr}/{what}");
            view! { <button class=if main { "pill main" } else { "plain" } on:click=move |_| if ask.is_empty() || sure(&ask) { act(ui, path.clone(), nothing(), said, again) }>{name}</button> }
        };
        let owed = b.status == "cancelled" && b.refund > 0 && !b.refunded;
        let live = ["held", "checking", "confirmed"].contains(&b.status.as_str()) && b.trip.status == "scheduled";
        view! {
            <li class="box">
                <div class="what"><b>{b.customer.clone()}</b><small>{tel(&b.phone)}" · "{b.email.clone()}</small></div>
                <div class="what"><b>{b.route.from.clone()}" → "{b.route.to.clone()}" · "{b.labels()}</b><small>{moment(b.trip.depart_at)}" · "{b.trip.agency.clone()}" · "{b.trip.name.clone()}</small></div>
                <div class="what"><b>{rupees(b.total)}</b><small>{if b.utr.is_empty() { "No payment yet".to_string() } else { format!("UTR {}", b.utr) }}</small></div>
                <div class="what"><span class=format!("badge {tone}")>{word}</span><small>{b.pnr.clone()}{owed.then(|| format!(" · send back {}{}", rupees(b.refund), if b.verified { "" } else { ", but first check it ever arrived" }))}</small></div>
                <div class="acts">
                    {(b.status == "checking").then(|| view! {
                        {button("confirm", "Money arrived", String::new(), "Confirmed. The traveller has the ticket.", true)}
                        {button("reject", "Not found", format!("No payment of {} with UTR {}? This closes the booking.", rupees(b.total), b.utr), "Closed.", false)}
                    })}
                    {owed.then(|| button("refunded", "Refund sent", format!("Have you sent {} back to {}?", rupees(b.refund), b.customer), "Marked as sent.", true))}
                    {(live && b.status != "checking").then(|| button("cancel", "Cancel", "Cancel this booking? The whole amount is owed back if it was paid.".into(), "Cancelled.", false))}
                </div>
            </li>
        }
    };
    view! {
        <div class="tools"><Chips value=show options=vec![("checking", "To check"), ("refund", "Refunds to send"), ("confirmed", "Confirmed"), ("", "All")] /><Search value=q hint="PNR, name, phone or UTR" /></div>
        <Show when=move || show.get() == "checking"><p class="demo">"Look for the UTR and the amount in the agency's bank or UPI app before pressing Money arrived."</p></Show>
        <Empty when=Signal::derive(move || list.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"Nothing here."</Empty>
        <ul class="rows wide-rows">{move || list.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
    }
}

// -------------------------------------------------------------------- trips, buses and repairs

fn bus_options(buses: RwSignal<Option<Vec<Bus>>>) -> Signal<Vec<(String, String)>> {
    Signal::derive(move || {
        let list = buses.get().unwrap_or_default();
        list.into_iter()
            .filter(|b| b.status != "retired")
            .map(|b| (b.id.to_string(), format!("{} · {} · {}", b.name, b.reg, b.agency)))
            .collect()
    })
}

#[component]
fn Trips() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let day = RwSignal::new(date_key(api::now()));
    let (trips, again) = ask::<Vec<Trip>>(|| "/console/trips".into());
    let (routes, _) = ask::<Vec<Route>>(|| "/routes".into());
    let (buses, _) = ask::<Vec<Bus>>(|| "/console/buses".into());
    let (people, _) = ask::<Vec<Person>>(|| "/console/people".into());
    let adding = RwSignal::new(false);
    let [bus, route, driver] = std::array::from_fn(|_| text());
    let [date, time, days, price, upper] =
        [date_key(api::now() + DAY), "21:00".into(), "1".into(), "899".into(), "999".into()].map(RwSignal::new);
    // drivers of whichever agency owns that bus
    let drivers = move |agency: String| {
        let mut v = vec![(String::new(), "No driver yet".to_string())];
        v.extend(people.with(|p| {
            p.iter()
                .flatten()
                .filter(|p| p.role == Role::Driver && p.active && p.agency.as_ref() == Some(&agency))
                .map(|p| (p.id.to_string(), p.name.clone()))
                .collect::<Vec<_>>()
        }));
        v
    };
    let its_agency =
        move || buses.with(|b| b.iter().flatten().find(|b| b.id.to_string() == bus.get()).map(|b| b.agency.clone()).unwrap_or_default());
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let n = |s: RwSignal<String>| s.get_untracked().trim().parse::<i64>().unwrap_or(0);
        let new = NewTrip {
            bus_id: n(bus),
            route_id: n(route),
            date: date.get_untracked(),
            time: time.get_untracked(),
            days: n(days),
            price: n(price),
            upper_price: n(upper),
            driver_id: Some(n(driver)).filter(|d| *d > 0),
        };
        leptos::task::spawn_local(async move {
            match api::post::<i64>("/console/trips", &new).await {
                Ok(k) => {
                    ui.say(format!("Added {k} departures."));
                    day.set(new.date);
                    adding.set(false);
                    again.update(|n| *n += 1);
                }
                Err(e) => ui.say(e),
            }
        });
    };
    let row = move |t: Trip| {
        let id = t.id;
        let agency = t.agency.clone();
        let (word, tone) = match t.status.as_str() {
            "scheduled" => ("Planned", ""),
            "running" => ("On the road", "good"),
            "done" => ("Arrived", ""),
            _ => ("Cancelled", "bad"),
        };
        let planned = t.status == "scheduled";
        view! {
            <li class="box">
                <div class="what"><b>{hhmm(t.depart_at)}" · "{route_name(routes, t.route_id)}</b><small>{t.agency.clone()}" · "{t.name.clone()}" · "{t.reg.clone()}</small></div>
                <div class="what"><b>{t.taken}" of "{t.total()}" sold"</b><small>"from "{rupees(t.from_price())}</small></div>
                <div class="what"><span class=format!("badge {tone}")>{word}</span></div>
                {if planned {
                    let now = t.driver_id.map(|d| d.to_string()).unwrap_or_default();
                    view! { <select aria-label="Driver" on:change:target=move |e| act(ui, format!("/console/trips/{id}/driver"), json!({"driver_id": e.target().value().parse::<i64>().ok()}), "Driver changed.", again)>
                        {move || drivers(agency.clone()).into_iter().map(|(k, name)| { let on = k == now; view! { <option value=k selected=on>{name}</option> } }).collect_view()}</select> }.into_any()
                } else {
                    view! { <small>{t.driver.clone()}</small> }.into_any()
                }}
                <div class="acts">
                    {planned.then(|| view! { <button class="plain" on:click=move |_| if sure("Cancel this trip? Every booking on it closes, and whoever paid is owed all of it.") { act(ui, format!("/console/trips/{id}/cancel"), nothing(), "Trip cancelled.", again) }>"Cancel"</button> })}
                    {(t.status == "running").then(|| view! { <button class="plain" on:click=move |_| if sure("Mark this trip as arrived?") { act(ui, format!("/console/trips/{id}/finish"), nothing(), "Trip finished.", again) }>"Arrived"</button> })}
                </div>
            </li>
        }
    };
    let shown = Memo::new(move |_| {
        let day = day.get();
        trips.get().map(|v| v.into_iter().filter(|t| date_key(t.depart_at) == day).collect::<Vec<_>>())
    });
    view! {
        <div class="tools"><input type="date" aria-label="Day" prop:value=move || day.get() on:change:target=move |e| day.set(e.target().value()) />
            <button class="pill main" on:click=move |_| adding.update(|a| *a = !*a)><Icon d=PLUS />"Add trips"</button></div>
        <Show when=move || adding.get()>
            <form class="box form" on:submit=save>
                <Select label="Bus" value=bus options=bus_options(buses) />
                <Select label="Route" value=route options=Signal::derive(move || routes.get().unwrap_or_default().into_iter().map(|r| (r.id.to_string(), format!("{} → {}", r.from_name, r.to_name))).collect::<Vec<_>>()) />
                <Select label="Driver" value=driver options=Signal::derive(move || drivers(its_agency())) />
                <Field label="First day" value=date kind="date" />
                <Field label="Leaves at" value=time kind="time" />
                <Field label="Days in a row" value=days mode="numeric" />
                <Field label="Fare, lower deck or seats (₹)" value=price mode="numeric" />
                <Field label="Fare, upper deck (₹)" value=upper mode="numeric" />
                <button class="go">"Put on sale"</button>
            </form>
        </Show>
        <Empty when=Signal::derive(move || shown.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"No trips that day."</Empty>
        <ul class="rows wide-rows">{move || shown.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
    }
}

#[component]
fn Buses(role: Role) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (buses, again) = ask::<Vec<Bus>>(|| "/console/buses".into());
    let agencies = if role == Role::Admin { ask::<Vec<Agency>>(|| "/console/agencies".into()).0 } else { RwSignal::new(None) };
    // Some(0) is a new bus
    let editing = RwSignal::new(None::<i64>);
    let [agency, name, reg, layout, livery, amenities, status, painted, had] = std::array::from_fn(|_| text());
    let body = RwSignal::new(Body::default());
    let edit = move |b: Option<Bus>| {
        let id = b.as_ref().map_or(0, |b| b.id);
        let b = b.unwrap_or(Bus {
            id: 0,
            agency_id: 0,
            agency: String::new(),
            name: String::new(),
            reg: String::new(),
            layout: Layout::Mixed,
            body: Body::default(),
            livery: 0,
            amenities: "Charging, Water, Blanket".into(),
            status: "active".into(),
            open_jobs: 0,
        });
        let ours = buses.with_untracked(|v| v.as_ref().and_then(|v| v.first().map(|b| b.agency.clone())));
        painted.set(if role == Role::Admin && id == 0 {
            "Agency name".into()
        } else {
            Some(b.agency).filter(|a| !a.is_empty()).or(ours).unwrap_or("Agency name".into())
        });
        body.set(b.body);
        agency.set(b.agency_id.to_string());
        name.set(b.name);
        reg.set(b.reg);
        layout.set(b.layout.key().into());
        had.set(b.layout.key().into());
        livery.set(b.livery.to_string());
        amenities.set(b.amenities);
        status.set(b.status);
        editing.set(Some(id));
        by_top();
    };
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let v = |s: RwSignal<String>| s.get_untracked();
        let id = editing.get_untracked().unwrap_or(0);
        let bus = Bus {
            id,
            agency_id: v(agency).parse().unwrap_or(0),
            agency: String::new(),
            name: v(name),
            reg: v(reg),
            layout: seats(&v(layout)),
            body: body.get_untracked(),
            livery: v(livery).parse().unwrap_or(0),
            amenities: v(amenities),
            status: v(status),
            open_jobs: 0,
        };
        leptos::task::spawn_local(async move {
            let done = if id == 0 {
                api::post::<Value>("/console/buses", &bus).await
            } else {
                api::put::<Value>(&format!("/console/buses/{id}"), &bus).await
            };
            match done {
                Ok(_) => {
                    ui.say("Saved.");
                    editing.set(None);
                    again.update(|n| *n += 1);
                }
                Err(e) => ui.say(e),
            }
        });
    };
    let row = move |b: Bus| {
        let kept = StoredValue::new(b.clone());
        let tone = match b.status.as_str() {
            "active" => "good",
            "maintenance" => "warn",
            _ => "",
        };
        view! {
            <li class="box">
                <Sketch body=b.body livery=b.livery />
                <div class="what"><b><i class="paint" style=format!("--dot:{}", paint(b.livery).css[1])></i>{b.name.clone()}</b><small>{b.reg.clone()}" · "{b.agency.clone()}</small></div>
                <div class="what"><b>{b.body.name()}" · "{b.layout.kind()}</b><small>{places(b.layout, b.body).len()}" places · "{b.amenities.clone()}</small></div>
                <div class="what"><span class=format!("badge {tone}")>{b.status.clone()}</span><small>{(b.open_jobs > 0).then(|| format!("{} open repairs", b.open_jobs))}</small></div>
                <div class="acts">{role.runs().then(|| view! { <button class="plain" on:click=move |_| edit(Some(kept.get_value()))>"Edit"</button> })}</div>
            </li>
        }
    };
    let pairs = |v: Vec<(&str, &str)>| v.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    let layouts = Signal::derive(move || {
        let fits = Layout::ALL.into_iter().filter(|&l| body.get().fits(l));
        fits.map(|l| (l.key().to_string(), format!("{} · {}", l.kind(), places(l, body.get()).len()))).collect::<Vec<_>>()
    });
    let paints = StoredValue::new(LIVERIES.iter().enumerate().map(|(i, l)| (i.to_string(), l.name.to_string())).collect::<Vec<_>>());
    let states = StoredValue::new(pairs(vec![("active", "Active"), ("maintenance", "In maintenance"), ("retired", "Retired")]));
    view! {
        <div class="tools">{role.runs().then(|| view! { <button class="pill main" on:click=move |_| edit(None)><Icon d=PLUS />"Add a bus"</button> })}</div>
        <Show when=move || editing.get().is_some()>
            <form class="box form" on:submit=save>
                <Models body layout had livery name agency=painted />
                <Show when=move || role == Role::Admin && editing.get() == Some(0)>
                    <Select label="Agency" value=agency options=Signal::derive(move || agencies.get().unwrap_or_default().into_iter().map(|a| (a.id.to_string(), a.name)).collect::<Vec<_>>()) />
                </Show>
                <Field label="Name, painted on the bus" value=name ok=paintable wrong="3 to 9 letters or digits" />
                <Field label="Registration" value=reg />
                <Select label="Seats" value=layout options=layouts />
                <Select label="Colours" value=livery options=Signal::derive(move || paints.get_value()) />
                <Field label="On board, with commas" value=amenities />
                <Show when=move || editing.get() != Some(0)><Select label="State" value=status options=Signal::derive(move || states.get_value()) /></Show>
                <button class="go">"Save"</button><button type="button" class="plain" on:click=move |_| editing.set(None)>"Close"</button>
            </form>
        </Show>
        <ul class="rows wide-rows">{move || buses.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
    }
}
fn seats(key: &str) -> Layout {
    Layout::ALL.into_iter().find(|l| l.key() == key).unwrap_or_default()
}
/// A model from the side, in its colours.
#[component]
fn Sketch(body: Body, #[prop(into)] livery: Signal<i64>) -> impl IntoView {
    let [skin, glass] = crate::mesh::sketch(body);
    let wheels = crate::mesh::shape(body).axles;
    view! {
        <svg class="sketch" viewBox="-7.700 0 15.500 4.800" aria-hidden="true" style=move || format!("--dot:{}", paint(livery.get()).css[1])>
            <path d=skin /><path class="glass" d=glass />
            {wheels.into_iter().map(|x| view! { <circle cx=x.to_string() cy="4.080" r="0.520" /> }).collect_view()}
        </svg>
    }
}
/// Every 3D model to pick from, and the picked one to turn around, painted as the form says.
#[component]
fn Models(
    body: RwSignal<Body>,
    layout: RwSignal<String>,
    /// The seats it came with, given back when a model that takes them is picked again.
    had: RwSignal<String>,
    livery: RwSignal<String>,
    name: RwSignal<String>,
    agency: RwSignal<String>,
) -> impl IntoView {
    let a = crate::App::new(expect_context::<Ui>());
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let colours = Signal::derive(move || livery.with(|l| l.parse().unwrap_or(0)));
    a.stage.set(crate::Stage::Showroom);
    let show = move |cut: bool| {
        // seats that this model can't take are about to be swapped by their own list
        let (body, picked) = (body.get(), layout.with(|l| seats(l)));
        let layout = if body.fits(picked) { picked } else { Layout::ALL.into_iter().find(|&l| body.fits(l)).unwrap_or_default() };
        let name = name.with(|n| n.trim().to_uppercase());
        let name = if valid_bus_name(&name) { name } else { "YOURBUS".into() };
        // a new number each time, so the scene builds it afresh
        let id = a.coach.get_untracked() + 1;
        let trip = Trip { id, name, agency: agency.get(), body, layout, livery: colours.get(), ..Default::default() };
        batch(|| {
            a.found.set(Some(vec![trip]));
            a.coach.set(id);
            if cut {
                a.cut.update(|c| *c += 1);
            }
        });
    };
    Effect::new(move |was: Option<()>| show(was.is_some()));
    let pick = move |b: Body| {
        let first = had.with_untracked(|h| seats(h));
        if !body.get_untracked().fits(first) && b.fits(first) {
            layout.set(first.key().into());
        }
        body.set(b);
    };
    canvas.on_load(move |c| {
        leptos::task::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(document().fonts().load("64px Anton")).await;
            // closed again before the typeface came
            if c.is_connected() && crate::scene::Scene::start(c, a).is_err() {
                a.no_3d.set(true);
            }
        })
    });
    view! {
        <fieldset class="models">
            <legend>"Model"</legend>
            <Show when=move || !a.no_3d.get()><div class="stand"><crate::ui::Canvas canvas /><p>"Drag to turn it"</p></div></Show>
            <div class="shelf">{Body::ALL.into_iter().map(|b| view! {
                <label><input type="radio" name="model" prop:checked=move || body.get() == b on:change=move |_| pick(b) />
                    <Sketch body=b livery=colours /><b>{b.name()}</b><small>{b.note()}</small><small>{format!("{:.0} m · ", b.metres())}{if b.fits(Layout::Sleeper) && b.fits(Layout::Seats22) { "seats or berths" } else if b.fits(Layout::Sleeper) { "with berths" } else { "seats only" }}</small></label>
            }).collect_view()}</div>
        </fieldset>
    }
}
fn paintable(s: &str) -> bool {
    valid_bus_name(&s.trim().to_uppercase())
}
/// The forms sit above their lists.
fn by_top() {
    if let Some(p) = document().query_selector(".page").ok().flatten() {
        p.set_scroll_top(0)
    }
}

#[component]
fn Repairs(role: Role) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (jobs, again) = ask::<Vec<Job>>(|| "/console/jobs".into());
    let [bus, title] = std::array::from_fn(|_| text());
    let blocks = RwSignal::new(false);
    // drivers don't see the whole fleet, only what they drive
    let options = if role == Role::Driver {
        let (trips, _) = ask::<Vec<Trip>>(|| "/console/trips".into());
        Signal::derive(move || {
            let mut v: Vec<_> =
                trips.get().unwrap_or_default().into_iter().map(|t| (t.bus_id.to_string(), format!("{} · {}", t.name, t.reg))).collect();
            v.sort();
            v.dedup();
            v
        })
    } else {
        bus_options(ask::<Vec<Bus>>(|| "/console/buses".into()).0)
    };
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let body = json!({"bus_id": bus.get_untracked().parse::<i64>().unwrap_or(0), "title": title.get_untracked(), "blocks": blocks.get_untracked()});
        act(ui, "/console/jobs".into(), body, "Reported.", again);
        title.set(String::new());
        blocks.set(false);
    };
    let row = move |j: Job| {
        let id = j.id;
        view! {
            <li class="box">
                <div class="what"><b>{j.title.clone()}</b><small>{j.bus.clone()}" · "{j.agency.clone()}</small></div>
                <div class="what"><small>{j.opened_by.clone()}" · "{moment(j.opened_at)}</small>{j.closed_by.clone().map(|w| view! { <small>"Fixed by "{w}" · "{moment(j.closed_at.unwrap_or(0))}</small> })}</div>
                <div class="what">{match (j.closed_at, j.blocks) { (Some(_), _) => view! { <span class="badge good">"Fixed"</span> }, (_, true) => view! { <span class="badge bad">"Off the road"</span> }, _ => view! { <span class="badge warn">"Open"</span> } }}</div>
                <div class="acts">{(role.repairs() && j.closed_at.is_none()).then(|| view! { <button class="pill" on:click=move |_| act(ui, format!("/console/jobs/{id}/close"), nothing(), "Marked as fixed.", again)>"Fixed"</button> })}</div>
            </li>
        }
    };
    view! {
        <form class="box form" on:submit=save>
            <Select label="Bus" value=bus options />
            <Field label="What is wrong?" value=title />
            {role.repairs().then(|| view! { <label class="point"><input type="checkbox" prop:checked=move || blocks.get() on:change:target=move |e| blocks.set(e.target().checked()) /><span>"Keep it off the road until it's fixed"<em>"Its trips stop selling meanwhile"</em></span></label> })}
            <button class="go">"Report"</button>
        </form>
        <Empty when=Signal::derive(move || jobs.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"No repairs. Good."</Empty>
        <ul class="rows wide-rows">{move || jobs.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
    }
}

// -------------------------------------------------------------------- people, agencies and routes

#[component]
fn People(role: Role, me: i64) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (people, again) = ask::<Vec<Person>>(|| "/console/people".into());
    let agencies = if role == Role::Admin { ask::<Vec<Agency>>(|| "/console/agencies".into()).0 } else { RwSignal::new(None) };
    let show = RwSignal::new("");
    let q = text();
    let [agency, job, name, email, phone] = std::array::from_fn(|_| text());
    let secret = RwSignal::new(None::<(String, String)>);
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let v = |s: RwSignal<String>| s.get_untracked();
        let body =
            json!({"name": v(name), "email": v(email), "phone": v(phone), "role": v(job), "agency_id": v(agency).parse::<i64>().ok()});
        leptos::task::spawn_local(async move {
            match api::post::<String>("/console/people", &body).await {
                Ok(password) => {
                    secret.set(Some((email.get_untracked(), password)));
                    [name, email, phone].iter().for_each(|s| s.set(String::new()));
                    again.update(|n| *n += 1);
                }
                Err(e) => ui.say(e),
            }
        });
    };
    let jobs = StoredValue::new(Role::STAFF.iter().map(|r| (r.key().to_string(), r.name().to_string())).collect::<Vec<_>>());
    let mut kinds = vec![("", "Everyone")];
    kinds.extend(Role::STAFF.iter().map(|r| (r.key(), r.name())));
    if role == Role::Admin {
        kinds.push((Role::Customer.key(), "Travellers"));
    }
    let row = move |p: Person| {
        let (id, on) = (p.id, p.active);
        let ask = format!("Switch {}'s account off? They are signed out at once.", p.name);
        view! {
            <li class="box">
                <div class="what"><b>{p.name.clone()}</b><small>{p.role.name()}{p.agency.clone().map(|a| format!(" · {a}"))}</small></div>
                <div class="what"><small>{tel(&p.phone)}</small><small>{p.email.clone()}</small></div>
                <div class="what"><span class="badge" class:good=on class:bad=!on>{if on { "Active" } else { "Off" }}</span></div>
                <div class="acts">{(role.owns() && id != me).then(|| view! { <button class="plain" on:click=move |_| if !on || sure(&ask) { act(ui, format!("/console/people/{id}/active"), json!({"on": !on}), "Changed.", again) }>{if on { "Switch off" } else { "Switch on" }}</button> })}</div>
            </li>
        }
    };
    let shown = move || {
        let (kind, q) = (show.get(), q.get().to_lowercase());
        let hit = |p: &Person| {
            (kind.is_empty() || p.role.key() == kind)
                && (q.is_empty() || format!("{} {} {}", p.name, p.email, p.phone).to_lowercase().contains(&q))
        };
        people.get().map(|v| v.into_iter().filter(hit).map(row).collect_view())
    };
    view! {
        {role.owns().then(|| view! {
            <form class="box form" on:submit=save>
                {(role == Role::Admin).then(|| view! { <Select label="Agency" value=agency options=Signal::derive(move || agencies.get().unwrap_or_default().into_iter().map(|a| (a.id.to_string(), a.name)).collect::<Vec<_>>()) /> })}
                <Select label="Job" value=job options=Signal::derive(move || jobs.get_value()) />
                <Field label="Name" value=name />
                <Field label="Mobile" value=phone ok=valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" />
                <Field label="Email" value=email ok=valid_email wrong="Like name@example.com" mode="email" />
                <button class="go">"Add"</button>
            </form>
        })}
        {move || secret.get().map(|(who, password)| view! {
            <p class="badge warn">"First password for "{who}": "<code>{password}</code>" It is shown only now. Pass it on; they can change it after signing in."<button class="plain" on:click=move |_| secret.set(None)>"Hide"</button></p> })}
        <div class="tools"><Chips value=show options=kinds /><Search value=q hint="Name, email or phone" /></div>
        <ul class="rows wide-rows">{shown}</ul>
    }
}

#[component]
fn Agencies(role: Role) -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (list, again) = ask::<Vec<Agency>>(|| "/console/agencies".into());
    let editing = RwSignal::new(None::<Agency>);
    let [phone, city, upi] = std::array::from_fn(|_| text());
    let edit = move |a: Agency| {
        phone.set(a.phone.clone());
        city.set(a.city.clone());
        upi.set(a.upi.clone());
        editing.set(Some(a));
        by_top();
    };
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let Some(a) = editing.get_untracked() else { return };
        let body = json!({"phone": phone.get_untracked(), "city": city.get_untracked(), "upi": upi.get_untracked()});
        leptos::task::spawn_local(async move {
            match api::put::<Value>(&format!("/console/agencies/{}", a.id), &body).await {
                Ok(_) => {
                    ui.say("Saved.");
                    editing.set(None);
                    again.update(|n| *n += 1);
                }
                Err(e) => ui.say(e),
            }
        });
    };
    let row = move |a: Agency| {
        let id = a.id;
        let kept = StoredValue::new(a.clone());
        let tone = match a.status.as_str() {
            "approved" => "good",
            "pending" => "warn",
            _ => "bad",
        };
        let stop = format!("Suspend {}? Its staff are locked out and its trips stop selling. Bookings already made stay.", a.name);
        let set = move |to: &'static str| act(ui, format!("/console/agencies/{id}/status"), json!({"status": to}), "Changed.", again);
        view! {
            <li class="box">
                <div class="what"><b>{a.name.clone()}{a.demo.then(|| view! { <span class="sham">"Demo"</span> })}</b><small>{a.city.clone()}" · "{tel(&a.phone)}" · "{a.email.clone()}</small></div>
                <div class="what"><b>{a.buses}" buses · "{a.staff}" staff"</b><small>"Paid to "{a.upi.clone()}</small></div>
                <div class="what"><b>{rupees(a.earned)}</b><small>{a.sold}" seats sold"</small></div>
                <div class="what"><span class=format!("badge {tone}")>{a.status.clone()}</span></div>
                <div class="acts">
                    {(role == Role::Admin && a.status != "approved").then(|| view! { <button class="pill main" on:click=move |_| set("approved")>"Approve"</button> })}
                    {(role == Role::Admin && a.status != "suspended").then(|| view! { <button class="plain" on:click=move |_| if sure(&stop) { set("suspended") }>"Suspend"</button> })}
                    {role.owns().then(|| view! { <button class="plain" on:click=move |_| edit(kept.get_value())>"Edit"</button> })}
                </div>
            </li>
        }
    };
    view! {
        <Show when=move || editing.get().is_some()>
            <form class="box form" on:submit=save>
                <Field label="Phone travellers call" value=phone ok=valid_mobile wrong="Ten digits, starting 6 to 9" mode="tel" />
                <Field label="City" value=city />
                <Field label="UPI ID travellers pay to" value=upi ok=|s| valid_upi(s.trim()) wrong="Like name@bank" />
                <button class="go">"Save"</button><button type="button" class="plain" on:click=move |_| editing.set(None)>"Close"</button>
            </form>
        </Show>
        <ul class="rows wide-rows">{move || list.get().map(|v| v.into_iter().map(row).collect_view())}</ul>
    }
}

/// "Name, latitude, longitude, minutes", one stop a line.
fn stops(text: &str) -> Option<Vec<Stop>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut p = l.rsplitn(4, ',').map(str::trim);
            let (off, lng, lat, name) = (p.next()?, p.next()?, p.next()?, p.next()?);
            Some(Stop { name: name.into(), lat: lat.parse().ok()?, lng: lng.parse().ok()?, off: off.parse().ok()? })
        })
        .collect()
}
#[component]
fn Routes() -> impl IntoView {
    let ui = expect_context::<Ui>();
    let (routes, again) = ask::<Vec<Route>>(|| "/routes".into());
    let [from, from_name, to, to_name, km, minutes, board, drop] = std::array::from_fn(|_| text());
    let save = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let v = |s: RwSignal<String>| s.get_untracked();
        let (Some(b), Some(d)) = (stops(&v(board)), stops(&v(drop))) else {
            return ui.say("Write each stop as: name, latitude, longitude, minutes.");
        };
        let r = Route {
            id: 0,
            from: v(from),
            from_name: v(from_name),
            to: v(to),
            to_name: v(to_name),
            km: v(km).parse().unwrap_or(0),
            minutes: v(minutes).parse().unwrap_or(0),
            board: b,
            drop: d,
            line: vec![],
        };
        act(ui, "/console/routes".into(), json!(r), "Route added.", again);
    };
    let lines = |label: &'static str, value: RwSignal<String>| {
        view! { <label class="field tall"><span>{label}</span><textarea rows="3" placeholder="Majestic, 12.9772, 77.5713, 0" prop:value=move || value.get() on:input:target=move |e| value.set(e.target().value())></textarea></label> }
    };
    view! {
        <form class="box form" on:submit=save>
            <Field label="From, code" value=from /><Field label="From, city" value=from_name /><Field label="To, code" value=to /><Field label="To, city" value=to_name />
            <Field label="Kilometres" value=km mode="numeric" /><Field label="Minutes on the road" value=minutes mode="numeric" />
            {lines("Boarding points: name, latitude, longitude, minutes after departure", board)}
            {lines("Dropping points: the same, minutes from arrival", drop)}
            <button class="go">"Add route"</button>
        </form>
        <ul class="rows wide-rows">{move || routes.get().map(|v| v.into_iter().map(|r| view! {
            <li class="box"><div class="what"><b>{r.from_name.clone()}" → "{r.to_name.clone()}</b><small>{r.km}" km · "{span(r.minutes as u32)}</small></div>
                <div class="what"><small>{r.board.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")}</small><small>"→ "{r.drop.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")}</small></div></li>
        }).collect_view())}</ul>
    }
}

#[component]
fn Activity() -> impl IntoView {
    let (list, _) = ask::<Vec<Event>>(|| "/console/events".into());
    view! {
        <Empty when=Signal::derive(move || list.with(|l| l.as_ref().is_some_and(|l| l.is_empty())))>"Nothing has happened yet."</Empty>
        <ul class="rows log">{move || list.get().map(|v| v.into_iter().map(|e| view! { <li><small>{moment(e.at)}</small><b>{e.who}</b><span>{e.what}</span></li> }).collect_view())}</ul>
    }
}
