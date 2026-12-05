//! A model's images: bytes inside the file, or a path beside it.

use gltf::image::Source;
use gltf::Document;

use crate::budget::Budget;
use crate::error::GltfError;
use crate::model::{Image, ImageSource};
use crate::uri::{classify, shown, Uri};

/// Every image, in the file's order. An embedded one's bytes are copied
/// out of its buffer view, checked against its buffer — each copy charged
/// against [`Limits::image_bytes`](crate::Limits::image_bytes) first, so a
/// thousand images naming one large view cannot copy it a thousand times.
pub(super) fn read_all(
    document: &Document,
    buffers: &[Vec<u8>],
    budget: &mut Budget,
) -> Result<Vec<Image>, GltfError> {
    document
        .images()
        .map(|image| {
            let index = image.index();
            let source = match image.source() {
                Source::View { view, mime_type } => {
                    let buffer = view.buffer().index();
                    let bytes = buffers
                        .get(buffer)
                        .and_then(|data| {
                            let end = view.offset().checked_add(view.length())?;
                            data.get(view.offset()..end)
                        })
                        .ok_or_else(|| {
                            GltfError::Malformed(format!(
                                "image {index}'s buffer view {} reaches past buffer {buffer}",
                                view.index()
                            ))
                        })?;
                    budget.image_bytes.take(bytes.len())?;
                    ImageSource::Embedded {
                        bytes: bytes.to_vec(),
                        mime_type: Some(mime_type.to_owned()),
                    }
                }
                Source::Uri { uri, mime_type } => match classify(uri) {
                    Ok(Uri::Data {
                        bytes,
                        mime_type: data_mime,
                    }) => {
                        budget.image_bytes.take(bytes.len())?;
                        ImageSource::Embedded {
                            bytes,
                            mime_type: data_mime.or(mime_type.map(str::to_owned)),
                        }
                    }
                    Ok(Uri::Relative(path)) => ImageSource::Relative(path),
                    Err(reason) => {
                        return Err(GltfError::Uri {
                            what: format!("image {index}"),
                            uri: shown(uri),
                            reason,
                        })
                    }
                },
            };
            Ok(Image {
                name: image.name().map(str::to_owned),
                source,
            })
        })
        .collect()
}
