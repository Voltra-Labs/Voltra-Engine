//! Which record of a model's prefab a node is: its path of names from the
//! root, and the [`SceneId`] that path always gives.
//!
//! A re-export that keeps the tree keeps every path, so an instance's
//! override of a node survives it. Names are the file's; an index is added
//! only where siblings share a name (`Wheel[0]`, `Wheel[1]`), so adding a
//! differently named sibling changes no other path. A node with no name,
//! or an empty one, is `Node`. A mesh's second primitive and on are
//! children of their node, `#Primitive1` under it — `#` cannot start a
//! name, which is escaped.
//!
//! **An index is a place, not an identity**: a sibling inserted before
//! same-named ones, or two of them swapped, moves every later one's index,
//! and an override on `Wheel[1]` stays on whichever wheel is now second.
//! The file says nothing else that survives a re-export; Unity and Godot
//! key imported nodes by name path alike.
//!
//! **An id is built a segment at a time**: a child's is a hash of its
//! parent's id and its own segment ([`child_id`]), so a whole path is never
//! written out — a deep tree of long names costs each node its own name
//! once, not its ancestors' again. A segment is never empty and the root's
//! id is not any segment's, so no node can share the root's id
//! ([`super::records`] refuses a file whose records collide all the same).
//!
//! **Names are compared byte for byte**, not Unicode-normalized: `é` as one
//! code point and as `e` plus an accent are two names. Art tools write the
//! precomposed form (NFC) and a re-export writes what it wrote before, so
//! a node keeps its path; normalizing would only merge names the file
//! keeps apart.

use std::collections::HashMap;

use crate::scene_id::SceneId;

/// What an unnamed node is called.
pub const UNNAMED: &str = "Node";

/// The segment of the record holding the import scale, between the
/// model's root and the file's top nodes ([`import_id`]).
pub const IMPORT: &str = "#Import";

/// The id of the model's own root entity, above everything the file holds.
pub fn root_id() -> SceneId {
    hash(&[b"fanalor-model-root"])
}

/// The id of the record holding the import scale: the parent of every top
/// node.
pub fn import_id() -> SceneId {
    child_id(root_id(), IMPORT)
}

/// The id of the record `segment` names under `parent`: the same for the
/// same two, whatever the file, run or machine. A UUID v8 (custom bits): a
/// hash, not a time, so it does not claim to sort by creation — an
/// instance's entities sort by their root's time instead
/// ([`SceneId::derived`]).
pub fn child_id(parent: SceneId, segment: &str) -> SceneId {
    hash(&[parent.0.as_bytes(), segment.as_bytes()])
}

/// The id of the node at `path` — its segments as [`sibling_segments`]
/// writes them, joined by `/`, from the file's top nodes — or of the
/// model's root for the empty path. For a reader naming a node by its
/// path (a test, a tool); a scene file is built with [`child_id`].
pub fn record_id(path: &str) -> SceneId {
    if path.is_empty() {
        return root_id();
    }
    path.split('/').fold(import_id(), child_id)
}

/// FNV-1a over `parts`, twice from two bases, each finished by SplitMix64's
/// mixer: 128 well-spread bits. Each part's length is mixed in after it,
/// so no two splits of the same bytes hash alike.
fn hash(parts: &[&[u8]]) -> SceneId {
    let mut high = 0xcbf2_9ce4_8422_2325_u64;
    let mut low = 0x6c62_272e_07bb_0142_u64;
    let mut feed = |byte: u8| {
        high = (high ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        low = (low ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    };
    for part in parts {
        part.iter().copied().for_each(&mut feed);
        (part.len() as u64)
            .to_le_bytes()
            .into_iter()
            .for_each(&mut feed);
    }
    let (high, low) = (mix(high), mix(low ^ high));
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
/// those sharing its name — only when another sibling shares it. Never
/// empty: an empty name is [`UNNAMED`].
pub fn sibling_segments<'a>(names: impl IntoIterator<Item = Option<&'a str>>) -> Vec<String> {
    let names: Vec<&str> = names.into_iter().map(display_name).collect();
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

/// What a node is called: its name, or [`UNNAMED`] for none or an empty
/// one.
pub fn display_name(name: Option<&str>) -> &str {
    name.filter(|n| !n.is_empty()).unwrap_or(UNNAMED)
}

/// The segment of a mesh's primitive drawn by a child of its node.
pub fn primitive_segment(index: usize) -> String {
    format!("#Primitive{index}")
}

/// A name with the characters a path gives meaning to percent-escaped:
/// `/` (between segments), `[` `]` (an index), `#` (a primitive, the
/// import record), `%`.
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
        assert_ne!(record_id(""), record_id("Crate"));
        assert_eq!(
            record_id("Crate/Lid"),
            child_id(child_id(import_id(), "Crate"), "Lid")
        );
        assert_eq!(record_id("Crate").0.get_version_num(), 8);
        // Pinned: a change here would orphan every override ever saved.
        assert_eq!(
            record_id("Crate/Lid").0.to_string(),
            "e3cb87d5-7d97-88e6-a110-43c67b336223"
        );
    }

    #[test]
    fn an_index_only_between_siblings_sharing_a_name() {
        let segments = sibling_segments([Some("Wheel"), Some("Body"), Some("Wheel"), None]);
        assert_eq!(segments, vec!["Wheel[0]", "Body", "Wheel[1]", "Node"]);
        assert_eq!(sibling_segments([None, None]), vec!["Node[0]", "Node[1]"]);
    }

    #[test]
    fn an_empty_name_is_unnamed_and_never_the_roots() {
        assert_eq!(
            sibling_segments([Some(""), None, Some("A")]),
            vec!["Node[0]", "Node[1]", "A"]
        );
        let segment = &sibling_segments([Some("")])[0];
        assert_ne!(child_id(import_id(), segment), root_id());
        assert_ne!(child_id(root_id(), segment), root_id());
    }

    #[test]
    fn a_name_cannot_pose_as_a_path() {
        let segments = sibling_segments([Some("a/b"), Some("x[0]"), Some("#Primitive1")]);
        assert_eq!(segments, vec!["a%2Fb", "x%5B0%5D", "%23Primitive1"]);
        assert_ne!(record_id("a/b"), child_id(import_id(), &segments[0]));
        assert_ne!(sibling_segments([Some("#Import")])[0], IMPORT);
        // The same bytes split otherwise hash otherwise.
        assert_ne!(hash(&[b"ab", b"c"]), hash(&[b"a", b"bc"]));
    }
}
