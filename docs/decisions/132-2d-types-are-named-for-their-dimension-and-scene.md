# 2D types are named for their dimension, and scene files are version 2 (stage 132)

The first 0.5 stage: no 3D yet, only the names that leave room for it and
the format change that carries existing files across. The shape is the
"Naming" and "The migration" parts of "3D: a parallel subsystem"; this is
what was built and where it differs.

- **One spelling per registered name.** Every component type the engine
  registers has `pub const NAME` (the sample games' and the `new-game`
  template's do too), and the registry, the prefab compare/apply/fragment/
  adopt code, `format/texture_paths.rs`, the inspector, the MCP server and
  the replication client's stash name components through it.
  `tests/registered_names.rs` scans every crate's and game's `src/`,
  `examples/`, `benches/` and the template (test modules aside) for a
  registered name quoted — or quoted inside a string, `\"Sprite2D\"` —
  outside its const, a game's own `NAME`s held to that game's code; the few
  that are not the component — a new text's content, the editor's default
  entity names, the lobby's "Name" field — are listed in the test with why.
  The migration table (`RENAMES`, and only it) is the one other place,
  on purpose: it is history.
- **The renames** ("Naming" in 3d-overview.md, the table): `Transform2D`,
  `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D`, `WorldTransforms2D`,
  `world_matrix_2d`/`world_transform_2d`/`set_world_transform_2d`/
  `parent_matrix_2d`; in `fanalor-render` `View2D`, `Vertex2D`, `Mesh2D`;
  clip properties `Translation2D`/`Rotation2D`/`Scale2D` and
  `PointLight2DColor`/`Intensity`/`Radius` with `#[serde(alias)]` for the
  old names. Done by a token-aware rename (code, backticked doc mentions
  and doc links; never strings, never another enum's variant —
  `CasterShape::Sprite`, `SceneDraw::Mesh` and egui's `Mesh`/`Vertex` keep
  theirs), in commits of their own. The 0.4 names are `#[deprecated]`
  aliases for 0.5 only — types in `fanalor_scene::renamed`, re-exported at
  the crate root, the hierarchy functions as thin wrappers — and
  `fanalor_render::{Vertex, Mesh}`, each also on the module path 0.4 code
  wrote (`fanalor_scene::transform::Transform`, `sprite::Sprite`,
  `camera::Camera`, `body::RigidBody`, `collider::Collider`,
  `hierarchy::WorldTransforms`, `hierarchy::world_transform::*`,
  `fanalor_render::mesh::{Mesh, Vertex}`; pinned by `tests/renamed.rs`), all
  noting their removal in 0.6; `Camera2D` in `fanalor-render` has none.
  Enum variants named after a component (`CasterShape::Sprite`) and the
  editor's default entity names ("Sprite", "Camera") are not component
  names and did not change.
- **`format/migrate.rs`**: `VERSION = 2`, `OLDEST = 1`, and `RENAMES:
  &[(u32, &[(&str, &str)])]`, one row per version. `upgrade` renames each
  record's keys and each `PrefabPart::overridden` — the one place a
  component name is a value; a variant's overrides are parts too, and a
  clip's track `target` is an entity path, not a component — then bumps
  the version, step by step. A version outside `OLDEST..=VERSION` is
  `UnsupportedVersion` (0 included: no release wrote it). An old file
  holding a key or an override that equals a step's *target* — no engine
  component of that version had the name, so it is a game's own that took
  it first — is refused, naming the entity and saying to rename the
  component, rather than read as the engine's or one of two dropped. A
  part whose overrides name nothing renamed keeps its text.
- **A name registered twice is refused.** `ComponentRegistry::register`
  keeps the first type under a name; a second is not registered, is
  logged as an error naming both Rust types, and is listed by
  `ComponentRegistry::refused` (the call still returns a builder, writing
  into a discarded entry, so a game's chain of `with_template()` compiles
  either way). Before, both were kept and every lookup found the first.
- **Replication wire version 4.** `Control::Schema` sends registered
  names; with `Transform` now `Transform2D` a 0.4 peer would connect and
  match none of a 0.5 server's transforms, so the version is bumped and the
  handshake refuses it (`REPLICATION_WIRE_VERSION`'s doc: a change of
  registered names is a wire change).
  `format::parse` (read + upgrade) is the only way the tree turns text into
  a `SceneFile`: `load`, the prefab store, `StagedScene::read`, the MCP
  server's `scene_read` and asset check, and the editor's clipboard (a
  copy from an older editor); `from_scene_file`, `Prefab::new` and
  `StagedScene::new` upgrade whatever they are handed, so a `SceneFile`
  built in memory at version 1 works too.
- **The editor** opens through `load_versioned` and, for a version 1 file,
  logs once to the Console (Info) that its next save writes version 2; the
  document is not marked dirty.
- **`cargo xtask migrate [FOLDER]... [--check]`** (`crates/xtask/src/migrate.rs`):
  with no folder, the asset root of every `build.ron`/`*.build.ron` at the
  root and each game's. A file is a scene or prefab when its name is a
  scene's (`watch::is_scene`) and it has `version` and `entities` (so a
  theme or a material is skipped, and a broken scene is an error); a clip
  by `.anim.ron`. A scene is loaded into a world and saved
  (`to_scene_file` → `format::to_text`), a clip read and written with the
  clip store's `ron_store::to_text` — what an editor save writes. Two
  differences, both deliberate: the file's leading comment block is kept
  (the shipped samples explain themselves there, and a rewrite must not
  delete that), and a component the engine does not register — a game's —
  is written back as the file had it, since xtask does not link the game.
  "Out of date" is any difference from that save — an older version, or a
  version 2 file not in the editor's canonical form (hand-trimmed fields,
  keys out of order); a rewrite keeps the leading comments and drops any
  other. Line endings: compared as LF (the writer's), written back in the
  file's own — a CRLF checkout (Git for Windows' `core.autocrlf`) is not
  out of date, and a mixed file comes out in the ending most of its lines
  had; `.gitattributes` keeps `*.ron` and `*.ron.tpl` LF on every
  checkout. The new-game template's scene is in canonical form, and a game
  just made passes `--check` (`new_game.rs` tests).
  `--check` prints each out-of-date file and fails; CI runs it. It also
  fails on a component key that is an old name in `format::migrate::RENAMES`
  (and not registered) in a file newer than that rename (`migrate/stale.rs`):
  a load keeps it unread, and the round trip cannot see it. A prefab part's
  `overridden` names are not checked. Ran over
  `assets/` and `games/` in a commit of its own: every scene, prefab and
  clip is version 2 / new names, comments kept.
