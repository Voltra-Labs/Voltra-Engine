//! A model's node tree — checked to be a forest — and its cameras and
//! lights.

use gltf::Document;

use crate::error::GltfError;
use crate::model::{Camera, Light, LightKind, Node, Projection};
use crate::warnings::{Ignored, Warnings};

/// Every node, and the roots the model is placed from.
///
/// glTF requires the nodes to form disjoint trees; a file that gives a
/// node two parents, or loops, is refused here, so whoever walks the tree
/// later cannot recurse forever.
pub(super) fn read_nodes(
    document: &Document,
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
        let rotation = if rotation.iter().all(|c| c.is_finite()) {
            rotation
        } else {
            warnings.note(Ignored::DegenerateRotation);
            [0.0, 0.0, 0.0, 1.0]
        };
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
    let mut stack = parentless.clone();
    while let Some(n) = stack.pop() {
        reached[n] = true;
        stack.extend(nodes[n].children.iter().copied());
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
