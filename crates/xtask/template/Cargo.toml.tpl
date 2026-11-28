[package]
name = "{{package}}"
description = "{{title}}: a Fanalor game."
version.workspace = true
edition.workspace = true
license.workspace = true
publish = false

# A `cdylib` for the editor to load, play and reload; an `rlib` for the
# binary that ships. No dev-dependencies: the tests then build the engine
# with the features the library is built with, which is what lets
# `tests/plugin.rs` load the library cargo built for the run.
[lib]
crate-type = ["cdylib", "rlib"]

[[bin]]
name = "{{package}}"
path = "src/main.rs"

[dependencies]
fanalor-assets.workspace = true
fanalor-core.workspace = true
fanalor-ecs.workspace = true
fanalor-render.workspace = true
fanalor-scene.workspace = true
log.workspace = true
serde.workspace = true
