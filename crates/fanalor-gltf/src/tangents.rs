//! What a primitive lacks, made: flat normals when the file has none,
//! MikkTSpace tangents when it has no `TANGENT`.
//!
//! glTF asks for both: "When normals are not specified, client
//! implementations MUST calculate flat normals", and "When tangents are
//! not specified, client implementations SHOULD calculate tangents using
//! default MikkTSpace algorithms" — the algorithm the authoring tool baked
//! its normal maps against, so the map reads as it was painted.

use bevy_mikktspace::{generate_tangents, Geometry, TangentSpace};

/// Gives every triangle its own three vertices with the triangle's normal:
/// the flat normals glTF asks for when a primitive has none. Unwelded,
/// because a vertex shared by two faces cannot hold both faces' normals.
pub(crate) fn flat_normals(
    positions: &mut Vec<[f32; 3]>,
    uvs: &mut Vec<[f32; 2]>,
    indices: &mut Vec<u32>,
) -> Vec<[f32; 3]> {
    let mut out_positions = Vec::with_capacity(indices.len());
    let mut out_uvs = Vec::with_capacity(indices.len());
    let mut normals = Vec::with_capacity(indices.len());
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| triangle[k] as usize);
        let normal = face_normal(positions[a], positions[b], positions[c]);
        for v in [a, b, c] {
            out_positions.push(positions[v]);
            out_uvs.push(uvs[v]);
            normals.push(normal);
        }
    }
    *positions = out_positions;
    *uvs = out_uvs;
    *indices = (0..normals.len() as u32).collect();
    normals
}

/// The unit normal of a counter-clockwise triangle; +Y for a degenerate
/// one, so nothing downstream divides by zero.
fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = sub(b, a);
    let v = sub(c, a);
    normalize_or(cross(u, v), [0.0, 1.0, 0.0])
}

/// MikkTSpace tangents for an indexed triangle list.
///
/// glTF's UVs put `(0, 0)` at the image's top-left while MikkTSpace, like
/// the tools that bake normal maps, measures V upward: V is flipped on the
/// way in, so the bitangent `cross(normal, tangent) * w` points up the
/// image — glTF's convention, and the built-in meshes'. A vertex the
/// algorithm leaves without a tangent (a degenerate face with no
/// neighbour) gets any unit vector perpendicular to its normal.
pub(crate) fn generate(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let mut geometry = Triangles {
        positions,
        normals,
        uvs,
        indices,
        tangents: vec![None; positions.len()],
    };
    // The error type has no variants: generation cannot fail.
    if let Err(e) = generate_tangents(&mut geometry) {
        log::warn!("tangents could not be generated: {e}");
    }
    geometry
        .tangents
        .iter()
        .zip(normals)
        .map(|(tangent, normal)| tangent.unwrap_or_else(|| any_tangent(*normal)))
        .collect()
}

struct Triangles<'a> {
    positions: &'a [[f32; 3]],
    normals: &'a [[f32; 3]],
    uvs: &'a [[f32; 2]],
    indices: &'a [u32],
    tangents: Vec<Option<[f32; 4]>>,
}

impl Triangles<'_> {
    fn vertex(&self, face: usize, vert: usize) -> usize {
        self.indices[face * 3 + vert] as usize
    }
}

impl Geometry for Triangles<'_> {
    fn num_faces(&self) -> usize {
        self.indices.len() / 3
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        self.positions[self.vertex(face, vert)]
    }

    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        self.normals[self.vertex(face, vert)]
    }

    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        let [u, v] = self.uvs[self.vertex(face, vert)];
        [u, 1.0 - v]
    }

    fn set_tangent(&mut self, tangent_space: Option<TangentSpace>, face: usize, vert: usize) {
        let vertex = self.vertex(face, vert);
        // A zero or non-finite tangent (degenerate UVs) is no tangent: the
        // vertex keeps any other face's, or gets one perpendicular to its
        // normal, rather than a NaN in the shader.
        if let Some(tangent) = tangent_space.map(|space| space.tangent_encoded()) {
            let [x, y, z, w] = tangent;
            let usable = tangent.iter().all(|c| c.is_finite()) && x * x + y * y + z * z > 1e-12;
            if usable {
                self.tangents[vertex] = Some([x, y, z, w]);
            }
        }
    }
}

