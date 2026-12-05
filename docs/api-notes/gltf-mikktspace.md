# `gltf` 1.4 and `bevy_mikktspace` 1.0 notes

| Thing | `gltf` 1.4.1 / `bevy_mikktspace` 1.0.0 |
| --- | --- |
| Features | `default = [import, utils, names]`; `import` pulls `image`, base64 0.13 and `urlencoding` and reads files. The workspace takes `default-features = false` with `names` and the four `KHR_*` it reads, and not `utils` (below) |
| Parsing | `Gltf::from_slice_without_validation(bytes)` → `Gltf { document, blob }`; `Document::from_json(document.into_json())` validates (`Document::validate` is `pub(crate)`). Validation refuses any `extensionsRequired` not in `gltf_json::extensions::ENABLED_EXTENSIONS` — the enabled `KHR_*` features — as `Unsupported` |
| GLB header | `Glb::from_slice` computes `header.length as usize - 12` unchecked: check `length >= 12` first |
| `utils` reader | `accessor::util::Iter::new` computes `stride * (count - 1) + size` unchecked (`count` 0 underflows) and `debug_assert`s the stride; it does bound the final slice with `get` |
| Wrapper `unwrap`s | `Texture::source`, `Light::kind` (a spot's `spot`), `Document::default_scene`, `Children` — sound only after validation (`light_validate_hook` requires `spot` for a spot) |
| Accessor numbers | `count`, `offset`, view `offset`/`length` are `USize64` cast `as usize` (truncating on wasm32); a view's `byteStride` 0 reads as none |
| `Transform::decomposed` | Divides by the scale's magnitude: a zero-scale matrix yields a NaN rotation |
| `bevy_mikktspace` | No dependencies, `#![forbid(unsafe_code)]`, builds on 1.0.0 (docs.rs failed to). `Geometry` (faces, positions, normals, `tex_coord`, `set_tangent(Option<TangentSpace>, face, vert)`); `generate_tangents(&mut g)`; `TangentSpace::tangent_encoded()` is `[x, y, z, ±1]`. `GenerateTangentSpaceError` has no variants. V is measured upward |
