# 3. A first game

A game's code is a crate in `games/`: a library the editor loads, plays and
reloads while you edit it, and a binary that ships.

<!-- ci -->
```sh
cargo xtask new-game my-game --title "My Game"
cargo test -p my-game
```

`new-game` writes `games/my-game/`: its `Cargo.toml`, `src/lib.rs`, a
`src/main.rs`, a first scene in `assets/scenes/main.ron`, the engine's
starting assets — among them the options and lobby screens
([chapter 5](05-ui.md#an-options-screen),
[chapter 8](08-networking.md#before-the-match-a-lobby)) — a `build.ron`,
and tests: one loads the library as the editor does, one walks the lobby
screen from host to start. Their passing means the game builds and plays.

## The game

`src/lib.rs` holds one value implementing `fanalor_core::Game`:

```rust
#[derive(Default)]
pub struct MyGame;

impl Game for MyGame {
    fn register(&self, registry: &mut ComponentRegistry) {
        registry.register::<Player>(Player::NAME).with_template();
    }

    fn fixed_update(&mut self, tick: &mut Tick<'_>) {
        let direction = Vec2::new(
            tick.input.action_axis("move_left", "move_right"),
            tick.input.action_axis("move_down", "move_up"),
        );
        for (_, transform) in tick.world.query_mut::<Transform2D>() {
            transform.translation += direction * 3.0 * tick.delta;
        }
    }
}

fanalor_core::export_game!(MyGame);
```

- **`register`** names the game's components, so scenes can hold them and
  the inspector can add and edit them. The name is what a scene file
  stores; write it once, as the type's `NAME` const, so renaming one is a
  single line. A component is any `Serialize +
  Deserialize` struct; state that must survive a reload — a score — lives
  on one.
- **`update`** runs once a frame: read input edges (`pressed()`), update
  text. **`fixed_update`** runs once a physics step: move things, read
  collision events. **`start`** runs once, when play begins.
- **`tick`** is everything a turn may touch: `world` (query, spawn,
  despawn), `input` (actions from `assets/default.input.ron`) and
  `actions` (the map itself, to rebind), `events` (collisions), `audio`,
  `ui` (what was clicked), `tween`/`after`/`every` (tweens and timers),
  `locale` (the language), `saves`, `window` (fullscreen, size, vsync),
  `net` (chapter 8), and scene changes and streamed worlds (chapter 10).

## In the editor

```sh
cargo build -p fanalor-editor -p my-game
cargo run -p fanalor-editor -- --game games/my-game/build.ron scenes/main.ron
```

Press Play: the editor runs your game. Leave it playing, change a number in
`src/lib.rs` and save — the editor rebuilds the crate and swaps the new
code in mid-play, the scene carried across. A build error is shown in the
Game menu, and the last good code keeps running.

The editor and the game must be built together (`-p fanalor-editor -p
my-game`): the editor checks a library was built by the same compiler,
engine and settings before it loads it, and says why when it refuses.

## Run it on its own

```sh
cargo run -p my-game
```

## Coming from 0.4

0.5 adds 3D beside 2D, and a 2D type whose 3D twin arrives is named for its
dimension: `Transform` is `Transform2D`, the scene's `Camera` is `Camera2D`,
`Sprite` is `Sprite2D`, `RigidBody` and `Collider` are `RigidBody2D` and
`Collider2D`, `WorldTransforms` is `WorldTransforms2D`, and the hierarchy's
`world_matrix`, `world_transform`, `set_world_transform` and
`parent_matrix` end in `_2d`. In `fanalor-render`, `Camera2D` is `View2D`,
`Vertex` is `Vertex2D` and `Mesh` is `Mesh2D`. The old names still compile
for 0.5, with a warning naming the new one (except `View2D`'s, which would
clash with the scene's `Camera2D`).

Scene files are version 2: the same file with the components under their
new names. A 0.4 scene, prefab or clip still loads — renamed as it is read,
overrides included — and the editor says in the Console that its next save
writes version 2. To rewrite a whole project at once:

```sh
cargo xtask migrate              # every build.ron's asset root
cargo xtask migrate my/assets    # or a folder
cargo xtask migrate --check      # list what is out of date, change nothing
```

A file is rewritten as an editor save writes it: its leading comments are
kept, any comment inside it is dropped, and `--check` lists a version 2
file written by hand that a save would write differently, too.

Clip properties follow (`Translation2D`, `Rotation2D`, `Scale2D`,
`PointLight2DColor`/`Intensity`/`Radius`); the old names still read.

## Test it

`tests/plugin.rs` plays the scene headless with a key held and checks the
player moved. `fanalor_core::Headless` runs any scene without a window:
step it, press actions, feed it touches and a screen, read the world. The
sample games' `tests/level.rs` show more.
