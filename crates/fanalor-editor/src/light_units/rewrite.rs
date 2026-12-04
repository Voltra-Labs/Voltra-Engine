//! A render settings file with its `light_units` rewritten, the rest as it
//! was.

use fanalor_scene::LightUnits;

/// `text`, a render settings file, with its `light_units` set to `units`:
/// the value replaced where the field is written, else the field added
/// before the closing parenthesis — the rest of the file, comments
/// included, as it was. Only a field of the settings counts: the word in a
/// comment or a string is left alone. An empty file becomes
/// `(version: 1, light_units: …)`; one with no closing parenthesis is
/// returned as it was, for the save's check to refuse.
pub(crate) fn with_light_units(text: &str, units: LightUnits) -> String {
    let word = format!("{units:?}");
    if text.trim().is_empty() {
        return format!("(version: 1, light_units: {word})\n");
    }
    let found = scan(text);
    if let Some(value) = found.value {
        return format!("{}{word}{}", &text[..value.start], &text[value.end..]);
    }
    match found.close {
        Some(close) => {
            let body = text[..close].trim_end();
            let comma = if body.ends_with(',') || body.ends_with('(') {
                ""
            } else {
                ","
            };
            format!("{body}{comma} light_units: {word}{}", &text[body.len()..])
        }
        None => text.to_owned(),
    }
}

/// Where the settings' own `light_units` value and closing parenthesis
/// are, in bytes.
#[derive(Debug, Default, PartialEq)]
struct Found {
    value: Option<std::ops::Range<usize>>,
    close: Option<usize>,
}

/// Reads `text` as RON far enough to find [`Found`]: comments (line and
/// nested block) and strings are skipped, brackets counted, and a field
/// is an identifier at the top struct's depth, after its `(` or a `,`,
/// followed by `:`.
fn scan(text: &str) -> Found {
    let bytes = text.as_bytes();
    let mut found = Found::default();
    let (mut i, mut depth) = (0usize, 0usize);
    // The last significant byte at the top struct's depth: a field name
    // follows `(` or `,`.
    let mut after = b' ';
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            continue;
        }
        if c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i = skip_block(bytes, i);
            continue;
        }
        if c == b'"' {
            i = skip_string(bytes, i);
            after = c;
            continue;
        }
        match c {
            b'(' | b'[' | b'{' => {
                depth += 1;
                if depth == 1 {
                    after = b'(';
                }
                i += 1;
                continue;
            }
            b')' | b']' | b'}' => {
                if depth == 1 && c == b')' && found.close.is_none() {
                    found.close = Some(i);
                }
                depth = depth.saturating_sub(1);
                after = c;
                i += 1;
                continue;
            }
            _ => {}
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let field = depth == 1 && (after == b'(' || after == b',');
            if field && &text[start..i] == "light_units" {
                let colon = next_significant(bytes, i);
                if bytes.get(colon) == Some(&b':') {
                    let at = next_significant(bytes, colon + 1);
                    let mut end = at;
                    while end < bytes.len()
                        && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                    {
                        end += 1;
                    }
                    if found.value.is_none() {
                        found.value = Some(at..end);
                    }
                }
            }
            after = b'a';
            continue;
        }
        if !c.is_ascii_whitespace() && depth == 1 {
            after = c;
        }
        i += 1;
    }
    found
}

/// The index after a block comment opening at `at`, nested ones included.
fn skip_block(bytes: &[u8], at: usize) -> usize {
    let (mut i, mut open) = (at + 2, 1usize);
    while i < bytes.len() && open > 0 {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            open += 1;
            i += 2;
        } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
            open -= 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    i
}

/// The index after a string opening at `at`, escapes skipped.
fn skip_string(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while i < bytes.len() && bytes[i] != b'"' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}

/// The first byte at or after `from` that is not whitespace or a comment.
fn next_significant(bytes: &[u8], from: usize) -> usize {
    let mut i = from;
    loop {
        match (bytes.get(i), bytes.get(i + 1)) {
            (Some(c), _) if c.is_ascii_whitespace() => i += 1,
            (Some(b'/'), Some(b'/')) => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            (Some(b'/'), Some(b'*')) => i = skip_block(bytes, i),
            _ => return i,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_rewrites_only_the_word() {
        let units = |text: &str| {
            fanalor_core::parse_render_settings(text)
                .expect("reads")
                .light_units
        };
        for text in [
            "",
            "(version: 1)",
            "(version: 1, msaa: 4,)",
            "// the project's\n(\n    version: 1,\n    msaa: 1,\n)\n",
            "(version: 1, light_units: Simple, msaa: 1)",
        ] {
            let physical = with_light_units(text, LightUnits::Physical);
            assert_eq!(units(&physical), LightUnits::Physical, "{physical}");
            let simple = with_light_units(&physical, LightUnits::Simple);
            assert_eq!(units(&simple), LightUnits::Simple, "{simple}");
        }
        let kept = with_light_units("// mine\n(version: 1, msaa: 1)\n", LightUnits::Physical);
        assert_eq!(
            kept,
            "// mine\n(version: 1, msaa: 1, light_units: Physical)\n"
        );
        assert_eq!(
            with_light_units("(version: 1, light_units: Physical)", LightUnits::Simple),
            "(version: 1, light_units: Simple)"
        );
    }

    #[test]
    fn only_the_field_is_rewritten_not_the_word_elsewhere() {
        let commented = "// light_units: Simple is the default\n(version: 1, msaa: 1)\n";
        assert_eq!(
            with_light_units(commented, LightUnits::Physical),
            "// light_units: Simple is the default\n(version: 1, msaa: 1, light_units: Physical)\n"
        );
        let trailing = "(version: 1, light_units: Simple) // light_units: Simple (old)\n";
        assert_eq!(
            with_light_units(trailing, LightUnits::Physical),
            "(version: 1, light_units: Physical) // light_units: Simple (old)\n"
        );
        let block = "(version: 1, /* light_units: x, ) */ msaa: 1)";
        assert_eq!(
            with_light_units(block, LightUnits::Physical),
            "(version: 1, /* light_units: x, ) */ msaa: 1, light_units: Physical)"
        );
        let spaced = "(\n    version: 1,\n    light_units /* why */ :\n        Physical,\n)";
        assert_eq!(
            with_light_units(spaced, LightUnits::Simple),
            "(\n    version: 1,\n    light_units /* why */ :\n        Simple,\n)"
        );
        // A nested value named alike is not the project's.
        let nested = "(version: 1, radiance_size: Some(64))";
        assert_eq!(scan(nested).value, None);
        assert_eq!(scan(nested).close, Some(nested.len() - 1));
    }
}
