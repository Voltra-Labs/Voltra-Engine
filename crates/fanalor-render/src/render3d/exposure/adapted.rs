//! One eye's adapted exposure: two 1 × 1 targets the adaptation walks
//! between, and reading it back for a readout.

use std::sync::{Arc, Mutex};

use crate::render3d::half::from_f16;

/// The adapted exposure's format: EV100 split into a coarse eighth (red)
/// and the rest (green), alpha 1 once written. Half floats, drawable
/// wherever the 3D target is.
pub const EXPOSURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The two 1 × 1 targets one camera's exposure adapts in: each frame reads
/// one and writes the other, so a pass never samples what it draws into.
/// Read by the tone curve with no CPU readback.
#[derive(Debug)]
pub struct AdaptedExposure3D {
    targets: [(wgpu::Texture, wgpu::TextureView); 2],
    /// Which target holds the latest exposure.
    latest: usize,
    /// What the last readout read, if any, and whether one is in flight.
    readout: Readout,
}

#[derive(Debug, Default)]
struct Readout {
    /// The buffer a copy waits in, while one is in flight.
    pending: Option<wgpu::Buffer>,
    /// Set by the map's callback: whether the buffer is readable.
    mapped: Arc<Mutex<Option<bool>>>,
    /// The last EV100 read.
    last: Option<f32>,
}

impl AdaptedExposure3D {
    /// Two unwritten targets: the first frame starts at its metered
    /// exposure.
    pub fn new(device: &wgpu::Device) -> Self {
        let target = |label| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: EXPOSURE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            (texture, view)
        };
        Self {
            targets: [target("exposure-a"), target("exposure-b")],
            latest: 0,
            readout: Readout::default(),
        }
    }

    /// The target holding the latest exposure: what the tone curve reads.
    pub fn latest(&self) -> &wgpu::TextureView {
        &self.targets[self.latest].1
    }

    /// The latest target to read from and the other to write into.
    pub(super) fn pair(&self) -> (&wgpu::TextureView, &wgpu::TextureView) {
        (
            &self.targets[self.latest].1,
            &self.targets[1 - self.latest].1,
        )
    }

    /// After a frame wrote the other target: it is the latest now.
    pub(super) fn swap(&mut self) {
        self.latest = 1 - self.latest;
    }

    /// The EV100 last read back, without waiting: each call collects a copy
    /// that has arrived and starts the next — a readout a frame or two
    /// behind, for a display. `None` until the first arrives.
    pub fn readout(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<f32> {
        if let Some(buffer) = &self.readout.pending {
            let _ = device.poll(wgpu::PollType::Poll);
            let state = *self
                .readout
                .mapped
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match state {
                Some(true) => {
                    self.readout.last = mapped_ev(buffer).or(self.readout.last);
                    buffer.unmap();
                    self.readout.pending = None;
                }
                Some(false) => self.readout.pending = None,
                None => return self.readout.last,
            }
        }
        let buffer = self.copy(device, queue);
        let mapped = Arc::new(Mutex::new(None));
        let sent = Arc::clone(&mapped);
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            *sent
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(result.is_ok());
        });
        self.readout.mapped = mapped;
        self.readout.pending = Some(buffer);
        self.readout.last
    }

    /// The latest EV100, waiting for the GPU: for tests and tools, never a
    /// frame. `None` when the wait fails, said in the log.
    pub fn read_now(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<f32> {
        let buffer = self.copy(device, queue);
        let (sent, mapped) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sent.send(result);
        });
        if let Err(e) = device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("waiting for the exposure's readback failed: {e}");
            return None;
        }
        match mapped.recv() {
            Ok(Ok(())) => mapped_ev(&buffer),
            Ok(Err(e)) => {
                log::error!("the exposure's readback did not map: {e}");
                None
            }
            Err(e) => {
                log::error!("the exposure's readback never answered: {e}");
                None
            }
        }
    }

    /// A buffer the latest target is being copied into, submitted.
    fn copy(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure-readback"),
            size: 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("exposure-readback-encoder"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.targets[self.latest].0,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        buffer
    }
}

/// The EV100 in a mapped readback buffer, or `None` (said) when its range
/// is not mapped.
fn mapped_ev(buffer: &wgpu::Buffer) -> Option<f32> {
    match buffer.get_mapped_range(..) {
        Ok(view) => Some(decode(&view)),
        Err(e) => {
            log::error!("the exposure's readback range was not mapped: {e}");
            None
        }
    }
}

/// EV100 from a texel's bytes: the coarse eighth plus the rest. NaN for a
/// texel never written (alpha 0).
fn decode(bytes: &[u8]) -> f32 {
    let half = |i: usize| from_f16(u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]));
    if half(3) < 0.5 {
        return f32::NAN;
    }
    half(0) + half(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render3d::half::to_f16;

    #[test]
    fn the_split_keeps_a_thousandth_of_an_ev() {
        for ev in [-2.0f32, 0.3, 11.9876, 15.0, 17.123] {
            let coarse = (ev * 8.0).floor() / 8.0;
            let bytes: Vec<u8> = [coarse, ev - coarse, 0.0, 1.0]
                .iter()
                .flat_map(|v| to_f16(*v).to_le_bytes())
                .collect();
            assert!((decode(&bytes) - ev).abs() < 1e-3, "{ev}");
        }
        assert!(decode(&[0; 8]).is_nan(), "never written");
    }
}
