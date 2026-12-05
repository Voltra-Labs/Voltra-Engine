# A model is a prefab its file generates, its records named by node paths (stage 144)

"Models: glTF", built for the scene half. It mirrors the 2D decisions
*A prefab is a scene file, and an instance forgets it* and *An instance
follows its file, but for what it overrides*: a model is one more way to
read a prefab file, and everything stage 64 built — spawn, sync,
overrides, revert — runs on it unchanged.

- **The store reads a model as a prefab.** `Prefabs::read` sends a
  `.gltf`/`.glb` to `fanalor_scene::model::scene_file` instead of the RON
  parser: the model's root (named after the file, at the identity — it
  is an instance's placement, which a sync never touches), its one
  child the **import record** (`Import`, holding the import scale —
  Godot's import root), then under it one record per node with `Name`,
  `Transform3D` (the file's TRS),
  `MeshInstance3D` for its mesh's first primitive (each further
  primitive a child record at the identity, `#Primitive{p}` under it),
  its `KHR_lights_punctual` light (lux and candela over K = 1.2 · 2¹⁵,
  a spot's cone in degrees, its range times the import scale, no range
  the engine's 5 m, warned once a model — a range derived from the
  intensity would hang on the exposure) and its camera (degrees, planes
  and size times the import scale, a value `Projection3D::problem`
  rejects replaced by its default and warned once; **inactive**, so a
  placed model never takes the scene's view; the file's aspect ratio is
  not kept). Each value is written
  through the registry, so a sync compares exactly. Mesh instances name
  143's sub-asset paths, so the parts load on demand as before.
- **The tree is read without the buffers.** `fanalor_gltf::outline`
  runs the same front half as `parse` — size, GLB header, JSON cap,
  required extensions, validation, count caps, the forest check — and
  stops: no buffer fetched, no accessor read, no tangent made. Natively
  only JSON is read: a `.glb`'s header and then its JSON chunk
  (`glb_json_range`, `fs::read_range`), never its binary chunk, at most
  `json_bytes` (review S2: a 1 GB model cost a 1 GB read to place). A model
  instanced a hundred times is outlined once (the store caches it) and
  its vertices read once (by `Models`, when a part is first drawn). A
  file the outline accepts but `parse` refuses (a missing `.bin`) spawns
  its tree with magenta parts, warned once, as a scene naming a refused
  model's parts already did; a file the outline refuses spawns nothing,
  logged, as any prefab that will not read.
- **Record ids are node paths.** Names from the root, escaped (`/`, `[`,
  `]`, `#`, `%` percent-encoded), an index only between siblings sharing
  a name (`Wheel[0]`, `Wheel[1]`), `Node` for an unnamed **or empty**
  node; the id a UUID v8 of an FNV-1a/SplitMix hash **of the parent's id
  and the segment** (`child_id`), built a segment at a time, so no path
  string is written and a deep tree of long names costs each node its
  own name once (review B2: whole-path strings made 4000 nested
  1000-byte names take 20 s; now 0.3 s for that and 20 000 siblings).
  No segment is empty and the root's id is no segment's (review B1: an
  empty name escaped to the root's path, shared its id and renamed the
  root on a sync); a scene file whose records still share an id — only
  a 128-bit collision can — is refused. The parser caps a tree's depth
  (`Limits::node_depth`, 512) and a node's name (`node_name_bytes`,
  1024), refused with the reason. The id is pinned by a test: a change
  would orphan every saved override. **An index is a place**: a
  same-named sibling inserted before others, or two swapped, moves the
  later ones' indices, and an override stays on whichever node is now
  at its index — the file says nothing else that survives a re-export,
  and Unity and Godot key by name path alike. **Names compare byte for
  byte**, not Unicode-normalized: art tools write NFC and a re-export
  writes what it wrote, so normalizing would only merge names the file
  keeps apart. A re-export that keeps the
  tree keeps every id, so every override; a renamed node is a new
  record, and the part of the old one is despawned with what it
  overrode **reported**: `SyncReport::lost` (`LostOverride`: the record,
  its name, the components) and a warning naming them — Unity's orphaned
  overrides, said rather than silently dropped — every lost part read
  before any is despawned, so an overridden child of a renamed node is
  said too (review S1), in record order; the inspector shows what a Save
  lost, the console every sync's. Instance entities get
  `SceneId::derived(root, record)` (a new `Ids::Derived` in the spawn,
  for models), the id a sync already gives an entity a file gained, so
  they sort among their instance and a spawn and a sync agree.
