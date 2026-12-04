# 12. Models

0.5 reads glTF 2.0 — the format Blender, Maya, 3ds Max, Substance and
most asset stores export — as `.gltf` (JSON, its buffers inside as
`data:` URIs or beside it as `.bin` files) or `.glb` (one binary file).
This chapter grows with the stages: since stage 143 a model's meshes,
materials and images load and can be drawn by naming them; dropping a
whole model into a scene as an instance of its file is stage 144.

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
- **The node tree, cameras and `KHR_lights_punctual` lights** are read and
  kept with the model, for stage 144 to spawn.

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

- Placing a whole model in a scene — its node tree as entities, an
  instance following its file, import settings beside it: stage 144.
- Skins and animations: stages 154–155.
- The file's texture samplers (wrapping, filtering), a texture reading
  `TEXCOORD_1`, a different `KHR_texture_transform` per texture (the base
  colour's applies to all), sparse accessors, morph targets.
- Compressed meshes and textures (Draco, meshopt, KTX2/BasisU, WebP).
