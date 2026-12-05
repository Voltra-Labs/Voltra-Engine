//! What a file holds that is ignored, counted by kind, so a model with a
//! thousand coloured primitives warns once rather than a thousand times.

use std::collections::BTreeMap;

/// Something a file may hold that is read past.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Ignored {
    /// `COLOR_0` (and any further colour set).
    Colors,
    /// `TEXCOORD_1` or a later set.
    ExtraTexCoords,
    /// A texture reading a UV set other than 0.
    TextureTexCoord,
    /// Morph targets.
    MorphTargets,
    /// `JOINTS_0` / `WEIGHTS_0`, skins.
    Skins,
    /// Animations.
    Animations,
    /// Points and lines.
    NotTriangles,
    /// A primitive with no vertices.
    EmptyPrimitive,
    /// A material whose textures carry different `KHR_texture_transform`s.
    MixedUvTransforms,
    /// A node with no rotation to keep: a zero or non-finite quaternion,
    /// or a matrix with a zero scale.
    DegenerateRotation,
    /// A `TEXCOORD_0` that is not a finite number.
    NonFiniteUvs,
    /// A material factor outside its range, or not a finite number.
    OutOfRangeFactors,
}

impl Ignored {
    fn describe(self) -> &'static str {
        match self {
            Self::Colors => "COLOR_0 vertex colours are ignored: a vertex carries no colour",
            Self::ExtraTexCoords => {
                "TEXCOORD_1 and later UV sets are ignored: a vertex carries one UV set"
            }
            Self::TextureTexCoord => {
                "textures reading a UV set other than 0 read TEXCOORD_0 instead"
            }
            Self::MorphTargets => "morph targets are ignored: the base shape is drawn",
            Self::Skins => {
                "skins and their JOINTS_0/WEIGHTS_0 are not read yet: the bind pose is drawn"
            }
            Self::Animations => "animations are not read yet",
            Self::NotTriangles => "points and lines are not drawn: those primitives are left out",
            Self::EmptyPrimitive => "primitives with no vertices are left out",
            Self::MixedUvTransforms => {
                "materials whose textures carry different KHR_texture_transforms use the \
                 base colour texture's for every texture"
            }
            Self::DegenerateRotation => {
                "nodes whose rotation is zero, not a finite number, or lost to a matrix's \
                 zero scale are not rotated"
            }
            Self::NonFiniteUvs => "TEXCOORD_0 values that are not finite numbers are read as 0",
            Self::OutOfRangeFactors => {
                "material factors outside their range are clamped into it, and ones that are \
                 not finite numbers read as their default"
            }
        }
    }
}

/// Counts of [`Ignored`] things, said once each.
#[derive(Debug, Default)]
pub(crate) struct Warnings {
    counts: BTreeMap<Ignored, usize>,
}

impl Warnings {
    /// One more of `what`.
    pub(crate) fn note(&mut self, what: Ignored) {
        *self.counts.entry(what).or_default() += 1;
    }

    /// One line per kind noted, with how often.
    pub(crate) fn into_lines(self) -> Vec<String> {
        self.counts
            .into_iter()
            .map(|(what, count)| format!("{} ({count}×)", what.describe()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_said_once_with_its_count() {
        let mut warnings = Warnings::default();
        for _ in 0..1000 {
            warnings.note(Ignored::Colors);
        }
        warnings.note(Ignored::MorphTargets);
        let lines = warnings.into_lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("COLOR_0") && lines[0].ends_with("(1000×)"));
    }
}
