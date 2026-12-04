//! A model's sub-assets by label: `crate.glb#Mesh0/Primitive0`,
//! `crate.glb#Material0`, `crate.glb#Image0` — Bevy's labelled-asset
//! shape, the index the file gives each part.

use std::fmt;

use crate::path::AssetPath;

/// Which part of a model a sub-asset path names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelLabel {
    /// A mesh's primitive: what a `MeshInstance3D` draws.
    Primitive {
        /// The mesh's index in the file.
        mesh: usize,
        /// The primitive's index within its mesh.
        primitive: usize,
    },
    /// A material: a surface material.
    Material(usize),
    /// An image: a texture.
    Image(usize),
}

impl fmt::Display for ModelLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Primitive { mesh, primitive } => write!(f, "Mesh{mesh}/Primitive{primitive}"),
            Self::Material(n) => write!(f, "Material{n}"),
            Self::Image(n) => write!(f, "Image{n}"),
        }
    }
}

impl ModelLabel {
    /// The sub-asset path of this part of the model at `file`.
    pub fn path(self, file: &AssetPath) -> AssetPath {
        AssetPath::new(&format!("{}#{self}", file.as_str()))
            .expect("a valid path with `#` and a label of letters, digits and `/` stays valid")
    }

    /// The label `text` spells, if it spells one.
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(rest) = text.strip_prefix("Mesh") {
            let (mesh, primitive) = rest.split_once("/Primitive")?;
            return Some(Self::Primitive {
                mesh: index(mesh)?,
                primitive: index(primitive)?,
            });
        }
        if let Some(n) = text.strip_prefix("Material") {
            return index(n).map(Self::Material);
        }
        text.strip_prefix("Image").and_then(index).map(Self::Image)
    }

    /// The model file and label of a sub-asset path, when it is one:
    /// `models/crate.glb#Mesh0/Primitive0` → (`models/crate.glb`,
    /// `Mesh0/Primitive0`). A file whose own name holds `#` still splits
    /// right: the label is after the last one.
    pub fn split(path: &AssetPath) -> Option<(AssetPath, Self)> {
        let (file, label) = path.as_str().rsplit_once('#')?;
        let label = Self::parse(label)?;
        let file = AssetPath::new(file).ok()?;
        crate::watch::is_model(file.as_str()).then_some((file, label))
    }
}

/// Decimal digits, no sign, no leading `+`: `0`, `12`.
fn index(text: &str) -> Option<usize> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(raw: &str) -> AssetPath {
        AssetPath::new(raw).expect("a path")
    }

    #[test]
    fn a_label_round_trips_through_its_path() {
        let file = path("models/crate.glb");
        for label in [
            ModelLabel::Primitive {
                mesh: 0,
                primitive: 2,
            },
            ModelLabel::Material(3),
            ModelLabel::Image(11),
        ] {
            let sub = label.path(&file);
            assert_eq!(ModelLabel::split(&sub), Some((file.clone(), label)));
        }
        assert_eq!(
            ModelLabel::Primitive {
                mesh: 1,
                primitive: 0
            }
            .path(&file)
            .as_str(),
            "models/crate.glb#Mesh1/Primitive0"
        );
    }

    #[test]
    fn what_is_not_a_model_label_does_not_split() {
        for raw in [
            "models/crate.glb",
            "models/crate.glb#Mesh0",
            "models/crate.glb#Mesh/Primitive0",
            "models/crate.glb#Material+1",
            "models/crate.glb#Thing0",
            "textures/a.png#Image0",
        ] {
            assert_eq!(ModelLabel::split(&path(raw)), None, "{raw}");
        }
        let odd = path("models/a#b.gltf#Material0");
        assert_eq!(
            ModelLabel::split(&odd),
            Some((path("models/a#b.gltf"), ModelLabel::Material(0)))
        );
    }
}
