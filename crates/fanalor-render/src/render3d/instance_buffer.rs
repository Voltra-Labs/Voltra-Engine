//! The instances of a pass's draws, on the GPU: one vertex buffer, grown
//! when they do not fit.

/// Writes `instances` — [`Instance3D`](super::Instance3D)s, or the ID
/// pass's ids beside them — into `buffer` (made as `label`), growing it to
/// the next power of two when they do not fit; the buffer, or `None` for
/// no instances.
pub(super) fn upload_instances<'b, T: bytemuck::Pod>(
    label: &str,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &'b mut Option<wgpu::Buffer>,
    instances: &[T],
) -> Option<&'b wgpu::Buffer> {
    if instances.is_empty() {
        return None;
    }
    let bytes: &[u8] = bytemuck::cast_slice(instances);
    let needed = bytes.len() as wgpu::BufferAddress;
    if buffer.as_ref().is_none_or(|b| b.size() < needed) {
        *buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: needed.next_power_of_two(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    let buffer = buffer.as_ref().expect("made just above when missing");
    queue.write_buffer(buffer, 0, bytes);
    Some(buffer)
}
