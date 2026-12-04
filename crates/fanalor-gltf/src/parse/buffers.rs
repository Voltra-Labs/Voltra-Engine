//! A model's buffers: the GLB's binary chunk, `data:` URIs, and files
//! beside it fetched by the caller.

use std::collections::HashMap;

use gltf::buffer::Source;
use gltf::Document;

use crate::budget::Budget;
use crate::error::GltfError;
use crate::limits::Limits;
use crate::uri::{classify, shown, Uri};

/// Every buffer's bytes, in the file's order, each exactly as long as it
/// declares.
///
/// Every byte that arrives is charged against [`Limits::buffer_bytes`] —
/// a `data:` URI's, the binary chunk's, a fetched file's — and a fetch is
/// told how much is left, so a file cannot be made to read more than the
/// cap however many buffers name how large a file. A URI several buffers
/// name is fetched once; each keeps a copy of only the bytes it declares.
pub(super) fn read(
    document: &Document,
    mut blob: Option<Vec<u8>>,
    limits: &Limits,
    budget: &mut Budget,
    fetch: &mut super::Fetch<'_>,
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
    let mut fetched: HashMap<String, Vec<u8>> = HashMap::new();
    let mut out = Vec::with_capacity(document.buffers().len());
    for buffer in document.buffers() {
        let index = buffer.index();
        let declared = buffer.length();
        let too_short = |actual: usize| GltfError::BufferTooShort {
            buffer: index,
            declared,
            actual,
        };
        let data = match buffer.source() {
            Source::Bin => {
                let data = blob.take().ok_or_else(|| {
                    GltfError::Malformed(format!(
                        "buffer {index} is the GLB's binary chunk, which the file does not have"
                    ))
                })?;
                budget.buffer_bytes.take(data.len())?;
                owned_to(data, declared).map_err(too_short)?
            }
            Source::Uri(raw) => {
                let refuse = |reason: String| GltfError::Uri {
                    what: format!("buffer {index}"),
                    uri: shown(raw),
                    reason,
                };
                match classify(raw).map_err(refuse)? {
                    Uri::Data { bytes, .. } => {
                        budget.buffer_bytes.take(bytes.len())?;
                        owned_to(bytes, declared).map_err(too_short)?
                    }
                    Uri::Relative(path) => {
                        if !fetched.contains_key(&path) {
                            let allowed = budget.buffer_bytes.remaining();
                            let bytes = fetch(&path, allowed).map_err(refuse)?;
                            budget.buffer_bytes.take(bytes.len())?;
                            fetched.insert(path.clone(), bytes);
                        }
                        let bytes = fetched
                            .get(&path)
                            .expect("fetched just above when it was not already");
                        bytes
                            .get(..declared)
                            .ok_or_else(|| too_short(bytes.len()))?
                            .to_vec()
                    }
                }
            }
        };
        out.push(data);
    }
    Ok(out)
}

/// `data` cut to `declared` bytes, the spare capacity given back; its
/// length when it is shorter.
fn owned_to(mut data: Vec<u8>, declared: usize) -> Result<Vec<u8>, usize> {
    if data.len() < declared {
        return Err(data.len());
    }
    data.truncate(declared);
    data.shrink_to_fit();
    Ok(data)
}
