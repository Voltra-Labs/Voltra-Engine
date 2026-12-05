# A glTF file is parsed from bytes, refused whole or stored as parts under sub-asset paths (stage 143)

"Models: glTF", built for parsing and assets. It mirrors the 2D decision
*Hot reload swaps contents under a stable handle*: a model's parts are
handles like a texture's, and a re-import replaces what is behind them.

- **Two crates, one direction.** `fanalor-gltf` (new; the only crate
  naming `gltf` 1.4.1 and `bevy_mikktspace` 1.0.0) turns bytes into an
  engine-neutral `Model` — primitives as separate attribute arrays,
  materials as glTF's numbers with image indices, images as embedded
  bytes or a relative path, the node tree with TRS, cameras and
  `KHR_lights_punctual` lights in their own units — and depends on no
  engine crate, so it is tested with bytes alone. `fanalor-assets` owns
  the asset root, the funnel (`fs::read`: the disk, or the web build's
  mounted pack) and the three stores, so `Models` lives there and hands
  `parse` a `fetch` closure for external buffers. Images are not
  fetched by the parser: a relative image comes back as its path and
  goes through `Textures::load`, so two models naming one PNG share it.
- **`gltf` without `utils` or `import`.** `import` reads the file
  system, decodes images with its own `image` and base64 0.13, and
  would bypass the root and the funnel. `utils`' accessor reader
  computes `count - 1` and `stride * (count - 1)` unchecked from a
  number the file chose (a debug panic on `count: 0`, a wrapped range in
  release) — so it is not enabled, and `accessor.rs` reads every
  accessor with checked arithmetic, refusing a range past its view or
  its buffer with the numbers. `Glb::from_slice` subtracts 12 from the
  header's length unchecked, so the header is checked first. The
  document is parsed `from_slice_without_validation`, its
  `extensionsRequired` refused by name (Draco, meshopt, KTX2/BasisU,
  WebP, quantized vertices: what a person unticks in an exporter), then
  validated through `Document::from_json` — after which the wrapper's
  `unwrap`s (texture sources, spot parameters, default scene) hold.
