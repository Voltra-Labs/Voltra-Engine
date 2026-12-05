# Contributing to Fanalor

Thanks for wanting to help. This file is the short version of how work gets
into the tree. The full rules are in [CLAUDE.md](CLAUDE.md) (written for AI
agents, binding on everyone) and [docs/CONVENTIONS.md](docs/CONVENTIONS.md);
the reasons behind the design are in [docs/decisions/](docs/decisions/), indexed in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
Security problems go through [SECURITY.md](SECURITY.md), not a public issue.

## Setup

- Rust 1.97 or newer, stable, from [rustup](https://rustup.rs).
- Windows: the MSVC Build Tools. Linux: a C compiler, Vulkan drivers, and
  `sudo apt-get install -y libasound2-dev libudev-dev pkg-config` (or your
  distribution's equivalent). macOS needs nothing more.
- For web builds: `rustup target add wasm32-unknown-unknown` and the
  `wasm-bindgen` CLI at the version `Cargo.lock` pins
  ([guide chapter 1](docs/guide/01-install.md#for-web-builds)).

```sh
git clone https://github.com/Fanalor-Labs/Fanalor-Engine.git
cd Fanalor-Engine
cargo build --workspace
cargo run -p fanalor-editor
```

The editor and the player run an event loop until their window closes. When
you script them, start them in the background and read the log.

## The checks

Before you push:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

While you work, scope tests and clippy to the crates you changed
(`cargo test -p fanalor-scene`). Run the full workspace before you open the
pull request, and whenever you touch something other crates use.

CI also runs these, and they are worth running locally when your change is
near them:

| What | Command |
| --- | --- |
| The guide's checked blocks | `cargo xtask guide` |
| Benchmarks against `main` | see [Performance](docs/CONVENTIONS.md#performance) |
| The player for the browser | `cargo clippy -p fanalor-player --target wasm32-unknown-unknown -- -D warnings` |
| The site's links and tags | `python3 website/check.py website` |
| A game made from the template | `cargo xtask new-game ci-game && cargo test -p ci-game` (delete `games/ci-game` after) |

`cargo xtask guide` runs every shell block in `docs/guide/` that sits under a
`<!-- ci -->` line, in file order, each in one `bash -e`. It makes a game
crate (`games/my-game`) and a web build, so it needs the wasm target and
`wasm-bindgen` installed. If you add or change a checked block, run it.

The GPU tests skip themselves when there is no adapter. CI has none, so say
in the pull request whether yours ran on one.

## Hard rules

These are summarised from [CLAUDE.md](CLAUDE.md). A pull request that breaks
one is sent back.

- **2D and 3D are parallel subsystems.** 2D is never 3D with z = 0: the 2D
  pass has no depth buffer and `Transform2D` is a `Vec2` and an angle. A
  system both use is generic over both, never a 2D type widened to hold the
  3D one. No 2D concept is named after an axis it is not (`sort_order`, not
  `z_index`).
- **No speculative scaffolding.** A type, field or crate lands with the code
  that uses it: no depth attachment "for later", no unused axis.
- **Paired names.** A component whose other-dimension twin exists ends in
  `2D`/`3D` on both sides (`Collider2D`/`Collider3D`); a new 3D component
  always ends in `3D`; shared ones have no suffix (`AudioSource`).
- **Crate boundaries.** Only `fanalor-core` depends on `winit`, only
  `fanalor-render` on `wgpu`, only `fanalor-audio` on `cpal` and
  `symphonia`, only `fanalor-physics3d` on `parry3d`, only `fanalor-gltf` on
  `gltf` and `bevy_mikktspace`. Everything else uses their re-exports.
- **No ECS, scene-graph or engine-framework crates.** Leaf libraries (math,
  serde, physics, `egui`) are fine.
- **All dependency versions live in the root `[workspace.dependencies]`.**
  Members write `dep.workspace = true`.
- **No `src/` at the workspace root**, and no empty crates for planned work.
- **No `unwrap()` outside tests.** Use `expect("why this cannot fail")` when
  the invariant is real. Log through `log`, never `println!`.
- **Every public item has a doc comment.** Library crates set
  `#![warn(missing_docs)]`, so clippy fails on a missing one.
- **One concept per file.** Split a module around 300 lines or at a second
  concept, as `foo.rs` + `foo/`. Do the split in its own move-only commit.
- **Robust by default.** Handle empty, resized and despawned cases; no silent
  failure; no hardcoded value the engine will need as a parameter.
- **Verify GPU, UI and audio APIs.** `wgpu` 30, `winit` 0.30, `egui` 0.35,
  `cpal` 0.18 and `symphonia` 0.6 differ from most tutorials. Read the
  vendored source or current docs, and record lasting findings in
  `docs/api-notes/<lib>.md`.

When a design question has been solved by Unity, Unreal, Godot or Bevy, look
there first, and say in the pull request why their shape fits or does not.
A lasting decision is a new file in `docs/decisions/` with its line in
ARCHITECTURE.md's index.

## Branches and commits

Branch off `main`; never commit to it directly.

| Kind | Branch |
| --- | --- |
| New feature | `feature/<topic>` |
| Bug fix | `fix/<topic>` |
| Restructure, no behaviour change | `refactor/<topic>` |
| Documentation | `docs/<topic>` |

Commits follow [Conventional Commits](https://www.conventionalcommits.org/).
The scope is the crate without its `fanalor-` prefix (`render`, `core`,
`editor`), or `docs`, `website`, a game's name. The subject is imperative,
has no trailing period, and is 50 characters or fewer:

```
feat(render): add bloom to the post chain
fix(core): skip redraw while the window is minimised
docs(guide): add a chapter on lights
```

Add a body when the diff does not explain why. Mark a breaking change with
`!` (`refactor!: rename the project to Fanalor`).

## Pull requests

1. Open the pull request against `main`. Its title is a Conventional Commit
   subject.
2. Fill in [the template](.github/pull_request_template.md): summary, design,
   compatibility, verification, the project-rule checklist, and what is
   deliberately left for later. Delete sections that do not apply.
3. CI must be green: rustfmt, clippy and tests on Linux and Windows, the
   wasm32 lints, the web player in Chromium, the guide, the editor driven
   through its bridge, a generated game, the benchmark regression check, and
   the site's link check.
4. A change to a file format (scene, prefab, build manifest) keeps old files
   loading. A user-visible change gets a line in [CHANGELOG.md](CHANGELOG.md)
   under Unreleased.

## Reporting bugs and asking for features

Use the issue templates. For a bug, give the commit, the platform and GPU,
the command you ran, and the log (`RUST_LOG=debug` helps). The smallest
scene that shows it is the most useful thing you can attach.
