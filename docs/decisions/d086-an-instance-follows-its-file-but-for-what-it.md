# An instance follows its file, but for what it overrides

Stage 64. Unity's prefab propagation, by component rather than by field.

**Which record is which.** Every entity a prefab spawn makes carries
`PrefabPart { record, overridden }`: the id of its record in the file (its own
`SceneId` is fresh per instance) and the components, by registered name, the
instance has made its own. Unity's corresponding source object, by id; Godot
matches nodes by path instead, which a rename breaks. The root's
`PrefabInstance` gains `removed`: records the instance deleted from itself.

**`prefab::sync(world, registry, prefab, root)`** puts every tracked component
a part does not override back to the file's value — set where it differs,
taken off where the file no longer has one — spawns the records the file
gained (under their parent record's part), and despawns the parts whose record
it lost, with what was added under them. Untouched: the instance root's
`Transform` (its placement), the structure (`Parent`, the link, the part), an
entity with no part (added to the instance), a component this build does not
know, and a record the instance deleted. Values are compared **as their types
write them** — `ComponentRegistry::normalize` reads a value as its type and
writes it back — because a file is pretty-printed and a world's record is not.

**When.** Once when the world first meets the prefab store (a game's start,
`App::resumed`), after every scene change or additive load, on Scene ▸ Open,
and for one prefab's instances when it hot reloads. A prefab that will not
read leaves its instances as they are rather than despawning every part.

**Overrides are recorded when made, as differences.** The editor calls
`prefab::refresh_overrides` on the selection each frame, just before the
history takes the frame's after side, so an edit and the override it makes are
one entry and undo together. The set becomes exactly what differs from the
record *now*: an edit typed back to the prefab's value stops being one.
Recorded rather than worked out at sync time, because by then the file has
changed and every component the edit did not touch would look overridden.

**Instances saved before parts are adopted** on their first sync: the root is
matched to the file's root of the same name (or its first), each child to a
child record of the same name under the matched parent, and everything that
differs from the file now becomes an override — so nothing they were given
changes, and every later edit to the file reaches them. A record nothing
matched is taken as deleted from the instance.

**Editor.**
- The inspector's Prefab section names the file, lists what the entity
  overrides with a Revert each, and on the root offers **Apply to prefab**
  and **Revert instance**.
- Apply (`prefab::apply`) writes the instance over its file: each entity under
  its record id (an added one becomes a record of its own), parents by
  record, no links or parts, and the file's own root transform kept (Unity
  leaves the root's position out). It is refused if the file would contain
  itself; otherwise every instance of the file is synced. The scene's side
  of it is one undo entry; the file stays written, as a created prefab does.
- Delete on a part records it in `removed`, in the same entry.
- Create prefab from selection links every entity as a part
  (`prefab::link`).

Rejected:
- **Field-level overrides.** Comparing fields needs a value tree that keeps
  enums, which `ron::Value` does not; components are what the inspector
  shows, so they are what an author overrides.
- **Storing a copy of the prefab in each instance as the base of a
  three-way merge.** It doubles every scene, and an edit made while the
  editor was closed needs no base when the overrides are already recorded.

**Not yet.**
- Moving a part out of its instance is not recorded: a sync spawns its record
  back (under a fresh id, since stage 126, when its own is taken).
- Overrides on entities edited by something other than the selection or the
  bridge — a tick, a script — are not recorded until they are selected.

Pinned by:
- `prefab::sync` tests: a fresh instance already in step through pretty text;
  an edit reaching it but not its placement; overrides and own components
  kept; parts lost and deleted; adoption without a change; a broken file left
  alone; `sync_source` reaching only its prefab.
- `prefab::overrides` tests: an edit is an override until taken back; one
  component and all reverted; a deleted part remembered and brought back by a
  whole revert; apply writing over the file with the others following and
  the root's place kept; a linked selection already in step.
- `delete::tests`: a deleted part noted in the same entry.
- `app::scenes::tests`: a scene saved with an older copy of a prefab arriving
  in step.

**Stage 126 — variants, and nested prefabs that follow their file.** Before
this a prefab holding an instance of another held it baked: its records in
full, synced as parts of the outer prefab, so an edit to the inner file
reached instances of the outer one only once the outer file was saved again;
and there was no prefab *of* a prefab.

- **An instance stored in a prefab file is stored as a scene stores one**:
  its records in full, the `PrefabInstance` on its root, a `PrefabPart`
  (record of the inner file, overridden components) on each. A **variant**
  is a file whose root is such an instance — of its base — and a **nested
  prefab** is one inside a file. One format for every stored instance,
  scene or prefab, so the variant's overrides on its base are the same
  component-level overrides an instance in a scene has on its prefab, and
  an instance of a variant is a second layer over the first: base →
  variant → instance, each layer keeping what it overrides.
- **The store reads a file as what it spawns** (`prefab/resolve.rs`): each
  outermost stored instance in it is brought in step with its own file —
  read first, recursively, through the store — by stage 64's `sync`, in a
  scratch world over the file's records, written back out (`Prefab::file`;
  the file as on disk is kept beside it when that changed something). Every
  existing caller — a spawn, a sync, Apply, prefab mode — sees the result
  and needs no change. `Prefabs` now holds a `ComponentRegistry` for this
  (`with_registry`; `App`'s store takes the app's, and follows a swapped one
  by `ComponentRegistry::stamp`, new for every registry and change).
