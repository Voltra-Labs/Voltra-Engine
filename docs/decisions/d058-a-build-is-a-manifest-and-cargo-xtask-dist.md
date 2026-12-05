# A build is a manifest, and `cargo xtask dist` packages it

Stage 29. The project settings file stages 19 and 21 turned down, admitted
now because it describes *a build*, not an editor (Godot's export preset,
Unity's build settings).

- **`build.ron`** — `version`, `name`, `scene` (an `AssetPath`, relative to
  the asset root), `window`, `assets` (relative to the manifest, never
  absolute, so a build folder can move). Parsed in `fanalor_player::manifest`,
  the player's one library module, because the player and `xtask` both read
  it: one parser, not two. Checked before use: version, a name that survives
  as a file name, a scene that cannot climb out of the root, a window with a
  size.
- **The player** runs the manifest beside its executable when started with
  no scene — a double-click runs the game. `--manifest FILE` names another;
  a scene on the command line without it is a plain run as before. The
  command line wins field by field.
- **`cargo xtask dist`** (`crates/xtask`, the slot ARCHITECTURE held; alias in
  `.cargo/config.toml`) builds the player in release with `windowed`, copies
  it as `<name>.exe`, copies the asset tree loose (no hidden files, no
  `*.tmp`; no pruning — that needs a dependency graph), and writes the
  shipped manifest with `assets: "assets"` into `dist/<name>/`. A bad manifest
  or missing start scene fails *before* the three-minute release build. The
  output folder is only emptied if it is empty or holds a `build.ron` — a
  mistyped `--out` cannot delete someone's documents.
- **`windowed`** (a player feature only `dist` turns on): no console window
  on Windows, and the log goes to `log.txt` beside the executable, so a build
  that fails on a double-click says why somewhere findable. `cargo run -p
  fanalor-player` is unchanged.
- **Scene-only games**, until stage 36 added `game:` for a game's own
  binary. Windows first; Linux and macOS take the same task with no suffix and
  are untested.
