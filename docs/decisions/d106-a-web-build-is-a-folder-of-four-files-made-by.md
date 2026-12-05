# A web build is a folder of four files, made by `cargo xtask dist --web`

The last web stage; how to use it is [WEB.md](../WEB.md).

- **`dist --web`** builds the manifest's target — the player without
  `windowed`, or the game's own binary or example — for
  `wasm32-unknown-unknown` in release, runs `wasm-bindgen --target web
  --out-name game`, writes `index.html` (the player's
  `web/index.html`, titled after the game) and packs the manifest and assets
  (`pack.rs`) into `dist/<name>-web/`. The pack is the folder's mark, as
  `build.ron` is a native build's: `prepare_build_dir` empties nothing else.
  Godot's web export and Unity's WebGL build ship the same three things — a
  page, the wasm with its loader, the game's data.
- **The CLI is checked, not installed.** `wasm-bindgen`'s CLI must equal the
  crate's version in `Cargo.lock`; xtask reads both before the long build and
  names the `cargo install` line when they differ. Installing it from xtask
  would put a minutes-long compile behind a typo'd flag, and CI installs a
  prebuilt one (`taiki-e/install-action`).
- **No wasm-opt, no size profile.** The release wasm is about 13 MB, 4 MB
  gzipped, which hosts compress on the fly. Shrinking it (`opt-level = "z"`,
  LTO, `wasm-opt`) would change the native release too or add a tool; it waits
  for a game that needs a smaller download.
- **No threads**, so no `COOP`/`COEP` headers: any static host serves it.
  Threads on the web wait for a game that needs them.
- The web tests build through `dist --web`, so CI runs the command a person
  ships with; a `python3 -m http.server` of the folder runs the game.
