# `parry3d` 0.31 notes (stage 148)

| Thing | parry3d 0.31.1 |
| --- | --- |
| Math types | `parry3d::math::Vector` is glam's `Vec3`; `Pose` is glamx's `Pose3 { rotation: Quat, translation: Vec3 }`: `Pose::from_parts(t, r)`, `Pose::IDENTITY`, `a.inv_mul(&b)` (`a⁻¹·b`), `pose * point` |
| Features | `default-features = false, features = ["required-features", "std", "alloc"]` leaves out `spade` and `enhanced-determinism`; both build for `wasm32-unknown-unknown` |
| Shapes | `SharedShape::{ball, cuboid, capsule_y, cylinder, convex_hull, trimesh_with_flags}`; `convex_hull` answers `None` for points with no volume; `TriMeshFlags::FIX_INTERNAL_EDGES` bends a mesh's contact normals so a body sliding over a shared edge does not catch |
| Manifolds | `DefaultQueryDispatcher` through the `PersistentQueryDispatcher` trait: `contact_manifolds(&pos12, g1, g2, prediction, &mut Vec<ContactManifold<(), ()>>, &mut Option<ContactManifoldsWorkspace>)`, `Err` for an unsupported pair (mesh–mesh). Keep the vector and the workspace per pair across steps. A manifold: `local_n1` (in shape 1's frame), `points` (`local_p1`, `local_p2`, `dist`, `fid1`/`fid2` as `PackedFeatureId(u32)`), `subshape1`/`subshape2`, and `subshape_poses` when a point's frame is a triangle's, not the shape's |
| Bounds and mass | `shape.compute_aabb(&pose)`; `BoundingVolume::loosened` (import the trait); `shape.mass_properties(density)` → `MassProperties { local_com, inv_mass, inv_principal_inertia, principal_inertia_local_frame }`, `mass()` |
