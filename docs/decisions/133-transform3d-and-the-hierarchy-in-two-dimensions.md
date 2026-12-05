# `Transform3D` and the hierarchy in two dimensions; a prefab's placement is either transform (stage 133)

The first 3D component, and every place the 2D transform was the only one
named. The shape is "Conventions of the 3D world" and the prefab part of
"Animation, prefabs and replication over both transforms"; it mirrors the
2D entries "A transform is local, and the composed one is computed per
frame", "The hierarchy is a link on the child" and "An instance follows its
file". This is what was built.

- **`Transform3D { translation: Vec3, rotation: Quat, scale: Vec3 }`**
  (`fanalor_scene::transform3d`): default identity with scale one;
  `matrix() -> Affine3A` (scale, rotate, translate, as 2D); `from_matrix`,
  lossy for shear as 2D's is — the rotation comes back normalised, and a
  matrix collapsed flat comes back unrotated with its axes' lengths as the
  scale instead of NaN (glam's `to_scale_rotation_translation` divides by the
  scale). **Collapsed is relative in 3D** (`Transform3D::is_collapsed`):
  |det| over the product of the axis lengths below `FLATNESS` (10⁻⁶), or an
  axis product `f32` cannot hold. An absolute determinant threshold is one on
  scale³ — a centimetre glTF at 0.01 under a parent at 0.01 would have
  counted as flat, and `set_world_transform_3d` refused under a parent at
  10⁻⁴. 2D keeps picking's absolute 10⁻¹² on the area: it bites below 10⁻⁶ a
  unit per axis, under a pixel at any zoom; `looking_at(target, up)` (forward −Z at the target;
  left as it is when the target is where it stands, any perpendicular taken
  as up when `up` is along the view); `forward()`/`right()`/`up()`;
  `from_euler_degrees`/`euler_degrees`, `(x, y, z)` in Godot's YXZ order
  (`Ry · Rx · Rz`, glam's intrinsic `EulerRot::YXZ`). **Gimbal lock is
  handled explicitly**: read from an `f32` quaternion, cos pitch at ±90° is
  noise of about 10⁻³, so glam's own lock test (`16 · EPSILON` of the type)
  misses it — in `f64` it never fires and yaw and roll come out of `atan2`
  of noise (up to 180° wrong composed back); in `f32` it fires at the lock
  but not just off it (5.6° wrong at a pitch of 89.9999°). `euler_degrees`
  reads in `f64` with a band of its own, `1 − |sin pitch| < EULER_LOCK`
  (10⁻⁶, within about 0.08° of ±90°), where the pitch reads ±90°, the roll
  0 and the turn is folded into the yaw. Measured worst cases, composed
  back, over yaw and roll in 10° steps: 1.3 × 10⁻⁵° at the lock, 0.085° at
  the band's edge, under 0.02° outside it — against `f32`'s 5.6° and
  1.4° at 89.9999° and 89.999°. **Read from a file
  through a repair** (`transform3d/file.rs`, `#[serde(from)]` a mirror
  whose fields default): a quaternion outside glam's `is_normalized`
  tolerance (2 × 10⁻⁴ on the length squared) is normalised, a zero or
  non-finite one is the identity, a non-finite translation or scale is
  reset — warned once per run. Within the tolerance the quaternion is kept
  to the bit, so a file this build wrote reads back exactly. Registered
  with a template; **not replicated** yet (interpolation and interest are
  134, the wire form 156).
- **One composition, two dimensions** (`hierarchy/compose.rs`). A crate-
  private trait `Local` (`Transform2D` → `Mat3`, `Transform3D` →
  `Affine3A`: the identity, the local matrix, `from_matrix`, determinant,
  inverse) and, generic over it, the walk up a chain (`parent_matrix`,
  `world_matrix`, `set_world`) and the memoised pass (`Composed<M>`, the
  dense by-index store the 2D pass had, moved here whole). The
  public names are thin and per dimension: `WorldTransforms2D` (with its
  parallax displacement) and **`WorldTransforms3D`**; `world_matrix_2d`
  and **`world_matrix_3d`**, `parent_matrix_3d`, `world_transform_3d`,
  `set_world_transform_3d`. A chain composes only its own dimension's
  transforms: an ancestor with none, or with the other one, adds no frame.
  The 2D pass is the same code it was, monomorphised for `Mat3` (the
  `batch/sprites/*` suites compose it; not re-measured here). Rejected: a second copy of the
  pass for 3D (the spec's rule — a system both dimensions use is generic
  over both), and a `GlobalTransform` component (the 2D decision's reasons
  stand).
- **`Parent` stays shared; a chain keeps to one dimension**
  (`hierarchy/dimension.rs`, Godot's `Node2D`/`Node3D` trees, kept by rule
  rather than by type). `Dimension::{D2, D3}` is which transform an entity
  carries. `set_parent` refuses `HierarchyError::MixedDimensions` when the
  nearest transform at or above the parent and the nearest at or below the
  child, on every branch, are of different dimensions — an entity with no
  transform passes the rule through, so a bare group under a 2D root takes
  2D children and refuses 3D ones. `can_take_transform` answers the same
  for *adding* a transform, and `HierarchyError::SecondTransform` for one
  that would be the entity's second: `edit::set_component` (the bridge and
  the MCP server) and the inspector's "add to the rest" ask it. A file that
  breaks either rule is **warned about on load and left alone**
  (`dimension::problems`, from `resolve_parents`, free for a world with no
  `Transform3D`; each entity named once, a both-transforms entity's children
  not flagged again; said once per problem per run, keyed by `SceneId`,
  since `resolve_parents` runs per record of an undo): each dimension composes the entity by its own transform,
  as if the other's link were not there. Physics parenting is unchanged
  until stage 148 (`takes_part_in_physics` still names the 2D components).
