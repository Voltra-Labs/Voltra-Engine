//! What the shadow tests share: a ground, bodies that cast on it, a sun
//! with its cascades fitted to the view, and the shadow map read back.

use super::surface::WHITE;
use super::*;
use fanalor_render::render3d::{
    DirectionalLight, ShadowCascades3D, ShadowCasters3D, ShadowSettings3D, MAX_CASCADES,
};

/// Something drawn: a mesh, its material, its instances, and whether they
/// cast.
pub struct Body<'a> {
    pub mesh: &'a Mesh3D,
    pub material: &'a SurfaceMaterial3D,
    pub instances: Vec<Instance3D>,
    pub casts: bool,
}

/// A white lit standard surface.
pub fn white(renderer: &mut Renderer) -> SurfaceMaterial3D {
    renderer.surface_material(&StandardSurface::DEFAULT, &SurfaceTextures::NONE)
}

/// A square of `half` metres facing up, at height `y`, centred at `x`, `z`.
pub fn ground(at: Vec3, half: f32) -> Instance3D {
    instance(
        at,
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        half,
        WHITE,
    )
}

/// A sun travelling along `direction`, an ambient of 0.05, casting
/// `settings`' shadow over `view` in a `resolution`² map — `None`
/// settings for no shadow.
pub fn sun(
    direction: Vec3,
    view: &View3D,
    settings: Option<ShadowSettings3D>,
    resolution: u32,
) -> Lighting3D {
    let mut lighting = Lighting3D::sun(
        DirectionalLight {
            direction,
            color: [1.0; 3],
            energy: 1.0,
        },
        [0.05; 3],
    );
    lighting.shadow =
        settings.and_then(|s| ShadowCascades3D::fit(view, 0, direction, &s, resolution));
    lighting
}

/// A camera straight down from `height` over `x`, `z`, `half` metres to
/// each side, seeing 20 m deep: screen up is world −Z.
pub fn top_down(x: f32, z: f32, height: f32, half: f32) -> View3D {
    View3D::orthographic(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            Vec3::new(x, height, z),
        ),
        half,
        1.0,
        0.1,
        20.0,
    )
}

/// `bodies` through `view`, lit by `lighting`, every casting body casting
/// into every cascade: `size`² pixels read back.
pub fn shot(
    gpu: &mut Gpu,
    size: u32,
    view: View3D,
    lighting: Lighting3D,
    bodies: &[Body<'_>],
) -> Vec<[u8; 4]> {
    let mut instances = Vec::new();
    let mut draws = Vec::new();
    for body in bodies {
        let start = instances.len() as u32;
        instances.extend(body.instances.iter().copied());
        draws.push(MeshDraw3D {
            mesh: body.mesh,
            material: body.material,
            instances: start..instances.len() as u32,
            winding: Winding::CounterClockwise,
        });
    }
    let count = lighting.shadow.as_ref().map_or(0, |s| s.cascades.len());
    let mut casters = Vec::new();
    let mut caster_draws = Vec::new();
    let mut cascades: [std::ops::Range<u32>; MAX_CASCADES] = Default::default();
    for range in cascades.iter_mut().take(count) {
        let first = caster_draws.len() as u32;
        for body in bodies.iter().filter(|b| b.casts) {
            let start = casters.len() as u32;
            casters.extend(body.instances.iter().copied());
            caster_draws.push(MeshDraw3D {
                mesh: body.mesh,
                material: body.material,
                instances: start..casters.len() as u32,
                winding: Winding::CounterClockwise,
            });
        }
        *range = first..caster_draws.len() as u32;
    }
    let format = gpu.renderer.context().format();
    let target = RenderTarget::new(&gpu.device, "shadow", format, size, size, Filter::Linear);
    let scene = Scene3D {
        view,
        instances: &instances,
        draws: &draws,
        clear: CLEAR,
        lighting,
        time: 0.0,
        casters: ShadowCasters3D {
            instances: &casters,
            draws: &caster_draws,
            cascades,
        },
        environment: None,
        overlay: fanalor_render::render3d::Overlay3D::NONE,
    };
    gpu.renderer
        .render_3d_into(&target, &scene, &Look3D::NEUTRAL, Layer::EMPTY);
    read_rgba8(&gpu.device, &gpu.queue, target.texture(), size, size)
        .as_chunks::<4>()
        .0
        .to_vec()
}

/// Layer `layer` of the last shot's shadow map, each depth's bits.
pub fn shadow_layer(gpu: &Gpu, layer: u32) -> Vec<u32> {
    let map = gpu.renderer.shadow_map_3d().expect("a shadow was drawn");
    let side = map.resolution();
    let row = side * 4;
    assert_eq!(row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0, "a side of 64s");
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow-readback"),
        size: u64::from(row) * u64::from(side),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: map.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::DepthOnly,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(side),
            },
        },
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(encoder.finish()));
    let (sent, mapped) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sent.send(result);
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the readback is waited for");
    mapped.recv().expect("answered").expect("mapped");
    let view = buffer.get_mapped_range(..).expect("mapped range");
    view.as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}

