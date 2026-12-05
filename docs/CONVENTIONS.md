# Conventions

Baseline is [RFC 430](https://rust-lang.github.io/rfcs/0430-finalizing-naming-conventions.html)
and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html).
This document only records what those leave open or where we are stricter.

## Casing

| Item | Case | Example |
| --- | --- | --- |
| Crate / package | `kebab-case` | `fanalor-render` |
| Directory under `crates/` | same string as the package | `crates/fanalor-render/` |
| Module / file | `snake_case` | `gpu_context.rs` |
| Type, trait, enum variant | `UpperCamelCase` | `GpuContext`, `LoadOp` |
| Function, method, field, variable | `snake_case` | `request_redraw` |
| Constant, static | `SCREAMING_SNAKE_CASE` | `MAX_FRAMES_IN_FLIGHT` |
| Shader file | `snake_case.wgsl` | `flat_color.wgsl` |

Acronyms count as one word: `GpuContext`, not `GPUContext`; `Uuid`, not `UUID`.

**Dimension suffixes.** A type of one dimension whose twin in the other exists
(or lands in the same release) carries `2D` / `3D`, uppercase `D`, on both
sides: `Transform2D`/`Transform3D`, `PointLight2D`/`PointLight3D`, `View2D`.
A new 3D component carries `3D` whether or not it has a twin
(`MeshInstance3D`); a 2D one without a twin keeps its plain name (`Tilemap`);
a shared one has no suffix (`AudioSource`). Functions follow their types in
`snake_case`: `world_matrix_2d`. A registered component's file name is its
type's `NAME` const (`Transform2D::NAME`), and code never spells the string.
The full rules are "Naming" in [decisions/3d-overview.md](decisions/3d-overview.md).

**The kebab/snake trap:** the package `fanalor-render` is imported as
`fanalor_render`. Cargo does that translation for you — never rename the package
to match the import.

Crate names never carry a `-rs` or `rust-` affix.

## Folder rules

- The workspace root is a **virtual manifest**: no `src/` at the top level, ever.
- Every crate lives at `crates/<name>/` and keeps its own `src/`, even when it
  holds a single file.
- Directory name and package name are identical strings, so a rename is one
  `git mv` plus one `Cargo.toml` line.
- `assets/` at the repo root is for runtime data (shaders, textures, scenes).
  Never put assets inside a crate's `src/`.
- `docs/` holds prose. Code comments explain *why*; docs explain *shape*.

## Module layout inside a crate

`lib.rs` declares modules and re-exports the public surface. It contains no
logic:

```rust
//! One-line crate purpose.

pub mod context;
pub mod renderer;

pub use context::GpuContext;
pub use renderer::Renderer;
```

Split a module into a directory only once it exceeds roughly 300 lines or grows
a second concept. Prefer `foo.rs` + `foo/` over `foo/mod.rs`.

One concept per file. `context.rs` owns the device and swapchain; `renderer.rs`
owns the frame. If a file needs "and" to describe it, split it.

## Dependencies

All third-party versions live in the root `[workspace.dependencies]`. Member
crates write:

```toml
[dependencies]
wgpu.workspace = true
```

Never pin a version inside a member crate — that is how a workspace ends up
compiling two copies of `wgpu`.

A crate that wraps a third-party API re-exports it (`pub use wgpu;`) so
downstream crates do not declare it themselves.

## Errors and logging

- Library crates return `Result` with their own error enum. Panicking is
  acceptable only for genuinely unrecoverable startup failures (no GPU adapter),
  and the message must say what failed.
- No `unwrap()` in committed code outside tests. `expect("why this cannot fail")`
  is fine when the invariant is real.
- Log through the `log` crate, never `println!`. Target names come free from the
  module path, so `RUST_LOG=fanalor_render=debug` just works.

## Comments

Comment the non-obvious: why a branch exists, why an API is used oddly, what
invariant holds. Do not narrate what the code already says.

```rust
// Android and iOS resume more than once; only the first pass builds.
if self.window.is_some() {
    return;
}
```

Public items get `///` doc comments. Crates and modules get `//!` headers.

## Tests

- Unit tests live in the file they test, in `#[cfg(test)] mod tests`.
- Integration tests live in `crates/<name>/tests/`.
- Anything requiring a GPU device is gated so CI without an adapter still passes.

## Git

- Branch names: `feature/<topic>`, `fix/<topic>`, `refactor/<topic>`,
  `docs/<topic>`.
- [Conventional Commits](https://www.conventionalcommits.org/) with a scope
  matching the crate, minus the `fanalor-` prefix:

```
feat(render): add render pipeline and WGSL shader loading
fix(core): skip redraw while the window is minimised
docs(architecture): record wgpu 30 API differences
```

- Subject in imperative mood, no trailing period, 50 characters or fewer. Body
  only when the *why* is not obvious from the diff.

## Before every commit

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

`cargo clippy` must be warning-free. A warning that is genuinely wrong gets an
`#[allow(...)]` with a comment explaining why — never a blanket allow at crate
level.

## Performance

The engine's hot paths — the sprite batch, tilemap meshing, physics steps,
UI and text layout, scene parsing, a headless frame — are timed by
`crates/fanalor-bench`, and CI's `bench` job fails a PR that makes one
slower than its threshold (each benchmark's own, measured from the
runners' noise; `docs/decisions/d150-benchmarks-are-an-in-house-harness-compared-base.md`, stage 107). To check a change
before it gets there, time the base, then the change, on the same machine:

```sh
git switch main
cargo xtask bench --runs 3 --save target/bench/base.json
git switch my-branch
cargo xtask bench --runs 3 --compare target/bench/base.json
```

`--runs 3` keeps each benchmark's best of three runs — a busy machine only
ever adds time — and `--compare` fails when one regressed. `--filter
batch/` runs only the benchmarks whose name holds the text, `--threshold
10` compares every benchmark at 10 % instead of its own, and `--quick` only
checks that the suite runs. Reports from two machines, or from a debug
build, are refused rather than compared. The suite builds in release, so
the first run takes a while.

A new hot path gets a benchmark in `crates/fanalor-bench/src/suite/` that
builds its own input in code (not from a scene file someone may edit), so
its number moves only when the code it times does.