- **Tests**: `format/migrate/tests.rs` (renames reach registered names, a
  row per version, unknown components and untouched overrides survive,
  v0/v3 refused, both names refused); `tests/format_v1.rs` over
  `tests/fixtures/v1` and its `v2` twin (a scene with every renamed
  component, instances of a prefab and its variant overriding them, a clip
  with every old property): each v1 file loads into the world its twin
  does, saves byte-identical to it, syncs its instances with the old
  prefabs as with the new, staged-loads, and a v3 copy is refused;
  `tests/shipped_files.rs`: every shipped scene and prefab is current on
  disk, every key and override names something registered (the engine or
  a game's `NAME`), and a load-and-save loses no component; every shipped
  clip keeps every track and key. xtask's `migrate/tests.rs`: `--check`
  fails on the v1 fixtures and passes after a migration, whose output is
  the v2 twins byte for byte. Replication of `Transform2D` round-trips in
  `fanalor-core/tests/replication.rs` under the new name.
- **Why Godot's names**: its users can guess ours, and its two-tree split
  is the shape 0.5 takes; Unity's `Rigidbody`/`Rigidbody2D` leaves the
  unsuffixed name to 3D, which would have made every 0.4 file's
  `RigidBody` silently mean a different component. Bevy's one `Transform`
  is the shape rejected in "When 3D arrives".
- **The editor's `t:` search** takes a registered name, or — when no
  component is called exactly that — the name without its `2D`/`3D`
  suffix: `t:sprite` finds every `Sprite2D` (and, once it exists, every
  `Sprite3D`), so a habit from 0.4 still works and "every sprite" stays one
  term; a part of a name (`t:Sprit`) is still no type.
- **Not yet**: a game's own component renamed has no migration hook (the table is the
  engine's; a game renaming one edits its files); the bridge and MCP take
  only the new names in tool arguments (a v1 file is read in new names);
  `migrate` cannot normalise a game's components without linking the game.