- **A reload reaches the files that follow it.** `Prefabs::reload(path)`
  re-reads `path`, then every loaded prefab holding an instance of it,
  directly or through another (`dependents`, each after every one it holds
  an instance of, by path among equals — the same order every time), from
  what each holds — and answers them all, or nothing for a file that reads
  as it did; `prefab::sync_sources` brings their
  instances in step. So saving the inner prefab (in its mode, or on disk,
  the watcher's hot reload) moves instances of the outer one in the open
  scene, and of every variant, without the outer file or the variant being
  saved. Apply's undo entry covers the dependents' instances too.
- **A record a sync adds gets `SceneId::derived(instance root, record)`**
  — not a fresh id — so the store's reading of an outer file and the same
  file opened in prefab mode (its world synced) give an entity the inner
  file gained one id, and an instance of the outer file keeps naming it. A
  v7 carrying the instance root's timestamp, the rest a mix of the two: a
  save orders by id, so it sorts among its instance, the same place every
  save. A fresh id where the world already holds that one.
- **An instance added inside another is its own** (`prefab/membership.rs`).
  Under an instance's root there can be two kinds of instance root: a
  *nested* one, whose entities are parts of the outer instance (their
  parts name the outer file's records), and an *added* one — a prefab
  dropped under a part, or made there from a selection — whose parts name
  its own file's. **Which is which is recorded**, on the link:
  `PrefabInstance::own` (Unity's added-objects list, kept on the added
  instance). A spawn links its roots as their own and clears it on the
  nested links it copies; Create prefab's link is its own; a link read
  without it — every file before this stage — is a nested part, which is
  what those files meant, and `sync_all` marks every outermost root as its
  own, so an old top-level instance moved under another stays one (written
  as `own: true` on the next save). A first version inferred it from the
  records a part names and was wrong both ways: a coin dropped into a coin
  names the coin's own records (taken for parts, two entities claiming one
  record, and Apply wrote the coin into itself past the cycle check), and a
  row cut from a selection holding a coin holds it under the coin file's
  own id (deleted from the row, kept in its instances as "added"). A sync
  of the outer instance leaves an own one out, as it leaves an added
  entity; `sync_in` (and `sync_all`, `sync_sources`, the store's resolve)
  syncs it with its own file after, inwards. `instance_root` walks up: the
  nearest link, then outwards through every one it is a nested part of, to
  the first in its own right. Apply writes an added instance into the file
  as a stored one (it is a nested part of the instance from then on), and
  refuses one of the file itself as the cycle it is. Its records are
  written under `SceneId::derived(added root, the record its part names)`,
  and a sync never spawns a record an instance added there already stands
  for under that id — so undoing the Apply (the dropped instance back as
  it was, its own; the file still written) and syncing leaves one copy, not
  the dropped one and the file's beside it, and Apply again writes the same
  records.
- **Cost.** One children map per `sync_all` / `sync_in` / resolve, not one
  per instance; outermost roots found by walking up, not by comparing every
  pair; `refresh_overrides` walks only upwards, and looks an entity a value
  names up only when one does. `sync_all` of 3000 two-entity coin instances
  among 20 000 other entities, in step (the dev profile, this container):
  380 ms before this stage (337a286), 177 ms now — and 2.76 s at the first
  version of the added-instance rule, which built the map per instance;
  `refresh_overrides` of one part 24 µs. Pinned as the bench
  `prefab/sync-all/3000-instances-20000-entities`.
- **Apply keeps stored instances**: the instance's records are written as
  before, then each record the file had takes back the file's link and
  part, one the instance added keeps the link and parts of a prefab dropped
  into it (becoming a stored instance), a stored part the instance deleted
  is remembered in its stored root's `removed`, and what every stored part
  overrides is worked out again against its own file (`apply/stored.rs`).
  **Apply on an instance of a variant writes the variant** — its edits
  become the variant's overrides, the base is left alone; to change the
  base, open the variant in prefab mode and Apply its root there (it is an
  instance of the base), or open the base. Unity asks which, per property;
  one rule per button is ours, and the inspector says so on a variant's
  instance. `fragment` (Create prefab from selection) keeps the parts of an
  instance inside the selection, not around it, so it stays linked.
- **Levels are read as scenes**: an additive load reads its file through
  `Prefabs::load_scene` — no prefab byte limit (a scene never had one),
  its instances not followed (the sync after the load brings them in step,
  in the world), one copy. Cached apart from the prefabs, so which is
  asked for first never changes how a file is read; one used both ways is
  held twice. `prefab::write` answers what its refresh read again, as
  `reload` does, since a reload after it finds nothing changed.
- **Loops**: the store follows root links now, so `nested_sources` and
  `reaches` count a variant's base. Refused before writing at every place
  one can be made — `prefab::write`, Apply, `prefab::variant`, a save in
  the editor (a variant of itself, a chain back, a prefab nesting itself
  through a variant). One made by hand on disk is caught while reading: the
  instance that closes the loop is left as its file has it and the prefab
  carries a `ResolveProblem::Cycle` (logged, and shown in the inspector);
  no recursion past it. Bounded besides: `MAX_DEPTH` (32) prefabs deep,
  `MAX_RECORDS` (2¹⁷) records once resolved (a few small files nesting each
  other many times would otherwise ask for billions), `MAX_LINKS` (2¹⁴)
  linked records and `MAX_SOURCES` (256) different prefabs per file (past
  either, none are followed: a crafted file of links to missing paths would
  otherwise be that many failed reads), and `MAX_PREFAB_BYTES` (16 MiB) per
  prefab file, checked before the read. The scans over a file's links are
  linear, and a file's problems and unreadable links are logged once, not
  once per instance or link.
- **Old files read as they did.** A prefab saved before this holds its
  nested instance baked with no parts; reading it adopts the instance by
  name, as an old scene's are (stage 64), which records everything that
  differs as overridden — so it spawns as it was saved, and follows the
  inner file once saved again (prefab mode's Save writes the parts). No
  migration step.
- **Variants are made** from a prefab tile's menu in the asset browser
  ("Create variant") or prefab mode's bar, as `<name> Variant.prefab.ron`
  beside the base, numbered when taken (`prefab::variant`, `variant_name`;
  the bridge's `prefab_variant`, MCP's `prefab_variant`). Opened in prefab
  mode, a variant's root is an instance of its base, so every edit there is
  recorded as the variant's override by the same `refresh_overrides`, and
  its Save writes them. Edits through the bridge now refresh the overrides
  of what they touch in their own entry, selected or not.

Why this shape. Unity's variant is a prefab asset holding a `PrefabInstance`
of the base plus a list of property modifications, and its nested prefabs
are the same instance-plus-modifications inside the outer asset — the shape
here, by component rather than property (stage 64's rejected field-level
overrides still apply). Godot's inherited scene names the base with
`instance=` and stores only the properties changed, per node path. Both
store a *sparse* delta; we store the instance whole, as a scene does,
because every reader of a scene file — a streamed region, the dedicated
server, an older build, a broken base — then still gets the variant as last
saved instead of an entity with missing components, and because one format
for stored instances means one sync, one adoption and one override rule for
scenes and prefabs alike. The cost is redundancy on disk and a diff of the
variant when it is next saved after a base edit.

Rejected:
- **`base: "path"` plus a list of overrides in the variant file** — a second
  format beside the scene's, which every reader would have to resolve.
- **Nested instances linked in the world** (an entity of an outer instance
  a part of the inner file's): one `PrefabPart` per entity cannot hold both
  the outer file's override and the scene's; resolving the outer file in
  the store keeps the layers in their own files.
- **Resolving only when a prefab is spawned, not when it is read** — the
  store hands out `&Prefab`; a level read through it (a scene change) has
  its instances resolved once at read, and the sync after the load then
  finds them in step.

Not yet: a variant of a prefab with several roots follows each root, but a
root the base gains later is not added to it; Apply asks no question of
where an edit goes (variant or base, per component, as Unity does); a
variant's root `Transform` is its own whole, as every instance root's is,
so a base edit to the root's rotation or scale does not reach it (Unity
keeps root position and rotation per instance and lets scale follow; a
split `Transform` override is the field-level overrides stage 64 left
out).

Pinned by:
- `prefab::tests::variant`: a variant naming its base and spawning it; a
  base edit reaching a variant and an instance of it; the variant's
  override kept and an instance's winning over it, then the variant's
  changed reaching the plain instance; a chain of two variants; Apply from
  an instance of a variant writing the variant, not the base.
- `prefab::tests::loops`: a variant of itself and a chain back refused with
  nothing written; a prefab nesting itself through its variant refused; a
  loop of one and of two files written on disk, and one through a nested
  (not root) instance, read with a `Cycle` problem and reloaded without
  recursing; a chain past `MAX_DEPTH` stopping.
- `prefab::tests::own`: a coin dropped into a coin following its own file,
  nothing lost or doubled, and Apply refusing it as a cycle with nothing
  written; a coin deleted from a row cut around it leaving the row's
  instances; a file from before reading its nested instance as a part and
  saving it so, its outermost root marked its own.
- `prefab::tests::store`: a level past the prefab limit read as a scene and
  refused as a prefab, whichever is asked for first.
- `prefab::tests::added`: an Apply with a dropped gem undone, synced twice,
  redone, and applied again — one gem each time, and in a fresh instance;
  one whose file is gone kept through syncs; a
  prefab dropped under a variant's root in its
  mode kept by the save, a second save, and following its own file; one
  dropped under a scene instance of a variant surviving `sync_all`,
  following its file, and Applied into the variant, linked; one made from
  a selection inside a variant staying in it.
- `prefab::tests::nested`: an inner edit reaching an instance of the outer
  prefab with its outer override kept and the outer file untouched; a
  record the inner file gains reaching the outer under the same id read by
  the store, read again and opened as prefab mode opens it; Apply on an
  outer instance keeping its inner instances linked; an outer file from
  before reading as it was and following once saved again; a diamond (one
  file nesting two that both nest a coin) reading each file once and a coin
  edit reaching both branches, in the dependents' stable order.
- `app::prefab_sync::tests`: a base changed on disk reaching an instance of
  its variant through the hot reload path; `SceneId::derived`'s test.
- `fanalor-editor/tests/prefab_variant.rs` (Xvfb, in CI): a variant made
  twice (numbered), edited in prefab mode into an override; the base's
  shine edited, and the plain coin's, the variant's and the one nested in
  an unsaved row prefab all following, the variant's colour kept.
