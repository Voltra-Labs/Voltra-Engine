//! A sky that lights: a panorama's image-based light — its diffuse
//! irradiance as nine spherical-harmonic coefficients on the CPU, its
//! specular as a cube prefiltered by GGX into its mips on the GPU, read
//! through a split-sum BRDF table made once per renderer (docs/decisions/3d-overview.md,
//! "Lights, shadows and the environment", stage 141).

mod brdf_table;
pub mod half;
mod irradiance;
mod layouts;
mod map;
mod panorama;
mod prefilter;

pub use brdf_table::{brdf_table, dfg, BrdfTable, BRDF_TABLE_FORMAT, BRDF_TABLE_SIZE};
pub use irradiance::{SkyIrradiance, PROJECTION_WIDTH};
pub use layouts::SkyLayouts;
pub use map::{EnvironmentMap3D, PANORAMA_FORMAT};
pub use panorama::{Panorama, PanoramaError};
pub use prefilter::{cube_mips, face_direction, mip_roughness, Prefilter, PREFILTER_SAMPLES};
