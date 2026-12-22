# Moonberth

**A bus ticket marketplace whose backend is one Rust program.** Many travel agencies sell seats side by side, travellers
pay them directly by UPI, and everyone who should see a bus can follow it on a live map. The 3D buses are what you notice
first. The part worth reading is the server.

![Buses from every agency on one route](docs/compare.jpg)

- [Why it's worth a look](#why-its-worth-a-look)
- [How the backend works](#how-the-backend-works): [a booking](#the-life-of-a-booking), [the last seat](#two-people-one-seat), [payment](#payment-without-a-gateway), [roles](#who-can-do-what), [tracking](#live-tracking), [security](#security), [database](#the-database), [API](#the-api)
- [The front end](#the-front-end)
- [Run it](#run-it)
- [What it doesn't do yet](#what-it-doesnt-do-yet)

## Why it's worth a look

- **A seat can't be sold twice.** The database itself refuses the second sale, even if the app code has a bug.
- **Agencies are paid directly.** The money goes from the traveller to the agency's own UPI ID. Moonberth takes no cut,
  never holds the money and needs no payment gateway.
- **It covers the whole job, not just the sale.** Approving agencies, hiring staff, planning trips, checking payments, refunds,
  boarding, faults and repairs, tracking and ratings all run on the same server and the same data.
- **Agencies are kept apart.** Staff only reach their own agency's data. Another agency's booking looks like it doesn't exist.
- **Contacts and locations are shared only when needed.** Travellers get the driver's number and the bus's position once their
  booking is confirmed, and lose both when the trip ends. Only the latest position is stored, and finishing the trip deletes it.
- **It is cheap to run.** One program and one SQLite file. No Redis, message queue, separate database server or map API key.
- **Prices and seat maps can't drift apart.** The server and the web app compile the same Rust code for seats, fares and checks,
  and the server always works out the price itself.

## How the backend works

```mermaid
flowchart LR
  T[Traveller] --> W
  S[Agency staff] --> W
  A[Admin] --> W
  D[Driver's phone] -- "position, every 5 s at most" --> API
  W["Web app<br/>Rust → WebAssembly"] -- "JSON, session cookie" --> API
  subgraph One program
    API["axum API<br/>43 endpoints"] --> R["Rules<br/>roles, fares, bookings"]
    R --> DB[(SQLite)]
    J["Every 5 s:<br/>release unpaid seats"] --> DB
  end
  SH["shared/<br/>seat maps, fares, checks, types"] -. compiled into .-> W
  SH -. compiled into .-> R
  T -- "UPI, outside Moonberth" --> B[Agency's bank]
```

The server is [axum](https://github.com/tokio-rs/axum) and [sqlx](https://github.com/launchbadge/sqlx) on SQLite. It is about
2,000 lines of Rust plus 400 lines of tests, and also serves the web app and the map file, so there is nothing else to deploy.

### The life of a booking

```mermaid
stateDiagram-v2
  [*] --> held: pick seats
  held --> checking: traveller enters the UPI reference
  held --> expired: 10 minutes pass
  expired --> checking: paid late, seats still free
  expired --> cancelled: paid late, seats gone (full refund owed)
  checking --> confirmed: agency sees the money
  checking --> cancelled: agency can't find it
  held --> cancelled
  confirmed --> cancelled: traveller, agency, or trip called off
  confirmed --> [*]: trip done, rate it
```

Picking seats holds them for 10 minutes. The awkward cases are handled on purpose:

- **Paid just after the hold ran out?** The seats come back if they are still free. If not, the booking closes with a full
  refund owed, so the payment is never lost.
- **The agency cancels the trip?** Every booking on it closes. Everyone who said they paid is owed the full amount, and it
  stays on the agency's *Refunds to send* list until someone marks it sent.
- **Two people act on one booking at once?** Each change only applies if the booking is still in the state they saw.
  Otherwise they are asked to look again.

### Two people, one seat

This index is the whole guarantee ([`0001_marketplace.sql`](server/migrations/0001_marketplace.sql)):

```sql
CREATE UNIQUE INDEX seats_once ON seats (trip_id, label) WHERE live = 1;
```

Each booking is one write transaction. If any of its seats is taken, all of it rolls back and the traveller is told which seat
went. A second index does the same for payments, so one UPI reference can't pay for two bookings.

### Payment without a gateway

| The traveller pays the agency | The agency confirms it |
| --- | --- |
| ![The UPI code and the held seats](docs/pay.jpg) | ![Payments waiting to be checked](docs/payments.jpg) |

The traveller scans a UPI code with the amount filled in, pays the agency's own UPI ID, and types the 12-digit reference. The
agency looks for it in its bank or UPI app and presses *Money arrived*, and the ticket opens by itself.

There is no gateway fee, but somebody has to check each payment. For automatic confirmation,
[Hyperswitch](https://github.com/juspay/hyperswitch) is an open-source payment router that could sit behind `paid` in
[`travel.rs`](server/src/travel.rs). It still needs a merchant account with a payment provider.

### Who can do what

| Role | Can |
| --- | --- |
| Traveller | Search, book, pay, cancel and rate. Follows the bus and sees the driver's and agency's numbers from confirmation until the trip ends |
| Owner | Everything in their agency: staff, UPI ID, buses, trips, bookings, refunds, repairs, activity |
| Manager | Buses, trips, bookings, refunds, repairs |
| Driver | Their own trips: start, share the phone's position, tick passengers aboard, arrive. Can report faults |
| Maintenance | Repairs, and taking a bus off the road |
| Admin | Every agency: approve or suspend it, and see every booking, bus, person, trip and contact. Adds routes |

Agencies and the admin use the same handlers. One function, `scope`, limits staff to their own agency and lets the admin see all,
so there is one place to get it right.

![The admin's overview](docs/overview.jpg)

![Approving and suspending agencies](docs/agencies.jpg)

The server also enforces the rules of running buses:

- A new agency can set everything up, but sells nothing until the admin approves it. Suspending one takes its buses off sale
  and locks its staff out at once.
- A bus or a driver can't be on two trips at the same time.
- A serious fault takes the bus off sale until the repair is closed. A driver can report a fault, but can't pull the bus.
- A bus with trips ahead can't be retired, or changed to a model that would remove booked seats.
- Money decisions, staff changes, trips and repairs are written to an activity log.

![An agency's trips](docs/trips.jpg)

### Live tracking

| The admin sees every bus | A traveller sees theirs | The driver's phone |
| --- | --- | --- |
| ![Every bus on the road](docs/live.jpg) | ![One bus, its road and who to call](docs/track.jpg) | <img src="docs/driver.jpg" alt="The driver's trips and passengers" width="220"> |

The driver starts the trip and their phone sends its position, at most every 5 seconds. Only that trip's driver can send it, and
only while the trip runs. Staff see their own agency's buses. Travellers need a confirmed booking on that bus.

The map is [OpenStreetMap](https://www.openstreetmap.org) data drawn by [MapLibre](https://maplibre.org), with no API key.

### Security

- Passwords are hashed with Argon2. Session tokens are random, and only their SHA-256 is stored.
- The session cookie is `HttpOnly` and `SameSite=Lax`, and sent over HTTPS only when `MOONBERTH_HTTPS=1`.
- Six wrong passwords lock that email for 15 minutes. An unknown email takes as long to answer as a wrong password.
- Changing a password signs out every other device. Switching off a staff account signs it out everywhere.
- Nobody can sign up as an admin. That takes a command on the server itself.
- A strict content security policy, and every query uses bound values.

### The database

```mermaid
erDiagram
  agencies ||--o{ users : employs
  agencies ||--o{ buses : owns
  routes ||--o{ trips : "run on"
  buses ||--o{ trips : makes
  users ||--o{ trips : drives
  trips ||--o{ bookings : has
  users ||--o{ bookings : makes
  bookings ||--|{ seats : holds
  trips ||--o| positions : "is at"
  bookings ||--o| reviews : gets
  buses ||--o{ jobs : needs
  users ||--o{ sessions : "signed in by"
```

There is also an `events` table for the activity log. Statuses, roles and fares are checked by the database as well as the code,
and migrations run when the server starts.

### The API

All JSON under `/api`. Errors come back as `{"error": "…"}` in words the person can act on.

| Who | Endpoints |
| --- | --- |
| Anyone | `GET /routes` · `GET /search?route=&date=` · `GET /trips/{id}` · `GET /me` · `POST /signup` · `/agency-signup` · `/login` · `/logout` |
| Signed in | `POST /password` |
| Travellers | `GET, POST /bookings` · `GET /bookings/{pnr}` · `POST /bookings/{pnr}/paid` · `/cancel` · `/review` · `GET /track/{pnr}` |
| Staff and admin | `/console/…`: `overview` · `live` · `agencies` · `people` · `buses` · `trips` · `bookings` · `seats` · `jobs` · `routes` · `events` |

### Tests

The server tests send real requests through the whole API to a fresh database. They follow an agency from sign-up to a bus
arriving, sell the same seat twice, pay late, reuse a payment, try every role on what it shouldn't touch, and look for one
agency's data from another. All 18 tests in the project run in a few seconds once built.

```sh
cargo fmt --all --check
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo clippy -p moonberth-server -p moonberth-shared --all-targets -- -D warnings
cargo test --workspace
```

## The front end

[Leptos](https://leptos.dev) compiled to WebAssembly, with its own small WebGL 2 renderer. There is no 3D engine and there are no
model files: every bus is drawn from a table of measurements.

| Drag a bus to turn it | Sit in the seat first | Get the ticket |
| --- | --- | --- |
| ![The showroom](docs/showroom.jpg) | ![The view from a seat](docs/seat.jpg) | ![The ticket](docs/ticket.jpg) |

Agencies pick one of ten models for each bus and see it in their own colours. Shorter models have fewer rows, and the server uses
the same seat map, so nobody can book a seat that isn't there.

![Picking a model for a bus](docs/models.jpg)

It needs a browser with WebGL 2. Without it, you can still book from the flat seat map.

## Run it

You need [Rust](https://rustup.rs) and [Trunk](https://trunkrs.dev).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk build --release
cargo run --release -p moonberth-server -- --demo     # http://localhost:8090
```

`--demo` fills an empty database with made-up agencies, people and moving buses, and writes sign-ins for every role
to `data/demo-logins.txt`. Demo agencies accept any 12 digits as a payment. All the pictures here show that demo data.

For real use, leave `--demo` out, start with a new database, and make yourself the admin:

```sh
cargo run --release -p moonberth-server -- add-admin you@example.com "Your Name"
```

It prints a first password once. Agencies sign up at `/agency` and go on sale after the admin approves them.

| Setting | Default | |
| --- | --- | --- |
| `MOONBERTH_ADDR` | `127.0.0.1:8090` | Where to listen |
| `MOONBERTH_DB` | `data/moonberth.db` | The database; back this file up |
| `MOONBERTH_HTTPS` | `0` | Set to `1` behind HTTPS, so sign-in cookies are only sent over it |
| `MOONBERTH_DIST` | `dist` | The built web app |
| `MOONBERTH_MAP` | `maps/india-details.pmtiles` | Optional file of named places, shown when zoomed in. The map works without it |

## What it doesn't do yet

- **Automatic payment checks.** An agency confirms each payment by hand, and sends refunds itself.
- **Emails, texts and password resets.** Nothing is sent, and a forgotten password can't be reset from the site.
- **More than one server.** SQLite and the wrong-password counter live on one machine.
- **Background tracking.** A driver's phone shares its position only over HTTPS, with the page open and the screen on.
- **A real road test.** It has been tried in desktop and emulated phone browsers, not on a real phone with real GPS.

## Where things are

| Path | What it does |
| --- | --- |
| `server/src/travel.rs` | Search, booking, payment, cancelling, tracking |
| `server/src/console.rs` | What agencies and the admin do |
| `server/src/accounts.rs` | Sign-up, sign-in, sessions |
| `server/src/main.rs` | Settings, routing, headers, the 5-second clean-up |
| `server/src/demo.rs`, `server/src/tests.rs` | The made-up marketplace; the tests |
| `server/migrations/`, `server/routes.json` | The database, and the 16 routes it starts with |
| `shared/` | Seat maps, fares, checks and the API's types, used by both sides |
| `src/ui.rs`, `src/pages.rs`, `src/console.rs`, `src/map.rs` | Showroom to ticket; accounts and trips; the console; the map |
| `src/scene.rs`, `src/mesh.rs`, `src/gpu.rs`, `src/shaders.rs` | The 3D |

## Credits

The 3D idea and flow come from the write-up in
[bus-3d-ticket-booking-website-showcase](https://github.com/alagappan567/bus-3d-ticket-booking-website-showcase),
which invites people to build their own version. That repo has no source code; everything here was written from scratch.

Map data © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, under the ODbL: the streets come from
[OpenFreeMap](https://openfreemap.org), stop positions from Nominatim and the road lines in `routes.json` from OSRM.
MapLibre GL JS and PMTiles are in `assets/lib` with their licences.
Fonts: Anton, Instrument Serif, Geist and Geist Mono, under the SIL Open Font License (`assets/fonts/OFL.txt`).