- **Refused whole, with the reason.** `GltfError` names the extension,
  the URI and why, the accessor and its byte range, the index and the
  vertex count, the cap and the size; `Models` logs it once and stores a
  `ModelAsset` with `error` set and no parts, so a scene naming one of
  its primitives opens and draws the magenta cube, warned once by
  `Meshes::resolve`. Caps (`Limits::DEFAULT`) are of two kinds. Counts
  the JSON states, checked once it is deserialized — itself capped at
  64 MiB (the `.gltf`, or a `.glb`'s first chunk by its declared length)
  before `serde` runs: 16 384 primitives and meshes, 262 144 accessors
  and buffer views, 1 024 buffers, images and cameras, 4 096 textures,
  materials and lights, 65 536 nodes, 16 Mi elements an accessor. And
  running totals (`budget.rs`) charged *before* what a count asks for is
  allocated, however often the same thing is named: 16 Mi vertices (a
  primitive's `POSITION` count, charged per primitive reading it, plus
  the unwelded corners of flat normals; every other attribute must
  match `POSITION`, checked from the JSON before it is read), 48 Mi
  indices (read, made for an unindexed primitive, and a strip's or fan's
  list), 512 MiB of buffer bytes actually arriving (the binary chunk,
  `data:` URIs, each fetched file — and `fetch` is told what is left, so
  `fs::read_at_most` refuses a larger file from its size before reading
  it; a URI several buffers name is fetched once, each buffer copying
  only its declared slice), 512 MiB of embedded image copies (a thousand
  images on one view are charged a thousand times). File itself: 512 MiB,
  checked from its size before it is read. An accessor with no buffer
  view never reaches the reader: `gltf`'s validation refuses it as
  missing data unless sparse, and sparse is refused. A node
  with two parents, a self-child or a loop is refused, so a later walk
  cannot recurse forever. A URI with any scheme but `data:` (RFC 3986's
  grammar, so `C:\` is one too) or an absolute path is refused before
  `fetch` is asked; `models/beside.rs` joins a relative one to the
  model's folder, lets `..` climb within the root
  (`../textures/a.png`), refuses one past it, and checks the result
  with `AssetPath::new` again. An image that will not decode is not a
  refusal: it is the checker under its own handle, as any texture.
- **What is made**: flat normals (unwelded) when a primitive has none,
  as glTF requires; MikkTSpace tangents (`bevy_mikktspace`, default
  features: byte-identical to the C reference) when it has no `TANGENT`
  — fed V flipped (`1 − v`), because glTF's UV origin is the top-left and
  MikkTSpace measures V upward, so `cross(normal, tangent) * w` points
  up the image as the built-in meshes' do. Written per vertex index, as
  Bevy does; a vertex the algorithm leaves without one (a degenerate
  face with no neighbour) gets a perpendicular unit vector. Strips and
  fans become lists, counter-clockwise. `COLOR_0`, `TEXCOORD_1`+, a
  texture reading another UV set, morph targets, points and lines, empty
  primitives, skins and animations are each counted and said once per
  file (`Model::warnings`), and `Models` says only warnings a reload has
  not said before.
- **Sub-asset paths** (`models/label.rs`): `file#Mesh{m}/Primitive{p}`,
  `file#Material{n}`, `file#Image{n}` — the file's own indices, Bevy's
  labelled-asset shape. They are plain `AssetPath`s (`#` is allowed, `:`
  still is not), so a `MeshInstance3D`'s mesh and material fields, the
  scene format and every store take them unchanged; `ModelLabel::split`
  splits at the last `#` and only for a `.gltf`/`.glb` file, so a file
  whose own name holds `#` still works. A primitive goes into
  `Meshes::insert_file`, a material into `Materials::insert_surface` (a
  `MaterialFile::surface` whose texture fields are the image paths, so
  the existing resolve finds them), an embedded image into
  `Textures::provide` (decoded on the CPU first: `decode_image`, PNG or
  JPEG by their bytes; the workspace `image` gained `jpeg`). Everything is
  prepared and checked on the CPU (`models/prepare.rs`) before any store
  is touched, so a refusal never leaves a model half in — except the
  images, kept encoded and decoded one at a time as they are installed,
  so a model never holds every image's pixels at once (a bad one is the
  checker, not a refusal). A decode reads the header's size first and
  refuses a side of 0 or over the device's `max_texture_dimension_2d`
  (`decode_image_within`; `MAX_DECODE_SIDE` 16 384 without a device),
  then sets `image::Limits` from that size (`max_alloc` = the size at 8
  bytes a pixel, 16-bit RGBA's) — a 400 KB PNG declaring 22 000² never
  allocates — and `Texture::from_rgba8` refuses the same before wgpu
  sees it. Material factors are clamped into range (non-finite ones
  read as their defaults) and a non-finite `TEXCOORD_0` reads as 0, each
  warned; MikkTSpace's zero or non-finite tangents count as none. URIs
  are judged after percent-decoding (`%2F`, `C%3A` are refused as
  absolute and a scheme), a `%` takes exactly two hex digits, and
  whitespace inside a `data:` URI's base64 is skipped.
- **On demand, before the frame** (`fanalor-core`'s
  `world3d/models.rs`): each frame, a mesh instance's mesh or material
  path not seen before is split; a model part loads its file into the
  stores, before `resolve_surfaces` reads the materials. A path is
  judged once (a set of seen paths), so the per-instance cost is a hash
  lookup.
- **Hot reload updates every handle.** `.gltf`, `.glb` and `.bin` are
  watched, and any other file a model names beside it is passed on once
  named (`AssetWatcher::also_watch`, fed from
  `Models::take_new_dependencies` each frame). A buffer is a dependency
  from the moment it is named, before it is read, and a refused load
  keeps its dependencies — so the `.bin` whose absence refused a model
  reloads it when it appears. `Models::reload` takes a model file or a
  buffer one named,
  prepares it again and installs it under the handles the old parts had:
  `Meshes` replaces the triangles (re-uploaded next frame), `Materials`
  the file with a new revision (pipelines made again), `Textures` the
  pixels and bind groups. A primitive the file lost is removed from
  `Meshes` (its instances draw the cube); a lost material stays as it
  was. A re-import that is refused keeps everything and warns. Every
  `#ImageN` texture of a reloaded model has its editor thumbnail
  refreshed, as a reloaded texture's is. Materials and images a re-import
  no longer has stay in their stores until the next load of a scene.
- **Tests**: `fanalor-gltf` — `uri.rs` (schemes, `data:`, percent
  escapes), `tangents.rs` (a wall, a floor and its mirror, a sheared
  triangle against Lengyel's tangent, all within 1e-4; flat normals),
  `parse/mesh.rs`, `warnings.rs`, `tests/parse.rs` (fixtures written by
  the tests through `fanalor-testkit::gltf`: a triangle with a `data:`
  buffer, a `.glb` of two meshes and a tree, a textured quad with
  `KHR_texture_transform`/`KHR_materials_unlit`, generated tangents equal
  to (1, 0, 0, 1) within 1e-4; refused: a bad index, an accessor past its
  view, three caps, Draco, a scheme and a fetch refusal, a short buffer,
  a cut GLB header, a loop and two parents; warned once: colours, a
  second UV set, morph targets; cameras and lights). `fanalor-assets` —
  `models/{label,beside,tests}.rs` (two meshes by label, a `.bin` and a
  texture beside the model, a URI escaping the root for a buffer and an
  image, PNG and JPEG inside, a model read from a mounted pack with no
  disk, Draco and caps), `meshes.rs` (a file mesh replaced under its
  handle and removed), `tests/models.rs` (GPU: the stores filled by
  label, a re-import swapping all three under their handles, the lost
  primitive magenta, a refused re-import keeping everything, a `.bin`
  reloading its model). `fanalor-render` — `decode_image` tells PNG and
  JPEG apart. `fanalor-core/tests/models3d.rs` — a textured unlit quad
  through the frame with no tone curve reads back its PNG's own bytes
  (±2; sampled as linear it would be 28 brighter), then the file saved
  in another colour draws that through `Headless::reload`; the shipped
  `scenes/models3d.ron` draws `models/pair.gltf`'s panel and tile in
  their colours. Web: `models3d.mjs` on WebGPU and WebGL2.
- **What the engines do**: Bevy loads glTF as one asset with labelled
  sub-assets (`#Mesh0/Primitive0`, `#Material0`), generates MikkTSpace
  tangents with the same crate, refuses unsupported required extensions,
  and hot reloads the whole file; Godot imports a glTF into its own
  resources and a scene on import (`.import` files), Unity into a model
  prefab with sub-assets. Ours is Bevy's runtime shape — the format is
  the file, no import cache — because the editor has no import pipeline
  and a web build reads the same files; import settings beside the file
  are 144's, as Godot's `.import`.
- **Not yet**: ~~placing a model as a prefab instance~~ (built in 144); skins and
  animations (154–155); the file's samplers (wrap, filter: the project's
  filter applies); a texture on `TEXCOORD_1`; a `KHR_texture_transform`
  per texture (the base colour's applies to all, warned); sparse
  accessors (refused with that reason); morph targets; quantized vertices
  (`KHR_mesh_quantization`, refused though the reader could take it,
  because `gltf`'s validation will not); Draco, meshopt, KTX2/BasisU,
  WebP; loading a model on a worker (prepare is CPU-only and could move
  onto `fanalor-jobs` unchanged; 144 kept it on the frame, see its
  Not yet); an asset-browser entry and thumbnail for a model (built,
  144).
