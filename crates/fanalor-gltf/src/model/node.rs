//! A model's node tree, and the cameras and lights its nodes carry.

/// One node: a transform, its children, and what it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// Translation from its parent, metres.
    pub translation: [f32; 3],
    /// Rotation from its parent, a unit quaternion `[x, y, z, w]`.
    pub rotation: [f32; 4],
    /// Scale, along its own axes.
    pub scale: [f32; 3],
    /// Its children, indices into [`Model::nodes`](crate::Model::nodes).
    pub children: Vec<usize>,
    /// The mesh it draws, an index into [`Model::meshes`](crate::Model::meshes).
    pub mesh: Option<usize>,
    /// The camera it carries, an index into [`Model::cameras`](crate::Model::cameras).
    pub camera: Option<usize>,
    /// The light it carries, an index into [`Model::lights`](crate::Model::lights).
    pub light: Option<usize>,
}

/// A camera as glTF describes it. It looks down its node's −Z, +Y up.
#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// How it projects.
    pub projection: Projection,
}

/// A glTF camera's projection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Perspective.
    Perspective {
        /// Vertical field of view, radians.
        yfov: f32,
        /// Near plane, metres.
        znear: f32,
        /// Far plane, metres; `None` is infinite.
        zfar: Option<f32>,
        /// Width over height, when the file fixes one.
        aspect_ratio: Option<f32>,
    },
    /// Orthographic.
    Orthographic {
        /// Half the view's width, metres.
        xmag: f32,
        /// Half the view's height, metres.
        ymag: f32,
        /// Near plane, metres.
        znear: f32,
        /// Far plane, metres.
        zfar: f32,
    },
}

/// A `KHR_lights_punctual` light, in the extension's own units: lux for
/// a directional light, candela for a point or spot. Converting to the
/// engine's `energy` is the importer's (docs/decisions/3d-overview.md, "Light units").
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    /// The name the file gives it, if any.
    pub name: Option<String>,
    /// What kind, and a spot's cone.
    pub kind: LightKind,
    /// Linear RGB.
    pub color: [f32; 3],
    /// Lux (directional) or candela (point, spot).
    pub intensity: f32,
    /// Where its light ends, metres; `None` is unbounded.
    pub range: Option<f32>,
}

/// What kind a [`Light`] is. Each shines down its node's −Z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightKind {
    /// A sun: parallel rays.
    Directional,
    /// Every direction from a point.
    Point,
    /// A cone from a point.
    Spot {
        /// Where the falloff starts, radians from the axis.
        inner_cone_angle: f32,
        /// Where the light ends, radians from the axis.
        outer_cone_angle: f32,
    },
}
