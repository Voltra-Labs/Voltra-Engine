//! A model's meshes: each primitive's attributes read, its triangles
//! listed and checked, and what it lacks made.

use gltf::mesh::{Mode, Semantic};
use gltf::Document;

use crate::accessor::{read_floats, read_indices};
use crate::budget::Budget;
use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{Mesh, Primitive};
use crate::tangents::{flat_normals, generate, normalize_or};
use crate::warnings::{Ignored, Warnings};

pub(super) fn read_all(
    document: &Document,
    buffers: &[Vec<u8>],
    limits: &Limits,
    budget: &mut Budget,
    warnings: &mut Warnings,
) -> Result<Vec<Mesh>, GltfError> {
    document
        .meshes()
        .map(|mesh| {
            let mut primitives = Vec::with_capacity(mesh.primitives().len());
            for primitive in mesh.primitives() {
                let reader = Reader {
                    buffers,
                    limits,
                    budget: &mut *budget,
                    warnings: &mut *warnings,
                };
                if let Some(read) = read_primitive(&primitive, mesh.index(), reader)? {
                    primitives.push(read);
                }
            }
            Ok(Mesh {
                name: mesh.name().map(str::to_owned),
                primitives,
            })
        })
        .collect()
}

/// What reading a primitive draws on: the buffers, the caps, the running
/// totals, and the warnings.
struct Reader<'a> {
    buffers: &'a [Vec<u8>],
    limits: &'a Limits,
    budget: &'a mut Budget,
    warnings: &'a mut Warnings,
}