/// The pixel's brightness: its green, which white light on white keeps.
pub fn level(p: [u8; 4]) -> i32 {
    i32::from(p[1])
}

/// How many of `shadowed`'s pixels are darker than `lit`'s by more than
/// `by` levels, among those `lit` drew (not the clear).
pub fn darker(lit: &[[u8; 4]], shadowed: &[[u8; 4]], by: i32) -> (usize, usize) {
    let drawn: Vec<(&[u8; 4], &[u8; 4])> = lit
        .iter()
        .zip(shadowed)
        .filter(|(l, _)| level(**l) > 0)
        .collect();
    let dark = drawn
        .iter()
        .filter(|(l, s)| level(**l) - level(**s) > by)
        .count();
    (dark, drawn.len())
}

pub const SIZE: u32 = 256;
/// The top-down camera's view: over x = −1.5, 2 m to each side.
pub const CENTER_X: f32 = -1.5;
pub const HALF: f32 = 2.0;

pub fn one_cascade() -> ShadowSettings3D {
    ShadowSettings3D {
        cascades: 1,
        max_distance: 30.0,
        ..ShadowSettings3D::default()
    }
}

/// The world x of pixel column `px` of the top-down shot, and z of row
/// `py`.
pub fn world_of(p: f32) -> f32 {
    -HALF + (p + 0.5) * (2.0 * HALF / SIZE as f32)
}

/// Where along `levels` (pixel centres at `world(i)`) brightness first
/// falls below `threshold` from `from`, and where it rises again: the
/// crossings, interpolated between pixels.
pub fn crossings(levels: &[i32], threshold: f32, world: impl Fn(usize) -> f32) -> (f32, f32) {
    let cross = |i: usize| {
        let (a, b) = (levels[i - 1] as f32, levels[i] as f32);
        let t = (threshold - a) / (b - a);
        world(i - 1) + (world(i) - world(i - 1)) * t
    };
    let fall = (1..levels.len())
        .find(|&i| (levels[i] as f32) < threshold && (levels[i - 1] as f32) >= threshold)
        .expect("a shadow's edge");
    let rise = (fall + 1..levels.len())
        .find(|&i| (levels[i] as f32) >= threshold && (levels[i - 1] as f32) < threshold)
        .expect("its far edge");
    (cross(fall), cross(rise))
}

pub fn looking_down() -> View3D {
    View3D::perspective(
        Affine3A::from_rotation_translation(
            Quat::from_rotation_x(-(2.0f32 / 5.0).atan()),
            Vec3::new(0.0, 2.0, 5.0),
        ),
        60f32.to_radians(),
        1.0,
        0.1,
        None,
    )
}