- **Import settings beside the file** (`fanalor_assets::ModelImport`,
  `crate.glb.import.ron`, Godot's `.import`): `scale` (on the import
  record, so it syncs — the root's transform is the placement and is
  never synced — and an instance that moved a top node still takes a
  new scale; review S8: baked into the top nodes, an override there
  silently blocked it), `materials` (a surface
  material instead of the file's, by the file's material name: Unity's
  material remapping), `colliders: None | Convex | Mesh` (stored and
  shown; stage 149 makes them). Missing means defaults; defaults are not
  written; a scale that is not a positive finite number and an unknown
  field are refused with the reason, and the model is then imported with
  the defaults, warned — a typo must not take every instance out of the
  scene. The settings are read with the model, so `Prefabs::reload` of
  the settings file reads the model again (`ModelImport::model_of`), and
  the watcher (`is_model_import`, no longer a scene for `is_scene`)
  re-syncs every instance in a running game.
- **A model is its exporter's.** `prefab::apply` and `prefab::write`
  refuse a model (`WriteError::Model`) — writing RON over a `.glb` would
  destroy it — and the editor neither offers Apply nor opens a model in
  prefab mode (Unity's model prefab is read-only likewise). An instance
  is changed by its overrides, Revert works as for any prefab, and the
  import settings are edited on its root in the inspector: a draft (egui
  per-id storage, keyed by the model) that follows the disk — read again
  when the settings file or the model changes, its edits kept and the
  change said (review S5). Save writes the file atomically
  (`model::write_import`, the scene save's `atomic::replace`; review S7)
  and re-syncs every instance, and is **not an undo entry** (review S6),
  as Unity's Apply of import settings is not: the settings are a file
  beside the model, and an Undo that put the instances back while the
  file stays would leave them out of step with it; the frame records
  nothing (`History::skip_frame`) and earlier entries stay.
- **The editor**: the asset browser lists models (`EntryKind::Model`,
  `t:model`) with a thumbnail — the model loaded into the stores an
  instance fills, lit, framed whole (its bounds' sphere at a 30° field of
  view) into an offscreen target (`ModelPreviews`, the material
  previews' shape), at most two a frame so a folder of models spreads
  its parsing, drawn again only when one of **its own** files changes
  (`ModelPreviews::file_changed`: the model or a buffer it read), the
  model let go once drawn when no scene holds it (review S4) — and its
  import settings (`ModelImport`, an
  "IMPORT" tile). Double-click or Instantiate places an instance at the
  origin, selected, one undo entry; dragged into the 3D view, it lands
  on the surface under the pointer (146's drop, `Dropped3D::Model`).
- **Models let go across scene changes** (143's review, N6): the set of
  judged paths in `world3d/models.rs` is emptied, and every loaded model
  no `MeshInstance3D` names is unloaded (`Models::unload`: its
  primitives leave `Meshes`; materials and images stay, as any texture a
  scene stops naming does), after a scene request and at the end of a
  change over frames. A model's hot reload now swaps its parts **and**
  re-syncs its instances (before, the prefab reload's `continue` would
  have skipped the parts).
- **Parsing stays on the frame thread.** A model's first part drawn
  parses and prepares the whole file in `resolve_models`; a large model
  hitches that frame. The load budget (`update_loading`) does not fit:
  it shares a frame between divisible units, and a model's prepare is
  one indivisible call. Moving it means `Models` taking a model prepared
  on the load pool (as `Decodes` hands `Textures` a decoded image) and
  instances drawing nothing until it lands — **Not yet**, below. The
  scene half added no frame cost beyond the outline (the JSON alone).
- **What the engines do**: Unity imports a model as a read-only model
  prefab whose objects' file ids are derived from their hierarchy
  paths — a renamed node orphans its overrides — with scale factor,
  material remapping by name and "Generate Colliders" in its import
  settings; Godot imports a glTF into a scene with an `.import` file
  (root scale, per-mesh physics: static or dynamic, convex or trimesh)
  and tracks instance overrides by node path; Bevy spawns a glTF's scene
  as a `SceneRoot` and, on reload, spawns it again — no overrides kept.
  Ours is Unity's model prefab with Godot's `.import` file beside it,
  because stage 64's instance machinery already is Unity's, and
  Bevy's labelled sub-assets (143) for the parts. Unity's and Godot's
  import caches are left out: the file is read as it is, natively and
  on the web.
- **Tests** (review round: `fanalor-gltf/tests/caps.rs` a tree 8 deep
  read and 9 refused at a cap of 8, a 17-byte name over 16 refused, a
  zero, a long and a flattened rotation the identity or unit and warned;
  `tests/outline.rs` a GLB outlined from its JSON chunk alone equal to
  the whole, the JSON cap held by `glb_json_range` and `outline`;
  `fanalor-assets` `fs.rs` a range cut at a file's end in a pack and on
  disk, `models/outline.rs` a GLB whose binary chunk is cut off still
  outlined, refused over the cap and when its JSON is cut;
  `fanalor-scene` `model/tests/robust.rs` the empty-name file of five
  records with five ids, the child under its parent and the root still
  `car` after a sync, 4000 nested 1000-byte names and 20 000 siblings in
  under 5 s, a front wheel inserted shifting the override to the wheel
  now second, names posing as paths; `model/tests/compose.rs` a matrix
  node and a mirrored one, a rotated child of a parent scaled 3×1×1, each
  within 1e-5 of glTF; `model/parts.rs` a camera's planes scaled and
  undrawable values the defaults, a range scaled and the default not;
  `model/write_import.rs` a refused save leaving the file and no `.tmp`;
  the renamed lamp's test also overrides its eye, both reported;
  import settings move the import record and a moved top node keeps its
  override under the new scale, the lamp's 7 m range 3.5 m;
  `fanalor-core` a preview not redrawn for another model's file, three
  previews drawn two then one, their models let go, a scene's kept;
  `fanalor-editor` `instance/reimport/tests.rs` a Save after a rename
  leaves one entry, whose Undo takes back the rename and not the scale.)
  Stage tests: `fanalor-gltf/tests/outline.rs` — the outline equals the
  whole read's nodes, roots and primitives (a line primitive skipped by
  both, indices 0 and 2), never fetches a buffer (a missing `.bin` it
  outlines, `parse` refuses), refuses Draco, a cap (3 nodes over 2) and a
  loop. `fanalor-assets` — `models/import.rs` (beside the model, defaults
  written as `()`, a round trip, scale 0, −2, ∞ and NaN refused, a typo
  refused, a missing file the defaults), `browse` (a `.glb`, a `.GLTF`,
  an `.import.ron`). `fanalor-scene` — `model/record_path.rs` (a pinned
  id, `Wheel[0]`/`Wheel[1]`/`Node`, escaped names), `model/parts.rs`
  (2·K candela → energy 2 within 1e-6, 100 000 lux, a 45° cone, the 5 m
  default range, an inactive camera at 0.8 rad → 45.84°), `model/tests.rs`
  (a car of five nodes: each spawned world matrix equal to glTF's
  composition within 1e-5; sub-asset paths and the second primitive a
  child; eight parts (the import record with them); ids `derived(root, record)` sharing the root's 48
  time bits; a re-export moving one wheel changes one component and
  keeps the other wheel's colour override; two `Wheel`s keep their ids
  and overrides; a renamed lamp despawns, its energy override reported
  in `lost`, and `Torch` spawns at the file's energy; import settings
  at scale 0.5 re-sync an open instance — the import record at 0.5,
  the wheel's world matrix within 1e-5, Wood replaced, the override and
  the placement kept; a model that will not read spawns nothing and
  broken settings fall back; Apply and write refused, the glTF byte for
  byte unchanged). `fanalor-core` — `world3d/model_previews/tests.rs`
  (eight corners of boxes 0.02, 2 and 500 m across inside the frame;
  a quad's preview drawn once, not again unchanged, again after a
  reload, its middle's alpha ≥ 250 and its corner 0),
  `world3d/models/tests.rs` (of two models, the one no instance names
  unloaded — its mesh missing, the paths forgotten — and read again
  when named).
- **Not yet**: loading a model on the load pool (above); ~~a drop onto a
  surface~~ (built: 146's drop places a model as an instance); a variant of a model, or Apply into one (a `.ron`
  prefab holding a model instance works, as any nested instance);
  replacing an unnamed material (by name only); per-node import options
  (Godot's) and a choice of the file's scenes (the default scene's roots,
  as 143 reads them); a glTF light's infinite range (5 m) and a camera's
  fixed aspect ratio; unloading a model's materials and images (a
  thumbnail's too); an identity for same-named siblings that survives
  reordering (the file has none); Unicode-normalized names; undoing a
  Save of import settings (not an entry, above); derived ids for every prefab's spawn (models only:
  a `.ron` prefab's entities keep fresh ids); the colliders themselves
  (149); skins and animations (154–155).
