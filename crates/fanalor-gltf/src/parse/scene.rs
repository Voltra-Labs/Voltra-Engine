//! A model's node tree — checked to be a forest — and its cameras and
//! lights.

use gltf::Document;

use crate::error::GltfError;
use crate::limits::Limits;
use crate::model::{Camera, Light, LightKind, Node, Projection};
use crate::warnings::{Ignored, Warnings};

/// Every node, and the roots the model is placed from.
///
/// glTF requires the nodes to form disjoint trees; a file that gives a
/// node two parents, or loops, is refused here, so whoever walks the tree
/// later cannot recurse forever. A tree deeper than
/// [`Limits::node_depth`], or a name longer than
/// [`Limits::node_name_bytes`], is refused too: whatever is kept per node
/// along its path (a scene's record ids, a world matrix) stays bounded.
///
/// Every rotation is a unit quaternion: one that is zero, not a finite
/// number, or recovered from a matrix with a zero scale is the identity,
/// and warned about.
pub(super) fn read_nodes(
    document: &Document,
    limits: &Limits,
    warnings: &mut Warnings,
) -> Result<(Vec<Node>, Vec<usize>), GltfError> {
    let count = document.nodes().len();
    let mut parent: Vec<Option<usize>> = vec![None; count];
    let mut nodes = Vec::with_capacity(count);
    for node in document.nodes() {
        let index = node.index();
        let (translation, rotation, scale) = node.transform().decomposed();
        if translation.iter().chain(&scale).any(|c| !c.is_finite()) {
            return Err(GltfError::Nodes(format!(
                "has node {index} with a transform that is not finite"
            )));
        }
        let rotation = unit_rotation(rotation).unwrap_or_else(|| {
            warnings.note(Ignored::DegenerateRotation);
            [0.0, 0.0, 0.0, 1.0]
        });
        if let Some(name) = node.name().filter(|n| n.len() > limits.node_name_bytes) {
            return Err(GltfError::OverCap {
                what: format!("node {index}'s name"),
                size: name.len() as u64,
                cap: limits.node_name_bytes as u64,
                unit: "bytes",
            });
        }
        let children: Vec<usize> = node.children().map(|c| c.index()).collect();
        for &child in &children {
            if child == index {
                return Err(GltfError::Nodes(format!(
                    "makes node {index} its own child"
                )));
            }
            if let Some(first) = parent[child].replace(index) {
                return Err(GltfError::Nodes(format!(
                    "gives node {child} two parents, nodes {first} and {index}"
                )));
            }
        }
        nodes.push(Node {
            name: node.name().map(str::to_owned),
            translation,
            rotation,
            scale,
            children,
            mesh: node.mesh().map(|m| m.index()),
            camera: node.camera().map(|c| c.index()),
            light: node.light().map(|l| l.index()),
        });
    }

    // With one parent at most each, a node is in a loop exactly when no
    // parentless node reaches it.
    let parentless: Vec<usize> = (0..count).filter(|&n| parent[n].is_none()).collect();
    let mut reached = vec![false; count];
    let mut stack: Vec<(usize, usize)> = parentless.iter().map(|&n| (n, 1)).collect();
    while let Some((n, depth)) = stack.pop() {
        if depth > limits.node_depth {
            return Err(GltfError::OverCap {
                what: format!("the node tree's depth, at node {n}"),
                size: depth as u64,
                cap: limits.node_depth as u64,
                unit: "levels",
            });
        }
        reached[n] = true;
        stack.extend(nodes[n].children.iter().map(|&c| (c, depth + 1)));
    }
    if let Some(looped) = reached.iter().position(|r| !r) {
        return Err(GltfError::Nodes(format!("loops through node {looped}")));
    }

    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    let roots = match scene {
        // Each once, in the scene's order, however often it is listed.
        Some(scene) => {
            let mut listed = vec![false; count];
            scene
                .nodes()
                .map(|n| n.index())
                .filter(|&n| parent[n].is_none() && !std::mem::replace(&mut listed[n], true))
                .collect()
        }
        None => parentless,
    };
    Ok((nodes, roots))
}

/// `rotation` made unit length, or `None` when it has no direction to
/// keep: zero, or not finite.
fn unit_rotation(rotation: [f32; 4]) -> Option<[f32; 4]> {
    let length = rotation.iter().map(|c| c * c).sum::<f32>().sqrt();
    (length.is_finite() && length > 1e-6).then(|| rotation.map(|c| c / length))
}

pub(super) fn read_cameras(document: &Document) -> Vec<Camera> {
    document
        .cameras()
        .map(|camera| Camera {
            name: camera.name().map(str::to_owned),
            projection: match camera.projection() {
                gltf::camera::Projection::Perspective(p) => Projection::Perspective {
                    yfov: p.yfov(),
                    znear: p.znear(),
                    zfar: p.zfar(),
                    aspect_ratio: p.aspect_ratio(),
                },
                gltf::camera::Projection::Orthographic(o) => Projection::Orthographic {
                    xmag: o.xmag(),
                    ymag: o.ymag(),
                    znear: o.znear(),
                    zfar: o.zfar(),
                },
            },
        })
        .collect()
}

pub(super) fn read_lights(document: &Document) -> Vec<Light> {
    let Some(lights) = document.lights() else {
        return Vec::new();
    };
    lights
        .map(|light| Light {
            name: light.name().map(str::to_owned),
            kind: match light.kind() {
                gltf::khr_lights_punctual::Kind::Directional => LightKind::Directional,
                gltf::khr_lights_punctual::Kind::Point => LightKind::Point,
                gltf::khr_lights_punctual::Kind::Spot {
                    inner_cone_angle,
                    outer_cone_angle,
                } => LightKind::Spot {
                    inner_cone_angle,
                    outer_cone_angle,
                },
            },
            color: light.color(),
            intensity: light.intensity(),
            range: light.range(),
        })
        .collect()
}
