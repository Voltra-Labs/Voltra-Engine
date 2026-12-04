//! The pick: a few pixels round the pointer drawn through the ID pass and
//! read back a frame later, never waited for.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use super::ids::IdBuffers;
use super::scene::IdScene3D;
use super::window::{PickPixels, PickTexel, PickWindow, PICK_SIDE};
use super::{PICK_FORMAT, PICK_NONE};
use crate::render3d::depth::{DepthTarget, DEPTH_CLEAR};
use crate::render3d::surface::{SurfaceBank, SurfaceLayouts};

/// The readback is free: no pick is in flight.
const FREE: u8 = 0;
/// Copied and asked to map; not mapped yet.
const WAITING: u8 = 1;
/// Mapped: its texels can be read.
const MAPPED: u8 = 2;
/// The map failed: the pick is lost, said once it is collected.
const FAILED: u8 = 3;

/// Bytes a texel: [`PICK_FORMAT`]'s four `u32`s, the first two read.
const TEXEL_BYTES: u32 = 16;

/// A copy's rows are padded to 256 bytes.
const ROW_BYTES: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// A pick that will never come back: its readback would not map, or the
/// device would not poll. What it was drawn round and tagged, so the
/// caller can answer the click as landing on nothing instead of waiting
/// for it for ever.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickLost {
    /// The window the pick was drawn round.
    pub window: PickWindow,
    /// What the caller tagged it with.
    pub tag: u64,
}

/// Draws picks into a [`PICK_SIDE`]² target and reads them back — one in
/// flight at a time. The renderer records one and asks for its map once
/// it is submitted ([`Renderer::pick_3d`](crate::Renderer::pick_3d)), and
/// [`collect`](Self::collect), a frame or more later, answers it without
/// waiting for the GPU.
///
/// The target is the size of the window whatever the view's size: the
/// window's projection is cropped to it ([`PickWindow::crop`]), so a
/// resized view never remakes it and a pick costs the same at 4K.
#[derive(Debug)]
pub struct PickPass3D {
    buffers: IdBuffers,
    target: wgpu::Texture,
    view: wgpu::TextureView,
    depth: DepthTarget,
    readback: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// The window and tag of the pick recorded, until it is collected.
    pending: Option<(PickWindow, u64)>,
    /// Whether the readback was recorded but not yet asked to map.
    unsubmitted: bool,
}

impl PickPass3D {
    /// A pick pass bound against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pick-3d"),
            size: wgpu::Extent3d {
                width: PICK_SIDE,
                height: PICK_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICK_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let readback = readback_buffer(device);
        Self {
            buffers: IdBuffers::new(device, layouts, "pick-3d-frame"),
            target,
            view,
            depth: DepthTarget::new(device, PICK_SIDE, PICK_SIDE),
            readback,
            state: Arc::new(AtomicU8::new(FREE)),
            pending: None,
            unsubmitted: false,
        }
    }

