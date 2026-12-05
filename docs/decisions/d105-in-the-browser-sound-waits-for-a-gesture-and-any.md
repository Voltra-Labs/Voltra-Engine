# In the browser, sound waits for a gesture and any game starts from its pack

The third web stage. The platformer example runs in a browser, is
walked by the keyboard and makes its coin's sound;
`crates/fanalor-player/web/test/play.mjs` checks it on WebGPU and WebGL2.

- **`fanalor_core::when_assets_ready(start)`** is how a game with its own
  `main` starts on both targets: at once natively; on the web after
  `game.pak` beside the page is fetched and mounted at
  `fanalor_assets::pack::PACK_ROOT`. Its error, or the fetch's, is logged and
  shown in the page's `#fanalor-status`. The player's web entry uses it too,
  so the fetch has one implementation. On the web
  `fanalor_assets::default_root()` is the pack's asset folder (`/game/assets`,
  `PACK_ASSETS`) — a pack's layout is fixed, so a game needs no root of its
  own. `cargo xtask pack` packs a game build like a scene build, and the page
  imports `game.js` (`wasm-bindgen --out-name game`) whichever binary it is.
- **Sound starts on the first key, click or touch.** Browsers keep an
  `AudioContext` suspended until the user interacts; only a call made while
  handling that interaction lifts it (Godot's and Unity's web exports wait for
  the same gesture). cpal's `wasm-bindgen` feature gives WebAudio as the
  device; `Output::open`'s `play` is refused quietly there, so `App` calls
  `Audio::resume` (→ `stream.play()`) from the first pressed key, button or
  touch (`app/web.rs`). It waits while there is no device yet: the page
  remembers the gesture, so a stream opened after it starts on its own.
  Natively `resume` is a no-op on a playing stream.
- **The canvas takes the keyboard** when the game starts (`focus_window`):
  a page's keys go to the focused element, and a canvas has none until
  clicked.
- **Gamepads** need nothing of ours: gilrs reads the browser's Gamepad API
  on wasm by itself.
- **Testing the gesture headless.** Headless Chromium ignores the autoplay
  policy (with or without `--autoplay-policy=user-gesture-required`) and
  reports user activation from the first load, so `play.mjs` applies the
  rule itself from an init script — a context made before the first trusted
  key or pointer starts suspended, and `resume` before one waits — and
  watches the samples cpal copies into each `AudioBuffer`. Without
  `Audio::resume` the test fails; with it the context runs and the coin's
  samples are not silent.
