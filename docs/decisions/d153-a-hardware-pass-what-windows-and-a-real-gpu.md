# A hardware pass: what Windows and a real GPU found

Stage 131a. Every stage before it was built and checked on a Linux VM with no
GPU — lavapipe for pictures, Xvfb for windows, no audio device. This pass
ran everything on Windows 11 with an RTX 4060 Ti (Vulkan, driver 621.24):
the workspace tests (2587), every `#[ignore]`d editor test through the
bridge, hot reload end to end, the player, the editor and the four samples
in windows, the arena hosted, joined and served dedicated, `dist` native
and web, the web tests in a desktop Chrome on SwiftShader and on the GPU's
own WebGPU, `xtask guide`, clippy and the benchmarks. What it found, each
fixed with a test that fails without the fix:

- **Opening devices from two threads could deadlock.** With every backend
  enabled, `wgpu::Instance::new` brings up the Vulkan and the GL drivers;
  NVIDIA's deadlock when two threads do it at once (`WGPU_BACKEND=vulkan,gl`
  alone hung 8 runs in 12). Instance, adapter and device are created under
  one process-wide lock, `fanalor_render::device_open::opening`, which
  `fanalor-testkit` takes too. Pinned by `tests/headless_concurrent.rs`
  (eight threads, a deadline instead of a hang).
- **`Game::start` ran on an empty world in a game's own binary.**
  `App::load_scene` replaced the world at the end of the first frame, so
  the platformer's start found no Walker and counted no coins — fine in the
  editor, which plays an open scene. The starting scene now opens at the
  top of the frame, before the tick, as Unity loads it before `Start` and
  Godot before `_ready`. Pinned by `the_starting_scene_is_in_before_the_first_tick`.
- **The hierarchy was quadratic.** `children_of` scans every `Parent`
  link; the editor's panel and `descendants` asked it once per entity, so a
  parent of 100k children took 7 s a frame to draw (and deleting it would
  have hung). `hierarchy::ChildIndex` reads the links once per walk; the
  replication client's stash (0.4's interest management, written in
  parallel) walks a tree going out of interest the same way.
- **RON was written with CRLF on Windows** (`PrettyConfig::default()`'s
  `new_line`), so a file saved there differed from the same file saved
  elsewhere. Every writer starts from `fanalor_assets::pretty_ron()`.
- **Seven toolbar and inspector icons were empty boxes**: glyphs none of
  egui's built-in fonts hold, never seen because the bridge's screenshot is
  the viewport only. They live in `fanalor-editor/src/icons.rs`, checked
  against the fonts' character maps.
- **The web page logged a 404 in every desktop browser** (no icon declared,
  so `/favicon.ico` was asked for; CI's headless shell never asks). It
  declares an empty one.
- **`cargo xtask guide` ran WSL's bash**: `Command::new("bash")` searches
  System32 before `PATH` on Windows. The first `bash.exe` on `PATH` outside
  Windows' own folders is used.
- A loading-budget test slept 1 ms against a 5 ms budget; Windows sleeps a
  15.6 ms timer tick. Its margins are now 50 and 60 ms.

**100k sprites in a window.** The 100k unit sprites of stage 108, all in
view, in the release editor through `editor_profile`: the scene pass takes
**0.19 ms on the GPU** and the frame's own drawing **13 ms on the CPU**
(batch and upload). The engine draws 100k sprites at 60 fps on this
machine, CPU-bound with the GPU idle; `batch/sprites/100k` stays the budget
that is not met. The editor itself does not: its hierarchy lays out every
row each frame, 190 ms for 100k — the panel needs virtual rows.

**The benchmarks on Windows** (release, the same machine): `frame/headless`
0.66 ms (2.3 ms on lavapipe); everything else within 10 % of the Linux
column except what allocates — `tilemap/mesh` 2.7 ms, `labels-100` 1.1 ms,
`parse/250` 5.1 ms, `parse/500` 10.8 ms, each 1.3–1.8 × the Linux run and
just over its budget. The budgets are judged on CI's Linux runner, so CI
stays green; Windows' system allocator is the likely difference, unmeasured.

**Left as they are, noted:** the Vulkan loader's warnings came from a
third-party overlay's layer on this machine, not from the engine; a game
binary and its `cdylib` share a `.pdb` name on Windows (cargo #6313: the
second link overwrites the first's debug symbols), and MSVC's localized
"creating library" line trips rustc's `linker_messages` lint as a warning;
every sample game logs a warning that it has no `locale/en.ron`.
