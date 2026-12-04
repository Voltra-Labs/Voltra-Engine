//! The 3D pass: views, meshes and instances drawn depth-tested — the twin
//! of the 2D sprite pass, beside it rather than inside it.
//!
//! **2D is never 3D with z = 0.** Nothing here is reached by the 2D path:
//! the sprite pass keeps no depth buffer and `Vertex2D` stays 2D. A 3D
//! camera draws through [`Pass3D`]: reversed Z into a `Depth32Float`
//! target, every instance of a mesh in one instanced draw, culled on the
//! CPU against the view's [`Frustum`] by the scene side's draw list, each
//! through its [`SurfaceMaterial3D`] — glTF's metallic-roughness inputs lit
//! by Filament's BRDF under the frame's directional lights, one of them
//! casting cascaded shadows ([`ShadowCascades3D`]), the point and spot
//! lights of each instance's list and an ambient, fogged, a sky drawn
//! behind ([`Lighting3D`]).

mod bounds;
mod depth;
mod exposure;
mod frame_group;
mod frustum;
mod grid;
mod hdr;
mod instance;
mod instance_buffer;
mod lighting;
mod mesh;
mod mesh_data;
mod pass;
pub mod pick;
mod scene;
mod shadow;
mod sky;
mod sky_light;
pub mod surface;
mod targets;
mod tonemap;
mod vertex;
mod view;
mod winding;

pub use bounds::Aabb3;
pub use depth::{DepthTarget, DEPTH_CLEAR, DEPTH_COMPARE, DEPTH_FORMAT};
pub use exposure::{
    AdaptedExposure3D, AutoExposurePass, AutoSettings, Exposure3D, EV100_OF_LOG_ENERGY,
    EXPOSURE_FORMAT, LUMINANCE_SIZE, PHOTOMETRIC_K,
};
pub use frustum::Frustum;
pub use grid::Grid3D;
pub use hdr::{Hdr3D, HdrDegraded};
pub use instance::{Instance3D, InstanceRefused};
pub use lighting::{
    distance_attenuation, DirectionalLight, Fog, FrameUniform3D, LightList3D, Lighting3D,
    LightsUniform3D, PunctualLight, Sky3D, SkyGradient, SkyLight3D, SpotCone, LIGHTS_PER_INSTANCE,
    MAX_DIRECTIONAL, MAX_PUNCTUAL, MIN_DISTANCE_SQUARED,
};
pub use mesh::Mesh3D;
pub use mesh_data::{MeshData3D, MeshDataError};
pub use pass::Pass3D;
pub use pick::{
    unproject, IdScene3D, Outline3D, OutlinePass3D, PickLost, PickPass3D, PickPixels, PickTexel,
    PickWindow, MASK_FORMAT, PICK_FORMAT, PICK_NONE,
};
pub use scene::{Look3D, MeshDraw3D, Overlay3D, Scene3D};
pub use shadow::{
    cascade_splits, Cascade3D, ShadowCascades3D, ShadowCasters3D, ShadowDrawn, ShadowMap3D,
    ShadowPass3D, ShadowSettings3D, KEEP_IDLE_SHOTS, MAX_CASCADES, MIN_SHADOW_RESOLUTION,
    SHADOW_CLEAR, SHADOW_DEPTH_COMPARE, SHADOW_FORMAT, SHADOW_SAMPLE_COMPARE,
};
pub use sky_light::{
    brdf_table, cube_mips, dfg, face_direction, half, mip_roughness, BrdfTable, EnvironmentMap3D,
    Panorama, PanoramaError, Prefilter, SkyIrradiance, SkyLayouts, BRDF_TABLE_FORMAT,
    BRDF_TABLE_SIZE, PANORAMA_FORMAT, PREFILTER_SAMPLES, PROJECTION_WIDTH,
};
pub use surface::{
    compose_surface, AlphaClass, AlphaMode, CustomImage, CustomShading, StandardSurface,
    SurfaceBank, SurfaceKey, SurfaceLayouts, SurfaceLighting, SurfaceMaterial3D, SurfacePass,
    SurfaceShader, SurfaceTextures, SurfaceVertex, TextureSpace, UvTransform, CUSTOM_TEXTURES,
};
pub use targets::Targets3D;
pub use tonemap::Tonemap;
pub use vertex::Vertex3D;
pub use view::View3D;
pub use winding::Winding;
