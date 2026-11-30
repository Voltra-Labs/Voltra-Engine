//! The shadow pass's bank: the same variants, drawn into a cascade's
//! depth against the shadow frame's layout.

use std::collections::{HashMap, HashSet};

use super::super::key::SurfacePass;
use super::super::layouts::SurfaceLayouts;
use super::super::shader::SurfaceShader;
use super::SurfaceBank;

impl SurfaceBank {
    /// A bank of the shadow pass's pipelines ([`SurfacePass::Shadow`]),
    /// drawing a cascade's depth against `layouts`' shadow frame.
    pub fn shadow(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("surface-3d-shadow-layout"),
            bind_group_layouts: &[Some(&layouts.shadow_frame), Some(&layouts.material)],
            immediate_size: 0,
        });
        Self {
            pass: SurfacePass::Shadow,
            layout,
            format: crate::render3d::shadow::SHADOW_FORMAT,
            samples: 1,
            standard: SurfaceShader::standard(),
            modules: HashMap::new(),
            pipelines: HashMap::new(),
            broken: HashSet::new(),
        }
    }
}