    /// Whether a pick is in flight: recorded and not yet collected.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Records `scene` round `window` into `encoder` through `bank` — the
    /// ID pass's — and the copy of its texels for readback, tagged `tag`.
    /// `true`, then [`submitted`](Self::submitted) once `encoder` is.
    /// `false`, recording nothing, while a pick is in flight or when the
    /// scene's ids are not one an instance (said: a caller bug).
    pub(crate) fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        bank: &mut SurfaceBank,
        scene: &IdScene3D<'_>,
        (window, tag): (PickWindow, u64),
    ) -> bool {
        if self.busy() {
            return false;
        }
        if !scene.is_consistent() {
            log::error!(
                "a pick of {} instances with {} ids; skipped (a caller bug)",
                scene.instances.len(),
                scene.ids.len()
            );
            return false;
        }
        let mut cropped = scene.view;
        cropped.projection = window.crop() * scene.view.projection;
        self.buffers.prepare(device, queue, bank, scene, &cropped);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pick-3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.depth.view(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.buffers.draw(&mut pass, bank, scene);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW_BYTES),
                    rows_per_image: Some(PICK_SIDE),
                },
            },
            wgpu::Extent3d {
                width: PICK_SIDE,
                height: PICK_SIDE,
                depth_or_array_layers: 1,
            },
        );
        self.pending = Some((window, tag));
        self.unsubmitted = true;
        true
    }

    /// Asks for the recorded pick's readback to be mapped, now that the
    /// encoder [`record`](Self::record) wrote into is submitted. Nothing
    /// without one.
    pub(crate) fn submitted(&mut self) {
        if !std::mem::take(&mut self.unsubmitted) {
            return;
        }
        self.state.store(WAITING, Ordering::Release);
        let state = Arc::clone(&self.state);
        self.readback
            .map_async(wgpu::MapMode::Read, .., move |result| {
                state.store(
                    if result.is_ok() { MAPPED } else { FAILED },
                    Ordering::Release,
                );
            });
    }

    /// The pick in flight, once its readback has mapped: its texels and
    /// its tag — or, when it will never come back, that it is lost (said
    /// in the log). Polls the device without waiting; `None` while it is
    /// still on its way, and when there is none.
    ///
    /// A lost pick frees the pass: its readback is made anew, so a map
    /// still pending on the old one can never be mistaken for the next
    /// pick's.
    pub fn collect(&mut self, device: &wgpu::Device) -> Option<Result<PickPixels, PickLost>> {
        let (window, tag) = self.pending?;
        if self.unsubmitted {
            return None;
        }
        if self.state.load(Ordering::Acquire) == WAITING {
            if let Err(e) = device.poll(wgpu::PollType::Poll) {
                log::warn!("polling for a 3D pick failed ({e}); the click lands on nothing");
                return Some(Err(self.lose(device, window, tag)));
            }
        }
        match self.state.load(Ordering::Acquire) {
            MAPPED => {}
            FAILED => {
                log::warn!("a 3D pick's readback would not map; the click lands on nothing");
                return Some(Err(self.lose(device, window, tag)));
            }
            _ => return None,
        }
        let texels = match self.readback.get_mapped_range(..) {
            Ok(view) => read_texels(&view),
            Err(e) => {
                // Said to be mapped and not: never unmapped, made anew.
                log::warn!(
                    "a 3D pick's readback was not mapped ({e:?}); the click lands on nothing"
                );
                return Some(Err(self.lose(device, window, tag)));
            }
        };
        self.readback.unmap();
        self.state.store(FREE, Ordering::Release);
        self.pending = None;
        Some(Ok(PickPixels {
            window,
            tag,
            texels,
        }))
    }

    /// The pick in flight given up: the pass freed, with a readback and
    /// state of its own so the old map's callback, whenever it runs,
    /// touches neither.
    fn lose(&mut self, device: &wgpu::Device, window: PickWindow, tag: u64) -> PickLost {
        self.readback = readback_buffer(device);
        self.state = Arc::new(AtomicU8::new(FREE));
        self.pending = None;
        self.unsubmitted = false;
        PickLost { window, tag }
    }
}

/// The buffer a pick's texels are copied into and mapped from.
fn readback_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pick-3d-readback"),
        size: u64::from(ROW_BYTES) * u64::from(PICK_SIDE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

/// The window's texels out of the padded rows of `bytes`.
fn read_texels(bytes: &[u8]) -> Vec<PickTexel> {
    let mut texels = Vec::with_capacity((PICK_SIDE * PICK_SIDE) as usize);
    for y in 0..PICK_SIDE {
        let start = (y * ROW_BYTES) as usize;
        let row = bytes
            .get(start..start + (PICK_SIDE * TEXEL_BYTES) as usize)
            .unwrap_or(&[]);
        for texel in row.as_chunks::<16>().0 {
            let [i0, i1, i2, i3, d0, d1, d2, d3, ..] = *texel;
            texels.push(PickTexel {
                id: u32::from_le_bytes([i0, i1, i2, i3]),
                depth: f32::from_bits(u32::from_le_bytes([d0, d1, d2, d3])),
            });
        }
    }
    pad(&mut texels);
    texels
}

/// `texels` made the window's count: a short read (never, with the buffer
/// sized as it is) is nothing drawn.
fn pad(texels: &mut Vec<PickTexel>) {
    texels.resize(
        (PICK_SIDE * PICK_SIDE) as usize,
        PickTexel {
            id: PICK_NONE,
            depth: 0.0,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texels_are_read_out_of_padded_rows() {
        let mut bytes = vec![0u8; (ROW_BYTES * PICK_SIDE) as usize];
        // Row 2, column 1: id 42 at depth 0.75.
        let at = (2 * ROW_BYTES + TEXEL_BYTES) as usize;
        bytes[at..at + 4].copy_from_slice(&42u32.to_le_bytes());
        bytes[at + 4..at + 8].copy_from_slice(&0.75f32.to_bits().to_le_bytes());
        let texels = read_texels(&bytes);
        assert_eq!(texels.len(), (PICK_SIDE * PICK_SIDE) as usize);
        let texel = texels[(2 * PICK_SIDE + 1) as usize];
        assert_eq!((texel.id, texel.depth), (42, 0.75));
        assert_eq!(texels.iter().filter(|t| t.id != PICK_NONE).count(), 1);
    }
}
