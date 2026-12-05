//! Reading an accessor's elements out of its buffer, every offset checked
//! first.
//!
//! Ours rather than `gltf`'s `utils` reader: that one subtracts one from
//! a `count` that may be zero and multiplies a `count` the file chose
//! without checking for overflow — a panic in a debug build, a wrapped
//! range in a release one, from a few bytes of JSON. Here every range is
//! computed with checked arithmetic and refused with the numbers when it
//! leaves its buffer view or its buffer.

use gltf::accessor::{DataType, Dimensions};

use crate::error::GltfError;
use crate::limits::Limits;

/// Elements of `N` floats: a float attribute, or an integer one turned
/// into floats as glTF says (`normalized` integers to `0..=1` or
/// `-1..=1`).
pub(crate) fn read_floats<const N: usize>(
    accessor: &gltf::Accessor<'_>,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<[f32; N]>, GltfError> {
    let layout = Layout::of(accessor, N, buffers, limits)?;
    let normalized = accessor.normalized();
    let kind = accessor.data_type();
    let Some(bytes) = layout.bytes else {
        return Ok(vec![[0.0; N]; layout.count]);
    };
    let mut out = Vec::with_capacity(layout.count);
    for element in 0..layout.count {
        let base = layout.offset + element * layout.stride;
        let mut value = [0.0; N];
        for (c, slot) in value.iter_mut().enumerate() {
            let at = base + c * layout.component;
            *slot = component_f32(&bytes[at..at + layout.component], kind, normalized);
        }
        out.push(value);
    }
    Ok(out)
}

/// Triangle indices: unsigned scalars of 8, 16 or 32 bits.
pub(crate) fn read_indices(
    accessor: &gltf::Accessor<'_>,
    buffers: &[Vec<u8>],
    limits: &Limits,
) -> Result<Vec<u32>, GltfError> {
    let kind = accessor.data_type();
    if !matches!(kind, DataType::U8 | DataType::U16 | DataType::U32) {
        return Err(GltfError::Accessor {
            accessor: accessor.index(),
            reason: format!("indices must be unsigned integers, not {kind:?}"),
        });
    }
    let layout = Layout::of(accessor, 1, buffers, limits)?;
    let Some(bytes) = layout.bytes else {
        return Ok(vec![0; layout.count]);
    };
    let mut out = Vec::with_capacity(layout.count);
    for element in 0..layout.count {
        let at = layout.offset + element * layout.stride;
        out.push(match kind {
            DataType::U8 => u32::from(bytes[at]),
            DataType::U16 => u32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])),
            _ => u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]),
        });
    }
    Ok(out)
}

/// Where an accessor's elements are, every range already checked: element
/// `i` starts at `offset + i * stride` within `bytes`, and its last byte
/// is in `bytes`.
struct Layout<'b> {
    /// Its buffer view's bytes; `None` when it has no view (all zeros).
    /// `gltf`'s validation refuses a view-less accessor that is not
    /// sparse, and sparse is refused here, so this stays a fallback: the
    /// count is charged by the caller before either is read.
    bytes: Option<&'b [u8]>,
    offset: usize,
    stride: usize,
    component: usize,
    count: usize,
}

impl<'b> Layout<'b> {
    fn of(
        accessor: &gltf::Accessor<'_>,
        components: usize,
        buffers: &'b [Vec<u8>],
        limits: &Limits,
    ) -> Result<Self, GltfError> {
        let index = accessor.index();
        let refuse = |reason: String| GltfError::Accessor {
            accessor: index,
            reason,
        };
        if accessor.sparse().is_some() {
            return Err(refuse("sparse accessors are not read yet".to_owned()));
        }
        let dimensions = accessor.dimensions();
        if dimension_count(dimensions) != Some(components) {
            return Err(refuse(format!(
                "is {dimensions:?}, where {components} component(s) are read"
            )));
        }
        let count = accessor.count();
        if count > limits.accessor_elements {
            return Err(GltfError::OverCap {
                what: format!("accessor {index}"),
                size: count as u64,
                cap: limits.accessor_elements as u64,
                unit: "elements",
            });
        }
        let component = component_size(accessor.data_type());
        let element = component * components;
        let Some(view) = accessor.view() else {
            return Ok(Self {
                bytes: None,
                offset: 0,
                stride: element,
                component,
                count,
            });
        };
        let buffer = view.buffer().index();
        let data = buffers
            .get(buffer)
            .ok_or_else(|| refuse(format!("its buffer {buffer} was not read")))?;
        let view_end = view.offset().checked_add(view.length());
        let bytes = view_end
            .and_then(|end| data.get(view.offset()..end))
            .ok_or_else(|| {
                refuse(format!(
                    "buffer view {} (bytes {}..+{}) reaches past buffer {buffer}'s {} bytes",
                    view.index(),
                    view.offset(),
                    view.length(),
                    data.len()
                ))
            })?;
        let stride = view.stride().unwrap_or(element);
        if stride < element {
            return Err(refuse(format!(
                "its stride {stride} is under its element's {element} bytes"
            )));
        }
        let offset = accessor.offset();
        if count > 0 {
            let end = (count - 1)
                .checked_mul(stride)
                .and_then(|n| n.checked_add(offset))
                .and_then(|n| n.checked_add(element));
            match end {
                Some(end) if end <= bytes.len() => {}
                _ => {
                    return Err(refuse(format!(
                        "its {count} elements of {element} bytes, every {stride}, from byte \
                         {offset}, reach past buffer view {}'s {} bytes",
                        view.index(),
                        bytes.len()
                    )))
                }
            }
        }
        Ok(Self {
            bytes: Some(bytes),
            offset,
            stride,
            component,
            count,
        })
    }
}

fn dimension_count(dimensions: Dimensions) -> Option<usize> {
    match dimensions {
        Dimensions::Scalar => Some(1),
        Dimensions::Vec2 => Some(2),
        Dimensions::Vec3 => Some(3),
        Dimensions::Vec4 => Some(4),
        Dimensions::Mat2 | Dimensions::Mat3 | Dimensions::Mat4 => None,
    }
}

fn component_size(kind: DataType) -> usize {
    match kind {
        DataType::I8 | DataType::U8 => 1,
        DataType::I16 | DataType::U16 => 2,
        DataType::U32 | DataType::F32 => 4,
    }
}

/// One component as a float, `bytes` exactly its size.
fn component_f32(bytes: &[u8], kind: DataType, normalized: bool) -> f32 {
    match kind {
        DataType::F32 => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        DataType::U32 => {
            let v = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if normalized {
                (f64::from(v) / f64::from(u32::MAX)) as f32
            } else {
                v as f32
            }
        }
        DataType::U16 => {
            let v = f32::from(u16::from_le_bytes([bytes[0], bytes[1]]));
            if normalized {
                v / 65_535.0
            } else {
                v
            }
        }
        DataType::I16 => {
            let v = f32::from(i16::from_le_bytes([bytes[0], bytes[1]]));
            if normalized {
                (v / 32_767.0).max(-1.0)
            } else {
                v
            }
        }
        DataType::U8 => {
            let v = f32::from(bytes[0]);
            if normalized {
                v / 255.0
            } else {
                v
            }
        }
        DataType::I8 => {
            let v = f32::from(i8::from_le_bytes([bytes[0]]));
            if normalized {
                (v / 127.0).max(-1.0)
            } else {
                v
            }
        }
    }
}