/// One primitive, or `None` when it is not triangles or has no vertices
/// (left out, warned about).
///
/// Every count is charged against the running totals before what it asks
/// for is allocated: the vertices `POSITION` names (every other attribute
/// must match it, checked from the JSON before it is read), the indices
/// read or made, a strip's or fan's list, and the vertices unwelding for
/// flat normals makes.
fn read_primitive(
    primitive: &gltf::Primitive<'_>,
    mesh: usize,
    reader: Reader<'_>,
) -> Result<Option<Primitive>, GltfError> {
    let Reader {
        buffers,
        limits,
        budget,
        warnings,
    } = reader;
    let index = primitive.index();
    let refuse = |reason: String| GltfError::Primitive {
        mesh,
        primitive: index,
        reason,
    };
    let mode = primitive.mode();
    if !matches!(
        mode,
        Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan
    ) {
        warnings.note(Ignored::NotTriangles);
        return Ok(None);
    }
    for (semantic, _) in primitive.attributes() {
        match semantic {
            Semantic::Colors(_) => warnings.note(Ignored::Colors),
            Semantic::TexCoords(set) if set > 0 => warnings.note(Ignored::ExtraTexCoords),
            Semantic::Joints(_) | Semantic::Weights(_) => warnings.note(Ignored::Skins),
            _ => {}
        }
    }
    if primitive.morph_targets().len() > 0 {
        warnings.note(Ignored::MorphTargets);
    }

    let positions = primitive
        .get(&Semantic::Positions)
        .ok_or_else(|| refuse("it has no POSITION".to_owned()))?;
    budget.vertices.take(positions.count())?;
    let mut positions = read_floats::<3>(&positions, buffers, limits)?;
    let count = positions.len();
    if count == 0 {
        warnings.note(Ignored::EmptyPrimitive);
        return Ok(None);
    }
    if let Some(at) = positions
        .iter()
        .position(|p| p.iter().any(|c| !c.is_finite()))
    {
        return Err(refuse(format!("position {at} is not a finite number")));
    }
    // Each attribute's count against POSITION's, from the JSON, before a
    // byte of it is read: an attribute is never larger than the vertices
    // already charged.
    let attribute = |semantic: Semantic, name: &str| match primitive.get(&semantic) {
        Some(a) if a.count() != count => Err(refuse(format!(
            "{name} has {} elements; POSITION has {count}",
            a.count()
        ))),
        found => Ok(found),
    };
    let normals = match attribute(Semantic::Normals, "NORMAL")? {
        Some(a) => Some(read_floats::<3>(&a, buffers, limits)?),
        None => None,
    };
    let uvs = match attribute(Semantic::TexCoords(0), "TEXCOORD_0")? {
        Some(a) => {
            let mut uvs = read_floats::<2>(&a, buffers, limits)?;
            for uv in &mut uvs {
                if !(uv[0].is_finite() && uv[1].is_finite()) {
                    *uv = [0.0; 2];
                    warnings.note(Ignored::NonFiniteUvs);
                }
            }
            Some(uvs)
        }
        None => None,
    };
    let tangents = match attribute(Semantic::Tangents, "TANGENT")? {
        Some(a) => Some(read_floats::<4>(&a, buffers, limits)?),
        None => None,
    };

    let listed = match primitive.indices() {
        Some(accessor) => {
            budget.indices.take(accessor.count())?;
            read_indices(&accessor, buffers, limits)?
        }
        None => {
            budget.indices.take(count)?;
            (0..count as u32).collect()
        }
    };
    if let Some(&bad) = listed.iter().find(|&&i| i as usize >= count) {
        return Err(GltfError::IndexOutOfRange {
            mesh,
            primitive: index,
            index: bad,
            vertices: count,
        });
    }
    let mut indices = match mode {
        Mode::TriangleStrip | Mode::TriangleFan => {
            // Three indices a triangle, where the strip or fan shared them.
            budget
                .indices
                .take(listed.len().saturating_sub(2).saturating_mul(3))?;
            if mode == Mode::TriangleStrip {
                strip_to_list(&listed)
            } else {
                fan_to_list(&listed)
            }
        }
        _ => listed,
    };
    if indices.is_empty() || indices.len() % 3 != 0 {
        return Err(refuse(format!(
            "its {} indices are not whole triangles",
            indices.len()
        )));
    }

    let mut uvs = uvs.unwrap_or_else(|| vec![[0.0; 2]; count]);
    let (normals, tangents) = match normals {
        Some(normals) => {
            let normals: Vec<[f32; 3]> = normals
                .into_iter()
                .map(|n| normalize_or(n, [0.0, 1.0, 0.0]))
                .collect();
            let tangents = match tangents {
                Some(t) => t.into_iter().map(unit_tangent).collect(),
                None => generate(&positions, &normals, &uvs, &indices),
            };
            (normals, tangents)
        }
        // No normals: flat ones, which unwelds the vertices, so any
        // tangents the file gave no longer line up and are made again.
        None => {
            budget.vertices.take(indices.len())?;
            let normals = flat_normals(&mut positions, &mut uvs, &mut indices);
            let tangents = generate(&positions, &normals, &uvs, &indices);
            (normals, tangents)
        }
    };
    Ok(Some(Primitive {
        index,
        positions,
        normals,
        uvs,
        tangents,
        indices,
        material: primitive.material().index(),
    }))
}

/// A file's tangent at unit length with `w` exactly ±1.
fn unit_tangent(t: [f32; 4]) -> [f32; 4] {
    let [x, y, z] = normalize_or([t[0], t[1], t[2]], [1.0, 0.0, 0.0]);
    let w = if t[3] < 0.0 { -1.0 } else { 1.0 };
    [x, y, z, w]
}

/// A triangle strip as a list, every other triangle's winding flipped
/// back to counter-clockwise.
fn strip_to_list(strip: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(strip.len().saturating_sub(2) * 3);
    for i in 0..strip.len().saturating_sub(2) {
        if i % 2 == 0 {
            out.extend([strip[i], strip[i + 1], strip[i + 2]]);
        } else {
            out.extend([strip[i + 1], strip[i], strip[i + 2]]);
        }
    }
    out
}

/// A triangle fan as a list.
fn fan_to_list(fan: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(fan.len().saturating_sub(2) * 3);
    for i in 1..fan.len().saturating_sub(1) {
        out.extend([fan[0], fan[i], fan[i + 1]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_and_fans_become_counter_clockwise_lists() {
        assert_eq!(strip_to_list(&[0, 1, 2, 3]), vec![0, 1, 2, 2, 1, 3]);
        assert_eq!(fan_to_list(&[0, 1, 2, 3]), vec![0, 1, 2, 0, 2, 3]);
        assert!(strip_to_list(&[0, 1]).is_empty());
        assert!(fan_to_list(&[0]).is_empty());
    }
}
