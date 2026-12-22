# Moonberth

A bus ticket marketplace in 3D. Compare buses from many travel agencies, step inside, sit in the seat you want
and see the view from it, book, pay the agency by UPI, and follow the bus on a live map.

![Buses from every agency on one route](docs/compare.jpg)

| Your seat | E-ticket | Live map |
| --- | --- | --- |
| ![The view from a seat](docs/seat.jpg) | ![The ticket](docs/ticket.jpg) | ![Buses on the road](docs/live.jpg) |

All Rust: the web app is [Leptos](https://leptos.dev) compiled to WebAssembly with its own small WebGL 2 renderer
(no 3D engine, no model files: every bus is drawn from a table of measurements in `src/mesh.rs`), and the server is [axum](https://github.com/tokio-rs/axum) with SQLite.

## The buses

Drag a bus to turn it around. Agencies pick one of ten 3D models for each bus, and see it in their own colours while they do:
grand tourer, express 12, double-decker, sleeper box, highway classic, electric, midi, panorama, hill runner and aero.
A model only takes the seats that suit it, and a shorter one has fewer rows.

![Picking a model for a bus](docs/models.jpg)

## Who can do what

| Role | Can |
| --- | --- |
| Traveller | Search, book, pay, cancel and rate. Sees the bus on the map, the driver's and the agency's number once a booking is confirmed, until the trip ends |
| Owner | Everything in their agency: staff, UPI ID, buses, trips, bookings, refunds, repairs, activity |
| Manager | Buses, trips, bookings, refunds, repairs |
| Driver | Their own trips: start, share the phone's position, tick passengers aboard, arrive. Can report faults |
| Maintenance | Repairs, and taking a bus off the road |
| Admin | All agencies: approve or suspend them, every booking, bus, person and trip, all travellers' contacts, routes |

All staff see their own agency's running buses on the live map; the admin sees every bus.

## Run it

You need [Rust](https://rustup.rs) and [Trunk](https://trunkrs.dev).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk build --release
cargo run --release -p moonberth-server -- --demo     # http://localhost:8090
```

`--demo` fills an empty database with made-up agencies, people and moving buses, and writes sign-ins for every role
to `data/demo-logins.txt`. Demo agencies accept any 12 digits as a payment. Leave `--demo` out for real use, with a new
database, and make yourself the admin:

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

A driver's phone only shares its position over HTTPS (or on localhost), and only while the page is open with the screen on.

## Payment

Travellers pay the agency directly: a UPI QR code or link with the amount filled in, to the agency's own UPI ID. They type
the 12-digit reference, the agency checks its account and confirms, and the ticket opens. There is no gateway or fee from
Moonberth, and Moonberth never holds the money. The catch is that somebody has to check. For automatic confirmation,
[Hyperswitch](https://github.com/juspay/hyperswitch) is an open-source payment router that could sit behind `paid` in
`server/src/travel.rs`; it still needs a merchant account with a payment provider.

## Check it

```sh
cargo fmt --all --check
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo clippy -p moonberth-server -p moonberth-shared --all-targets -- -D warnings
cargo test --workspace
```

## Where things are

| Path | What it does |
| --- | --- |
| `shared/` | Seat maps, fares, checks and the API's types, used by both sides |
| `server/src/travel.rs` | Search, booking, payment, cancelling, tracking |
| `server/src/console.rs` | What agencies and the admin do |
| `server/src/accounts.rs` | Sign-up, sign-in, sessions |
| `server/src/demo.rs` | The made-up marketplace |
| `server/migrations/`, `server/routes.json` | The database, and the 16 routes it starts with |
| `src/ui.rs` | Showroom, seat map, checkout, payment, ticket |
| `src/pages.rs`, `src/console.rs`, `src/map.rs` | Accounts, trips and tracking; the console; the map |
| `src/scene.rs`, `src/mesh.rs`, `src/gpu.rs`, `src/shaders.rs` | The 3D |

It needs a browser with WebGL 2. Without it, you can still book from the flat seat map.

## Credits

The 3D idea and flow come from the write-up in
[bus-3d-ticket-booking-website-showcase](https://github.com/alagappan567/bus-3d-ticket-booking-website-showcase),
which invites people to build their own version. That repo has no source code; everything here was written from scratch.

Map data © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, under the ODbL: the streets come from
[OpenFreeMap](https://openfreemap.org), stop positions from Nominatim and the road lines in `routes.json` from OSRM.
MapLibre GL JS and PMTiles are in `assets/lib` with their licences.
Fonts: Anton, Instrument Serif, Geist and Geist Mono, under the SIL Open Font License (`assets/fonts/OFL.txt`).
