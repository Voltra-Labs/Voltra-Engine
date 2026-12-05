//! A directional light's shadow: how it is cut into cascades and biased.

use fanalor_render::render3d::{ShadowSettings3D, MAX_CASCADES};
use serde::{Deserialize, Serialize};

/// The shadow a [`DirectionalLight3D`](crate::DirectionalLight3D) casts,
/// when it has one: Godot's directional shadow settings, Unity's cascade
/// settings, on the light.
///
/// One directional light a view casts shadows — the first, by entity, of
/// those that would; a second is drawn unshadowed, said once. The map's
/// resolution is the project's (`default.render.ron`'s
/// `shadow_resolution`). Every field at its default is not written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shadows3D {
    /// How many slices of the view get a shadow map layer each, 1 to 4:
    /// more is sharper near the eye for more drawing. 3, the default.
    #[serde(
        default = "default_cascades",
        skip_serializing_if = "is_default_cascades"
    )]
    pub cascades: u32,
    /// How far from the eye shadows reach, in metres of view depth; they
    /// fade out over the last tenth. 100, the default (Godot's).
    #[serde(
        default = "default_distance",
        skip_serializing_if = "is_default_distance"
    )]
    pub max_distance: f32,
    /// How far a lit point is moved toward the light before it is
    /// compared, in shadow texels: raise it when a lit surface is speckled
    /// with its own shadow ("acne"), lower it when shadows float off what
    /// casts them ("peter-panning"). 0.5, the default.
    #[serde(default = "default_bias", skip_serializing_if = "is_default_bias")]
    pub bias: f32,
    /// How far a lit point is moved along its surface's normal, in shadow
    /// texels, times the sine of its angle to the light — the cure for
    /// acne on surfaces the light grazes. 2, the default.
    #[serde(
        default = "default_normal_bias",
        skip_serializing_if = "is_default_normal_bias"
    )]
    pub normal_bias: f32,
    /// Where the cascades split, from evenly by distance (0) to evenly by
    /// the log of distance (1): higher keeps more texels near the eye.
    /// 0.75, the default.
    #[serde(default = "default_blend", skip_serializing_if = "is_default_blend")]
    pub split_blend: f32,
}

fn defaults() -> ShadowSettings3D {
    ShadowSettings3D::default()
}

fn default_cascades() -> u32 {
    defaults().cascades
}

fn is_default_cascades(v: &u32) -> bool {
    *v == default_cascades()
}

fn default_distance() -> f32 {
    defaults().max_distance
}

fn is_default_distance(v: &f32) -> bool {
    *v == default_distance()
}

fn default_bias() -> f32 {
    defaults().bias
}

fn is_default_bias(v: &f32) -> bool {
    *v == default_bias()
}

fn default_normal_bias() -> f32 {
    defaults().normal_bias
}

fn is_default_normal_bias(v: &f32) -> bool {
    *v == default_normal_bias()
}

fn default_blend() -> f32 {
    defaults().split_blend
}

fn is_default_blend(v: &f32) -> bool {
    *v == default_blend()
}

impl Default for Shadows3D {
    fn default() -> Self {
        let d = defaults();
        Self {
            cascades: d.cascades,
            max_distance: d.max_distance,
            bias: d.bias,
            normal_bias: d.normal_bias,
            split_blend: d.split_blend,
        }
    }
}

impl Shadows3D {
    /// What the renderer is handed: the numbers as they are, which it
    /// draws kept in range ([`ShadowSettings3D::sanitized`]).
    pub fn settings(&self) -> ShadowSettings3D {
        ShadowSettings3D {
            cascades: self.cascades,
            max_distance: self.max_distance,
            bias: self.bias,
            normal_bias: self.normal_bias,
            split_blend: self.split_blend,
        }
    }

    /// What a value the shadow cannot be drawn with makes of it, if
    /// anything: shown by the inspector, warned about once by the frame.
    pub fn problem(&self) -> Option<&'static str> {
        if !self.max_distance.is_finite() || self.max_distance <= 0.0 {
            Some("its shadow's max_distance is not a positive number; the light casts none")
        } else if self.cascades == 0 || self.cascades as usize > MAX_CASCADES {
            Some("its shadow has 1 to 4 cascades; drawn with the nearest of those")
        } else if !(self.bias.is_finite() && self.bias >= 0.0)
            || !(self.normal_bias.is_finite() && self.normal_bias >= 0.0)
        {
            Some("its shadow's bias is negative or not a number; drawn with 0 or the default")
        } else if !(0.0..=1.0).contains(&self.split_blend) {
            Some("its shadow's split_blend is outside 0 to 1; drawn kept within them")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_write_nothing_and_a_change_reads_back() {
        let shadows = Shadows3D::default();
        assert_eq!(ron::to_string(&shadows).expect("written"), "()");
        assert_eq!(shadows.settings(), ShadowSettings3D::default());
        assert_eq!(shadows.cascades, 3);
        let tuned = Shadows3D {
            cascades: 2,
            max_distance: 40.0,
            bias: 1.0,
            normal_bias: 3.0,
            split_blend: 0.5,
        };
        let text = ron::to_string(&tuned).expect("written");
        assert_eq!(ron::from_str::<Shadows3D>(&text).expect("read"), tuned);
        assert!(tuned.problem().is_none());
    }

    #[test]
    fn a_number_it_cannot_draw_is_said() {
        for broken in [
            Shadows3D {
                max_distance: 0.0,
                ..Shadows3D::default()
            },
            Shadows3D {
                cascades: 5,
                ..Shadows3D::default()
            },
            Shadows3D {
                bias: f32::NAN,
                ..Shadows3D::default()
            },
            Shadows3D {
                normal_bias: -1.0,
                ..Shadows3D::default()
            },
            Shadows3D {
                split_blend: 1.5,
                ..Shadows3D::default()
            },
        ] {
            assert!(broken.problem().is_some(), "{broken:?}");
        }
    }
}