- **`Placement`** (`prefab/placement.rs`): `AsAuthored | D2(Transform2D) |
  D3(Transform3D)`, `From` either transform and a reference to one, so
  `prefab::spawn(…, &Transform2D::from_translation(at))` and
  `Tick::spawn`/`App::spawn` read as before and a 3D caller passes a
  `&Transform3D`. Every place that named the root `Transform2D` names it
  through `Placement`: `spawn` places a root by its transform of the
  placement's dimension (a root of the other dimension stays where its
  file put it, warned unless the placement is the identity; a placement
  that only moves adds, and one that turns without scaling composes the
  quaternions, so authored values keep their bits); `sync` and `compare`
  never track a root's transform of either dimension (`Placement::NAMES`),
  so a moved 3D root records no override; `apply` keeps the file's root
  transform per dimension the root carries, the root's own at the origin
  where the file has none — and **no longer drops the root's record** when
  neither had a 2D transform (a `continue` in the 0.4 code; a 3D or bare
  root would have vanished from its file); `fragment` zeroes the root's
  translation in either dimension; `variant` and the replication client
  spawn `AsAuthored`, as does `Tick::duplicate`. Unity's prefab root
  placement and Godot's instanced-scene root, for both dimensions at once.
  **An instance whose root's dimension differs from its file's root** (an
  Apply from an instance whose root changed dimension leaves the others so)
  is not synced at all — its parts taking the file's other-dimension
  transforms under a root that keeps its own would mix the two — and is
  named in `SyncReport::other_dimension` and warned about, which the
  editor's Console shows.
- **Editor**: the inspector's `Transform3D` section — position and scale
  as three numbers each (mixed `—` per axis), rotation as Euler degrees
  through `EulerHints` (`euler_hint.rs`): per entity the last eight (angles,
  quaternion) pairs, so a typed 180° stays 180° while the rotation is one it
  made — through undo and redo — and a rotation changed elsewhere (a
  script) is read from the quaternion. An edit writes the **whole**
  quaternion across a multi-selection (a touch on `rotation`): field by
  field it would mix two rotations into neither. The three angles are the
  shared mixed number on that path: `—` while the rotations differ, and a
  number typed and left is written to all even when it is the primary's. The other values written
  per component (a translation or scale axis, a colour channel) are
  independent, so per component is right for them — Unity's
  `m_LocalEulerAnglesHint`, in the editor and not the file. The hierarchy's
  **Create ▸ 3D ▸ Empty** makes a named `Transform3D` at the origin, one
  undo entry. No 3D view yet: the 2D view draws and picks 2D entities only,
  and the toolbar says how many 3D ones the scene holds that it does not
  show.
- **Tests**: `transform3d/tests.rs` (order, axes, YXZ against composed
  quaternions, matrix round trip to 10⁻⁵, collapsed and sheared matrices,
  `looking_at` incl. straight down, a value written and read back byte for
  byte); `transform3d/file.rs` (unit kept to the bit, 0.7s normalised to
  10⁻⁶, zero/NaN/∞ repaired, defaults); `world_transform_3d.rs` (a chain
  rotates the offset then translates: (10, 5, −1) to 10⁻⁵, a group passes
  through, world round trip through a turned parent to 10⁻⁴, a collapsed
  parent refused); `world_transforms_3d.rs` (the pass equals the walk to
  10⁻⁶ over a six-deep turned chain and a fork, a cycle terminates, a 2D
  ancestor adds no frame); `dimension/tests.rs` (mixed links refused both
  ways and through a group, a mixed file and a both-transforms entity
  found and kept, second transforms refused); `prefab/tests/three_d.rs`
  (a 3D placement places the root and turns it, a 2D placement leaves a
  3D root, a moved 3D root records no override and a sync leaves it, Apply
  keeps the file's root transform and writes the child's edit, a fragment
  zeroed at its root, a variant spawning as its base and following its
  edits); `tests/transform3d_scene.rs` (a 3D scene saves to its fixture
  and reads back byte for byte); `edit` refusing a second transform and
  2D under 3D; `euler_hint.rs` (180° round trip, a stale hint re-read, 450°
  kept); the replication client's 3D prefab spawned as authored; a tick
  spawning a 3D prefab where it is told.
- **Not yet**: a 3D view, its camera, picking and gizmos (145–147, built); the
  bridge's `drag` command is 2D only (it refuses an entity with no
  `Transform2D`) — 3D since 147; `Transform3D` is not replicated, interpolated, animated
  or interest-managed (134, 156) — all but the wire form are built in 134;
  physics parenting for 3D (148); dropping a
  3D prefab on the 2D view spawns it as authored, warned, rather than at
  the cursor; the Euler hint is per editor session, not saved; Apply does
  not offer to bring other instances across when a root changes dimension
  (they are reported, not converted).
