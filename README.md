# Moonberth

Book an overnight coach in 3D. Swipe between five coaches, step inside, walk the aisle,
sit in the seat you want and see the view from it, then check out and get a boarding pass.

![The Orion coach in the showroom](docs/showroom.jpg)

| Inside the coach | Your seat | E-ticket |
| --- | --- | --- |
| ![Walking the aisle](docs/cabin.jpg) | ![The view from a seat](docs/seat.jpg) | ![The ticket](docs/ticket.jpg) |

Written in Rust and compiled to WebAssembly. There is no 3D engine and there are no model or
texture files: the coaches, cabins and lettering are built in code, and the sky and track are shaders.

**This is a front-end demo.** Seats, fares and payment are simulated, and nothing you type is sent anywhere.

## Run it

You need [Rust](https://rustup.rs) and [Trunk](https://trunkrs.dev).

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk serve                # http://localhost:8090
```

`trunk build --release` writes a static site to `dist/` that any web host can serve.

## Check it

```sh
cargo fmt --check
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test
```

## Where things are

| File | What it does |
| --- | --- |
| `src/data.rs` | Coaches, routes, seat maps, fares, form checks. Change the operator name here, in `src/ui.rs` and in `index.html`. |
| `src/main.rs` | App state and the steps from showroom to ticket |
| `src/ui.rs` | Panels, seat map, checkout and ticket ([Leptos](https://leptos.dev)) |
| `src/scene.rs` | Cameras, coaches, picking, automatic quality |
| `src/mesh.rs` | All the geometry |
| `src/gpu.rs`, `src/shaders.rs` | A small WebGL 2 renderer |

It needs a browser with WebGL 2. Without it, you can still book from the flat seat map.

## Credits

The idea and flow come from the write-up in
[bus-3d-ticket-booking-website-showcase](https://github.com/alagappan567/bus-3d-ticket-booking-website-showcase),
which invites people to build their own version. That repo has no source code; everything here was written from scratch.

Fonts: Anton, Instrument Serif, Geist and Geist Mono, under the SIL Open Font License (`assets/fonts/OFL.txt`).
