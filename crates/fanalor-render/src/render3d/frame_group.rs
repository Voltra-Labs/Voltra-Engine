//! The main pass's group 0: the frame, its lights, its shadow map and its
//! sky's light.

use super::shadow::ShadowMap3D;
use super::sky_light::EnvironmentMap3D;
use super::surface::SurfaceLayouts;

/// Group 0 of the main pass: the frame's view and its lights, `map`'s
/// layers through the comparison sampler, and `sky`'s prefiltered cube
/// beside the BRDF table — the stand-in map or cube where there is none,
/// which the light uniform says is not read.
pub(super) fn frame_group(
    device: &wgpu::Device,
    layouts: &SurfaceLayouts,
    frame: &wgpu::Buffer,
    lights: &wgpu::Buffer,
    map: Option<&ShadowMap3D>,
    sky: Option<&EnvironmentMap3D>,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame-3d"),
        layout: &layouts.frame,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: lights.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(
                    map.map_or(&layouts.no_shadow, ShadowMap3D::array),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&layouts.shadow_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(
                    sky.map_or(&layouts.sky.no_cube, EnvironmentMap3D::cube_view),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(layouts.sky.table.view()),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(&layouts.sky.sampler),
            },
        ],
    })
}
