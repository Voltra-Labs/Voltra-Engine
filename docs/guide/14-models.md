# 14. Models

0.5 reads glTF 2.0 — the format Blender, Maya, 3ds Max, Substance and
most asset stores export — as `.gltf` (JSON, its buffers inside as
`data:` URIs or beside it as `.bin` files) or `.glb` (one binary file).
This chapter grows with the stages: since stage 143 a model's meshes,
materials and images load and can be drawn by naming them; since stage
144 a whole model is placed in a scene as an instance of its file,
following it on every re-export.

## Naming a model's parts

Put the file anywhere under the asset root — `assets/models/crate.glb`.
Each part of it has a path of its own, the file's path and a label after
`#`, numbered as the file numbers them:

| Path | What it is |
| --- | --- |
| `models/crate.glb#Mesh0/Primitive0` | the first mesh's first primitive: something a `MeshInstance3D` draws |
| `models/crate.glb#Material0` | the first material, as a surface material |
| `models/crate.glb#Image0` | the first image, as a texture |

A `MeshInstance3D` names a primitive as its mesh and a material as its
material:

```ron
"MeshInstance3D": (
    mesh: "models/crate.glb#Mesh0/Primitive0",
    material: Some(Path("models/crate.glb#Material0")),
),
```

The model is loaded the first time something names one of its parts, and
loaded once however many instances name it. `assets/scenes/models3d.ron`
draws `models/pair.gltf`'s two meshes this way.

A mesh in glTF is a list of primitives, one per material: a crate with a
wooden body and metal corners is one mesh of two primitives. Draw each
with its own `MeshInstance3D`.

## What is read

- **Meshes**: positions, normals, `TEXCOORD_0` and tangents; indexed or
  not; triangles, strips and fans. A mesh without normals is lit flat, as
  glTF asks. A mesh without tangents gets them generated with MikkTSpace —
  the algorithm the tools bake normal maps against — so a normal map reads
  as it was painted.
- **Materials**: glTF's metallic-roughness material, field for field, as a
  surface material's standard block: base colour and its texture,
  metallic, roughness and their texture, the normal map and its scale,
  occlusion and its strength, emissive colour, texture and
  `KHR_materials_emissive_strength`, alpha (`OPAQUE`, `MASK` and its
  cutoff, `BLEND`), double sided, `KHR_materials_unlit` and
  `KHR_texture_transform`.
- **Images**: PNG and JPEG, inside the file (a `.glb`'s buffer, a `data:`
  URI) or beside it. Colour textures are decoded from sRGB, data textures
  (normal, metallic-roughness, occlusion) read as written. Two models
  naming the same PNG beside them share one texture.
- **The node tree, cameras and `KHR_lights_punctual` lights** become an
  instance's entities (below).

The editor's filter (`Linear` or `Nearest`) applies to a model's images as
to every texture; the file's own samplers are not read yet.

## What is refused

A model file is untrusted input — it arrives from an asset store, a
download, a collaborator. A file that fails any check below is refused
whole, never partly loaded, and the log says why:

```text
model models/crate.glb is refused: the file requires Draco mesh compression
(KHR_draco_mesh_compression), which this engine does not read; export it
without; its meshes draw as magenta cubes
```

- **An extension the file requires that is not read**: Draco and meshopt
  compression, KTX2/BasisU and WebP textures, quantized vertices. Export
  without the compression, or with PNG/JPEG textures. An extension a file
  only *uses* is read past, as glTF allows.
- **A URI the engine will not follow**: any scheme but `data:` (`http:`,
  `file:`), an absolute path, or a path that climbs out of the asset root.
  `../textures/wood.png` from `models/crate.gltf` is fine; it is
  `textures/wood.png`.
- **Data out of bounds**: an accessor reaching past its buffer, an index
  naming a vertex past the last, a buffer shorter than it says.
- **Sizes over the caps**: 512 MiB of file, of buffers read and of
  embedded images, 64 MiB of JSON, 16 million vertices and 48 million
  indices across the whole file (counted each time a primitive reads
  them), 16 million elements in one accessor, 16 384 primitives,
  65 536 nodes, 1 024 images, 4 096 materials. A texture larger than the
  GPU holds is refused from its header, before its pixels are decoded.
- **A node tree that is not a tree**: a node with two parents, a loop.

An instance naming a part of a refused model — or a part the model does
not have — draws a magenta cube, and says so once.

What is ignored is said once per file, with how often it occurs:
`COLOR_0` vertex colours, `TEXCOORD_1` and later UV sets, morph targets,
points and lines. Skins and animations are read past for now (stages
154–155).

## Importing a model into a scene

In the editor's asset browser a model's tile shows the model itself, lit
and framed whole. Double-click it, or pick **Instantiate** in its menu,
and an instance of it is placed at the world origin and selected — one
undo entry. Drag it into the 3D view instead and the instance lands on
the surface under the pointer, or on the ground. In code, a model is spawned as any prefab is:

