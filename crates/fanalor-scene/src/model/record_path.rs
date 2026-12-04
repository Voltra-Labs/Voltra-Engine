//! Which record of a model's prefab a node is: its path of names from the
//! root, and the [`SceneId`] that path always gives.
//!
//! A re-export that keeps the tree keeps every path, so an instance's
//! override of a node survives it. Names are the file's; an index is added
//! only where siblings share a name (`Wheel[0]`, `Wheel[1]`), so adding a
//! differently named sibling changes no other path. A node with no name
//! is `Node`. A mesh's second primitive and on are children of their node,
//! `#Primitive1` under it — `#` cannot start a name, which is escaped.

use std::collections::HashMap;

use crate::scene_id::SceneId;

/// The path of the model's own root entity, above the file's top nodes.
pub const ROOT: &str = "";

/// What an unnamed node is called.
pub const UNNAMED: &str = "Node";

/// The record id a path gives: the same for the same path, whatever the
/// file, run or machine. A UUID v8 (custom bits): a hash, not a time, so
/// it does not claim to sort by creation — an instance's entities sort by
/// their root's time instead ([`SceneId::derived`]).
pub fn record_id(path: &str) -> SceneId {
    // FNV-1a over the bytes, twice from two bases, each finished by
    // SplitMix64's mixer: 128 well-spread bits from a few dozen bytes.
    let mut high = 0xcbf2_9ce4_8422_2325_u64;
    let mut low = 0x6c62_272e_07bb_0142_u64;
    for &byte in path.as_bytes() {
        high = (high ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        low = (low ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    let (high, low) = (mix(high ^ path.len() as u64), mix(low ^ high));
    let bytes = ((u128::from(high) << 64) | u128::from(low)).to_be_bytes();
    SceneId(uuid::Builder::from_custom_bytes(bytes).into_uuid())
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The path segment of each of a node's children, by their names in the
/// file's order: the name, escaped, with `[k]` — the child's place among
/// those sharing its name — only when another sibling shares it.
pub fn sibling_segments<'a>(names: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    let names: Vec<&str> = names.into_iter().map(|n| n.unwrap_or(UNNAMED)).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for name in &names {
        *counts.entry(name).or_default() += 1;
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    names
        .iter()
        .map(|name| {
            let escaped = escape(name);
            if counts[name] == 1 {
                return escaped;
            }
            let k = seen.entry(name).or_default();
            let segment = format!("{escaped}[{k}]");
            *k += 1;
            segment
        })
        .collect()
}

/// `segment` under `parent`.
pub fn join(parent: &str, segment: &str) -> String {
    if parent.is_empty() {
        segment.to_owned()
    } else {
        format!("{parent}/{segment}")
    }
}

/// The segment of a mesh's primitive drawn by a child of its node.
pub fn primitive_segment(index: usize) -> String {
    format!("#Primitive{index}")
}

/// A name with the characters a path gives meaning to percent-escaped:
/// `/` (between segments), `[` `]` (an index), `#` (a primitive), `%`.
fn escape(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '/' | '[' | ']' | '#' | '%' => out.push_str(&format!("%{:02X}", c as u32)),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_always_gives_the_same_id_and_two_paths_two() {
        assert_eq!(record_id("Crate/Lid"), record_id("Crate/Lid"));
        assert_ne!(record_id("Crate/Lid"), record_id("Crate/Lid2"));
        assert_ne!(record_id(ROOT), record_id("Crate"));
        assert_eq!(record_id("Crate").0.get_version_num(), 8);
        // Pinned: a change here would orphan every override ever saved.
        assert_eq!(
            record_id("Crate/Lid").0.to_string(),
            "6b64dc5a-f4dc-8481-97c0-f86b5abda5cb"
        );
    }

    #[test]
    fn an_index_only_between_siblings_sharing_a_name() {
        let segments = sibling_segments([Some("Wheel"), Some("Body"), Some("Wheel"), None]);
        assert_eq!(segments, vec!["Wheel[0]", "Body", "Wheel[1]", "Node"]);
        assert_eq!(sibling_segments([None, None]), vec!["Node[0]", "Node[1]"]);
    }

    #[test]
    fn a_name_cannot_pose_as_a_path() {
        let segments = sibling_segments([Some("a/b"), Some("x[0]"), Some("#Primitive1")]);
        assert_eq!(segments, vec!["a%2Fb", "x%5B0%5D", "%23Primitive1"]);
        assert_ne!(join("a", "b"), join(ROOT, &segments[0]));
    }
}
