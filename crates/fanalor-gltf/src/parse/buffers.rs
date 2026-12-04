//! A model's buffers: the GLB's binary chunk, `data:` URIs, and files
//! beside it fetched by the caller.

use gltf::buffer::Source;
use gltf::Document;

use crate::error::GltfError;
use crate::limits::Limits;
use crate::uri::{classify, shown, Uri};

/// Every buffer's bytes, in the file's order, each at least as long as
/// it declares and cut to that length.
pub(super) fn read(
    document: &Document,
    mut blob: Option<Vec<u8>>,
    limits: &Limits,
    fetch: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<Vec<u8>>, GltfError> {
    // Capped on what the file declares, before anything is fetched.
    let declared: u64 = document.buffers().map(|b| b.length() as u64).sum();
    if declared > limits.buffer_bytes as u64 {
        return Err(GltfError::OverCap {
            what: "the buffers together".to_owned(),
            size: declared,
            cap: limits.buffer_bytes as u64,
            unit: "bytes",
        });
    }
    let mut out = Vec::with_capacity(document.buffers().len());
    for buffer in document.buffers() {
        let index = buffer.index();
        let mut data = match buffer.source() {
            Source::Bin => blob.take().ok_or_else(|| {
                GltfError::Malformed(format!(
                    "buffer {index} is the GLB's binary chunk, which the file does not have"
                ))
            })?,
            Source::Uri(raw) => {
                let refuse = |reason: String| GltfError::Uri {
                    what: format!("buffer {index}"),
                    uri: shown(raw),
                    reason,
                };
                match classify(raw).map_err(refuse)? {
                    Uri::Data { bytes, .. } => bytes,
                    Uri::Relative(path) => fetch(&path).map_err(refuse)?,
                }
            }
        };
        let declared = buffer.length();
        if data.len() < declared {
            return Err(GltfError::BufferTooShort {
                buffer: index,
                declared,
                actual: data.len(),
            });
        }
        data.truncate(declared);
        out.push(data);
    }
    Ok(out)
}