/// A unit tangent perpendicular to `normal`, right-handed.
fn any_tangent(normal: [f32; 3]) -> [f32; 4] {
    let axis = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let along = sub(axis, scale(normal, dot(axis, normal)));
    let [x, y, z] = normalize_or(along, [1.0, 0.0, 0.0]);
    [x, y, z, 1.0]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` at unit length, or `fallback` when it has none to scale.
pub(crate) fn normalize_or(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 1e-12 && length.is_finite() {
        scale(v, 1.0 / length)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-4)
    }

    /// A quad facing `normal`, its corners at `positions` with the UVs a
    /// glTF exporter writes, `(0, 0)` top-left.
    fn quad(positions: [[f32; 3]; 4], normal: [f32; 3], uvs: [[f32; 2]; 4]) -> Vec<[f32; 4]> {
        let normals = [normal; 4];
        generate(&positions, &normals, &uvs, &[0, 1, 2, 0, 2, 3])
    }

    #[test]
    fn a_wall_facing_the_viewer_gets_u_along_x_and_a_bitangent_up_the_image() {
        // Top-left, bottom-left, bottom-right, top-right; facing +Z.
        let tangents = quad(
            [
                [-1.0, 1.0, 0.0],
                [-1.0, -1.0, 0.0],
                [1.0, -1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            [0.0, 0.0, 1.0],
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        );
        // The reference: +X along U, and cross(+Z, +X) = +Y is up the
        // image, so w = +1 — the built-in meshes' convention.
        for t in tangents {
            assert!(close(t, [1.0, 0.0, 0.0, 1.0]), "{t:?}");
        }
    }

    #[test]
    fn a_floor_and_its_mirror_image_differ_in_handedness() {
        // A floor facing +Y, the image's top towards −Z.
        let corners = [
            [-1.0, 0.0, -1.0],
            [-1.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, -1.0],
        ];
        let up = [0.0, 1.0, 0.0];
        let tangents = quad(
            corners,
            up,
            [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        );
        // cross(+Y, +X) = −Z, which is up the image: right-handed.
        for t in tangents {
            assert!(close(t, [1.0, 0.0, 0.0, 1.0]), "{t:?}");
        }
        // The image mirrored left to right: U runs along −X, and
        // cross(+Y, −X) = +Z points down the image, so w = −1.
        let mirrored = quad(
            corners,
            up,
            [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
        );
        for t in mirrored {
            assert!(close(t, [-1.0, 0.0, 0.0, -1.0]), "{t:?}");
        }
    }

    #[test]
    fn a_skewed_triangle_matches_the_textbook_tangent() {
        // A triangle in the XY plane whose UVs are sheared: the reference
        // is Lengyel's per-triangle tangent, T = (Δv2·e1 − Δv1·e2) / det,
        // with V measured upward as MikkTSpace does.
        let positions = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [1.0, 1.5, 0.0]];
        let uvs = [[0.1, 0.9], [0.7, 0.8], [0.3, 0.2]];
        let normals = [[0.0, 0.0, 1.0]; 3];
        let tangents = generate(&positions, &normals, &uvs, &[0, 1, 2]);

        let up: Vec<[f32; 2]> = uvs.iter().map(|[u, v]| [*u, 1.0 - v]).collect();
        let e1 = sub(positions[1], positions[0]);
        let e2 = sub(positions[2], positions[0]);
        let (du1, dv1) = (up[1][0] - up[0][0], up[1][1] - up[0][1]);
        let (du2, dv2) = (up[2][0] - up[0][0], up[2][1] - up[0][1]);
        let det = du1 * dv2 - du2 * dv1;
        let t = normalize_or(sub(scale(e1, dv2 / det), scale(e2, dv1 / det)), [0.0; 3]);
        let b = sub(scale(e2, du1 / det), scale(e1, du2 / det));
        let w = if dot(cross([0.0, 0.0, 1.0], t), b) < 0.0 {
            -1.0
        } else {
            1.0
        };
        for got in tangents {
            assert!(close(got, [t[0], t[1], t[2], w]), "{got:?} vs {t:?} {w}");
        }
    }

    #[test]
    fn a_primitive_without_normals_is_unwelded_and_lit_flat() {
        let mut positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let mut uvs = vec![[0.0; 2]; 4];
        // Two triangles sharing an edge, at right angles.
        let mut indices = vec![0, 1, 2, 0, 3, 1];
        let normals = flat_normals(&mut positions, &mut uvs, &mut indices);
        assert_eq!(positions.len(), 6);
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(&normals[..3], &[[0.0, 0.0, 1.0]; 3]);
        assert_eq!(&normals[3..], &[[0.0, 1.0, 0.0]; 3]);
    }

    #[test]
    fn a_vertex_left_without_a_tangent_gets_a_perpendicular_one() {
        let t = any_tangent([0.0, 1.0, 0.0]);
        assert!(close(t, [1.0, 0.0, 0.0, 1.0]));
        let t = any_tangent([1.0, 0.0, 0.0]);
        assert!(dot([t[0], t[1], t[2]], [1.0, 0.0, 0.0]).abs() < 1e-6);
    }
}
