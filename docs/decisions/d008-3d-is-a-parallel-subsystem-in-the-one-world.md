# 3D is a parallel subsystem in the one world; names come in pairs

Stage 132+, decided with the user before 0.5 began; the design is the
top-level section "3D: a parallel subsystem (stage 132+)".

- **Shape**: Godot's — separate transforms, cameras, physics engines and
  render passes per dimension; one ECS, asset system, scene and prefab
  format, editor, audio, input, networking, hot reload and UI. Unity's
  templates-as-defaults and paired component names; Bevy's per-camera
  pipeline choice and reversed-Z; Avian's parry-plus-own-solver physics;
  Unreal's ground-plane interest grid.
- **Priorities**, in the user's order: comfort for the game developer,
  then code that is easy to keep developing. Breaking changes that buy
  either are accepted: `Transform` → `Transform2D` (and its siblings) with
  a format version bump, a loader migration and `cargo xtask migrate`.
- **Frame**: shots by priority, 3D before 2D at equal priority; a shot
  over one of the other dimension is a transparent overlay, graded
  unpremultiplied; then the HUD once.
- **Generic from the start**: prefabs (every root-transform user),
  keyframes, interpolation, prediction and interest take either transform
  in the stages `Transform3D` lands in (133–134).
- **Physics 3D**: `parry3d` for collision geometry, the dynamics written
  here on the 2D solver's design; a body is a root whose non-physics
  children follow and whose descendant colliders form its compound;
  `rapier3d` is the recorded fallback behind the same components if the
  stage-148 benchmark gate fails. Fixed-step pose interpolation, opt-in,
  for both dimensions.
- **Lighting**: forward with a per-object list of 8 lights (WebGL2 has no
  storage buffers for clusters); one cascaded directional shadow;
  standard metallic-roughness materials, unlit, and custom WGSL surface
  functions in the same `.material.ron` format as sprite materials.
  Light units: one stored `energy`, shown as unitless (default) or as
  lux/lumens/candela with a camera exposure, manual or automatic.
- **Input**: raw mouse motion, a mouse-axis binding, cursor grab and web
  pointer lock, for mouse look.
- **Not yet**: the "Not in 0.5" list in that section.