```rust
let model = AssetPath::new("models/car.glb")?;
let handle = prefabs.load(&model);
prefab::spawn(world, &registry, prefabs.get(handle), &Transform3D::default())?;
```

An instance is one entity per node of the file, under a root named after
the file (`car`) and its child `Import`, which holds the import scale:

- each node keeps its **name** and its **transform** (translation,
  rotation, scale) relative to its parent, so the instance is the model
  as the exporter composed it;
- a node with a mesh gets a `MeshInstance3D` naming its first primitive
  (`models/car.glb#Mesh0/Primitive0`) and its material (`#Material0`);
  each further primitive of the mesh is a child entity of its own;
- a node with a `KHR_lights_punctual` light gets a `DirectionalLight3D`,
  `PointLight3D` or `SpotLight3D`, its lux or candela converted to the
  engine's energy; a light with no range gets the default 5 m (the log
  says so once per model);
- a node with a camera gets a `Camera3D`, **inactive** — placing a model
  never takes over the game's view; turn it on from a game when wanted.
  A field of view or plane it cannot draw becomes the default.

The root's transform is the instance's placement: move, turn and scale
the root freely.

## Instances follow their file

An instance is a prefab instance of the model (chapter 2's prefabs):
export the file again and every instance follows, in a running game as
in the editor — but for what the instance **overrides**. Recolour one
wheel, move the lamp, turn off a light: those changes are kept through
every re-export, and Revert puts them back to the file's.

What keeps an override attached is the node's **path**: its name and its
parents' names from the root. Keep the names in your 3D tool and the
overrides survive any other change — moved vertices, new materials, new
nodes elsewhere. A node with no name is `Node`. Two siblings with one
name (`Wheel`, `Wheel`) are told apart by their order among themselves —
so adding a third `Wheel` before them, or swapping two, moves an override
to whichever wheel now stands in its place: give such nodes distinct
names when they carry overrides. Names are compared exactly, byte for
byte. **Rename a node** and it is a new
node to the engine: the old one's entity goes, the renamed one arrives as
the file has it, and the log says which overrides were lost:

```text
models/car.glb no longer has Lamp: its overrides of PointLight3D are gone with it
```

An instance of a model cannot be applied back to the model — the `.glb`
is its exporter's — and is not opened in prefab mode. Change it through
its overrides, or for every instance, through the import settings.

## Import settings

Beside a model, `car.glb.import.ron` says how its instances are made. A
missing file means every default, and a default is not written:

```ron
(
    scale: 0.01,
    materials: {
        "Wood": "materials/oak.material.ron",
    },
    colliders: Convex,
)
```

- **`scale`**: scales the whole model through its `Import` entity — 0.01
  for a file authored in centimetres — and its lights' ranges and its
  cameras' planes with it. Must be a positive number. An instance that
  moved one of the model's nodes still takes a new scale.
- **`materials`**: a surface material used instead of the file's, by the
  file's material name. A name the file does not have does nothing.
- **`colliders`**: `None` (the default), `Convex` (a hull per mesh) or
  `Mesh` (the triangles, for level geometry): a `Collider3D` beside each
  of the model's meshes, naming it. With no body the model is static
  geometry; a `RigidBody3D` on an instance's root makes it one moving
  compound of `Convex` hulls (chapter 4, "Models with colliders").

Select an instance's root and the inspector shows them: edit, then
**Save import settings** — the file is written and every instance of the
model in the scene follows at once, keeping its overrides. Like Unity's
import settings, a Save is not undone by Undo: the file is the model's,
not the scene's, and edits made before it undo as before. If the file
changes on disk while you edit — a text editor, a teammate's commit —
the section reads it again (your edits kept, and said). Overrides a
Save lost with nodes are listed under it. Saving the file from a text
editor does the same in a running game. A settings file that will
not read is said in the log, and the model is imported with the defaults
rather than left out.

## Changing a model

Save the file again and every part follows: the meshes, materials and
images swap their contents under the handles they had, so every instance
drawing them draws the new ones, with nothing in the scene changed. A
`.bin` beside a `.gltf` reloads the model too — under any name the file
gives it, and even when it was missing at first. A save that fails a check
keeps what was loaded and warns — an exporter's half-written file never
turns a scene magenta. A primitive the new file no longer has draws the
magenta cube. A material or image the new file dropped stays in its store
(nothing draws it unless something still names it) until the scene is
loaded again.

## Not yet

- A variant of a model, replacing a material that has no name, per-node
  import options.
- Loading a large model without a hitch: its first load is parsed on the
  frame it is first drawn (thumbnails: two a frame).
- Telling same-named siblings apart when they are reordered; undoing a
  Save of import settings.
- Skins and animations: stages 154–155.
- The file's texture samplers (wrapping, filtering), a texture reading
  `TEXCOORD_1`, a different `KHR_texture_transform` per texture (the base
  colour's applies to all), sparse accessors, morph targets.
- Compressed meshes and textures (Draco, meshopt, KTX2/BasisU, WebP).
