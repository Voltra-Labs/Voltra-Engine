# Components are reachable by name, with templates

MCP M1a. `ComponentRegistry::save_one`, `load_one`,
`remove_one` and `normalize` are public: any tool reads or writes any
component by its registered name, as RON, without a function per type.
`register` now answers a `Registration` that takes `.with_template()` —
the type's `Default`, written as saved, answered by `template(name)` — and
`.with_refs()` (what `register_with_refs` is now shorthand for).
`describe()` lists every type with whether it names entities and whether it
has a template.

- **A template is opt-in per registration**, so a game type with no
  `Default` still registers. Every built-in has one but the structure
  components (`Parent`, `PrefabInstance`, `PrefabPart`), which a tool must
  not make up: a parent link is a reparent, a part is a prefab's.
- `Collider` gained a `Default` — a box the size of a default sprite, what
  the editor gives a spawned body.
- Templates stand in for reflection: an AI client learns a component's
  fields from its default value, in the same text it will hand back.
- **Fields by path (stage 125).** `save_tree` / `load_tree` answer any
  registered component as a `SerialTree` — its `Serialize` calls recorded
  with every name serde gives, replayed into RON byte for byte — which
  `differences`, `find` and `put` address by a `TreePath` of `Field`,
  `Index`, `Variant`, `Inner` and `Key` steps (Unity's property path). A
  `Variant` step matches only its own variant, so a circle's `radius` is
  never a capsule's. A field `skip_serializing_if` left out is *absent*,
  not nowhere: `put` adds it, or takes it out to bring the default back.
  What the inspector edits a selection through.

Pinned by `format/registry/tests.rs` (every built-in but structure has a
template that loads into an entity and saves back identical; `describe`
reports references; unknown names and structure answer no template; a game
type without a default registers).
