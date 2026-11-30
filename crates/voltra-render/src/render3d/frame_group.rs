//! The main pass's group 0: the frame, its lights and its shadow map.

use super::shadow::ShadowMap3D;
use super::surface::SurfaceLayouts;

/// Group 0 of the main pass: the frame's view and its lights, and `map`'s
/// layers through the comparison sampler — or the stand-in map when there
/// is none, which the light uniform says is not read.
pub(super) fn frame_group(
    device: &wgpu::Device,
    layouts: &SurfaceLayouts,
    frame: &wgpu::Buffer,
    lights: &wgpu::Buffer,
    map: Option<&ShadowMap3D>,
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
        ],
    })
}
