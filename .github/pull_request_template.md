<!--
Title: Conventional Commits, scope = crate without the `fanalor-` prefix,
imperative, ≤ 50 chars. e.g. `feat(render): add bloom to the post chain`.
Delete any section that does not apply rather than leaving it empty.
-->

## Summary

<!-- One or two sentences: what this changes and why. Name the stage if it is one (e.g. "Stage 53: 2D shadows"). -->

## Changes

<!-- What a reviewer needs to know, grouped by crate or concept. Public types, file formats, editor UI. -->

-

## Design

<!--
How it works and why this shape. If an established engine (Unity, Unreal,
Godot, Bevy) solved it, say which and why their shape fits or does not.
Alternatives rejected, in a line each.
-->

- Decision recorded in `docs/decisions/`, with its line in ARCHITECTURE.md's index: <!-- file name, or "n/a" -->

## Compatibility

<!-- Delete if nothing applies. -->

- [ ] Scene / prefab / build files: existing files still load; new fields default and are not written when default
- [ ] Public API changes in a crate other crates use (list them)
- [ ] New dependency, added to root `[workspace.dependencies]` only

## Verification

- [ ] `cargo fmt --all`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace` — <!-- N passing -->
- [ ] GPU tests ran on an adapter, not skipped <!-- which: hardware, lavapipe, DX12/FXC -->
- [ ] Checked in the editor / player window <!-- or say why not -->

<!-- New tests, in a line each: what they pin. Numbers for performance work (before → after, how measured). -->

## Project rules

- [ ] 2D and 3D stay parallel: 2D is never 3D with z = 0, and neither is bent for the other (a shared system is generic over both)
- [ ] No speculative scaffolding: no type, field or crate before the code that uses it
- [ ] Paired names: a component with a twin is `…2D`/`…3D`, a new 3D one always `…3D`; no 2D concept named after an axis it is not (`z`, `depth`, `z_index`)
- [ ] `winit` only in core, `wgpu` only in render, `cpal`/`symphonia` only in audio, `parry3d` only in physics3d, `gltf`/`bevy_mikktspace` only in gltf
- [ ] No `unwrap()` outside tests; logging through `log`
- [ ] One concept per file; any split of an existing file is its own move-only commit
- [ ] Empty, resized and despawned cases handled; no silent failure
- [ ] GPU / UI / audio APIs checked against the vendored source or Context7, lasting findings in `docs/api-notes/<lib>.md`

## Not yet

<!-- What this deliberately leaves for later, so it is not mistaken for an oversight. -->

-

## Screenshots

<!-- For anything visible: before / after. Delete otherwise. -->
