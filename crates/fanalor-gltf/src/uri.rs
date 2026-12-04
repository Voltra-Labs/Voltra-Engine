//! A glTF URI judged before anything is read: a `data:` URI decoded here,
//! a relative path handed on, anything else refused.

use base64::Engine;

/// What a URI in a glTF file names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uri {
    /// A `data:` URI's bytes, decoded, and its MIME type if it has one.
    Data {
        /// The decoded bytes.
        bytes: Vec<u8>,
        /// `image/png` in `data:image/png;base64,…`; `None` when empty.
        mime_type: Option<String>,
    },
    /// A path relative to the file, percent-decoded, `/`-separated. Not
    /// yet checked against the asset root: the caller does that.
    Relative(String),
}

/// Reads `raw` as a glTF URI, or says why it will not be followed.
///
/// Refused: any scheme but `data:` (`http:`, `file:` — a model must not
/// make the engine reach the network or the disk outside its root), an
/// absolute path, a `data:` URI that is not base64, and a percent-escape
/// that is not UTF-8. A Windows drive (`C:\…`) is a one-letter scheme and
/// refused with them.
pub fn classify(raw: &str) -> Result<Uri, String> {
    if let Some(data) = strip_prefix_ignore_case(raw, "data:") {
        return decode_data(data);
    }
    if raw.is_empty() {
        return Err("the URI is empty".to_owned());
    }
    // Judged as decoded, so `%2Fetc` or `C%3A` cannot slip past as a
    // relative path and be decoded into an absolute one afterwards.
    let decoded = percent_decode(raw)?.replace('\\', "/");
    if let Some(scheme) = scheme(&decoded) {
        return Err(format!(
            "the `{scheme}:` scheme is not followed; only `data:` URIs and paths beside the file are"
        ));
    }
    if decoded.starts_with('/') {
        return Err("an absolute path is not followed; name a file beside the model".to_owned());
    }
    Ok(Uri::Relative(decoded))
}

/// The URI cut to a length fit for a message: a `data:` URI can be
/// megabytes.
pub fn shown(raw: &str) -> String {
    const MAX: usize = 64;
    match raw.char_indices().nth(MAX) {
        Some((at, _)) => format!("{}…", &raw[..at]),
        None => raw.to_owned(),
    }
}

/// RFC 3986's scheme: a letter, then letters, digits, `+`, `-` or `.`,
/// then `:` — before any `/`, `?` or `#`.
fn scheme(raw: &str) -> Option<&str> {
    let colon = raw.find(':')?;
    let candidate = &raw[..colon];
    let mut chars = candidate.chars();
    let first = chars.next()?;
    (first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then_some(candidate)
}

fn strip_prefix_ignore_case<'a>(raw: &'a str, prefix: &str) -> Option<&'a str> {
    let head = raw.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &raw[prefix.len()..])
}

/// `[<mime>][;param]*;base64,<data>` — what follows `data:`.
fn decode_data(data: &str) -> Result<Uri, String> {
    let Some((header, payload)) = data.split_once(',') else {
        return Err("a `data:` URI without a `,` holds no data".to_owned());
    };
    let mut parts = header.split(';');
    let mime = parts.next().unwrap_or_default().trim();
    if !parts.any(|p| p.trim().eq_ignore_ascii_case("base64")) {
        return Err("a `data:` URI must be base64".to_owned());
    }
    // Line breaks and spaces some exporters wrap base64 in are not data.
    let payload: Vec<u8> = payload
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|e| format!("its base64 does not decode: {e}"))?;
    Ok(Uri::Data {
        bytes,
        mime_type: (!mime.is_empty()).then(|| mime.to_owned()),
    })
}

/// `%20` → ` `, as UTF-8.
fn percent_decode(raw: &str) -> Result<String, String> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // Two hex digits exactly: `from_str_radix` alone would take
            // `%+f` as 15.
            let hex = raw
                .get(i + 1..i + 3)
                .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| format!("`%` at byte {i} is not followed by two hex digits"))?;
            out.push(hex);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "its percent-escapes are not UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_data_uri_is_decoded_and_a_path_handed_on() {
        assert_eq!(
            classify("data:application/octet-stream;base64,AAEC").expect("data"),
            Uri::Data {
                bytes: vec![0, 1, 2],
                mime_type: Some("application/octet-stream".to_owned()),
            }
        );
        assert_eq!(
            classify("textures/brick%20wall.png").expect("a path"),
            Uri::Relative("textures/brick wall.png".to_owned())
        );
        assert_eq!(
            classify("..\\up.bin").expect("judged by the caller"),
            Uri::Relative("../up.bin".to_owned())
        );
    }

    #[test]
    fn other_schemes_absolute_paths_and_bad_data_are_refused() {
        for (uri, says) in [
            ("https://example.com/a.bin", "`https:` scheme"),
            ("file:///etc/passwd", "`file:` scheme"),
            ("C:\\Windows\\a.bin", "`C:` scheme"),
            ("/etc/passwd", "absolute"),
            ("data:text/plain,hello", "base64"),
            ("data:;base64,@@@", "does not decode"),
            ("a%2", "two hex digits"),
            ("a%ff.bin", "not UTF-8"),
            ("a%+f.bin", "two hex digits"),
            ("%2Fetc/passwd", "absolute"),
            ("%5Cetc/passwd", "absolute"),
            ("C%3A/Windows/a.bin", "`C:` scheme"),
            ("", "empty"),
        ] {
            let e = classify(uri).expect_err(uri);
            assert!(e.contains(says), "{uri}: {e}");
        }
    }

    #[test]
    fn whitespace_inside_base64_is_skipped() {
        assert_eq!(
            classify("data:;base64,AA\r\n EC").expect("data"),
            Uri::Data {
                bytes: vec![0, 1, 2],
                mime_type: None,
            }
        );
    }

    #[test]
    fn a_long_uri_is_cut_for_a_message() {
        let long = format!("data:;base64,{}", "A".repeat(1000));
        assert_eq!(shown(&long).chars().count(), 65);
        assert_eq!(shown("a.bin"), "a.bin");
    }
}
