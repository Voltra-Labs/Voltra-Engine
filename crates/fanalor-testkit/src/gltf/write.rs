//! A [`GltfBuilder`] written out: a `.gltf`'s JSON, or a `.glb`.

use base64::Engine;

use super::{is_child, GltfBuilder};

impl GltfBuilder {
    /// A `.gltf` whose buffer is a `data:` URI.
    pub fn to_gltf(&self) -> String {
        let data = base64::engine::general_purpose::STANDARD.encode(&self.bin);
        self.json(Some(&format!(
            "data:application/octet-stream;base64,{data}"
        )))
    }

    /// A `.gltf` whose buffer is the file `uri` (write [`bin`](Self::bin)
    /// there).
    pub fn to_gltf_with_buffer_uri(&self, uri: &str) -> String {
        self.json(Some(uri))
    }

    /// A `.glb`: the JSON chunk, then the buffer as the binary chunk.
    pub fn to_glb(&self) -> Vec<u8> {
        let mut json = self.json(None).into_bytes();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut bin = self.bin.clone();
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let length = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
        let mut out = Vec::with_capacity(length);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(length as u32).to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json);
        if !bin.is_empty() {
            out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
            out.extend_from_slice(b"BIN\0");
            out.extend_from_slice(&bin);
        }
        out
    }

    fn json(&self, buffer_uri: Option<&str>) -> String {
        let mut fields = vec![r#""asset":{"version":"2.0"}"#.to_owned()];
        if !self.bin.is_empty() {
            let buffer = match buffer_uri {
                Some(uri) => format!(r#"{{"byteLength":{},"uri":"{uri}"}}"#, self.bin.len()),
                None => format!(r#"{{"byteLength":{}}}"#, self.bin.len()),
            };
            fields.push(format!(r#""buffers":[{buffer}]"#));
        }
        let list = |name: &str, items: &[String]| {
            (!items.is_empty()).then(|| format!(r#""{name}":[{}]"#, items.join(",")))
        };
        let quoted = |items: &[String]| -> Vec<String> {
            items.iter().map(|e| format!("\"{e}\"")).collect()
        };
        fields.extend(
            [
                list("bufferViews", &self.views),
                list("accessors", &self.accessors),
                list("meshes", &self.meshes),
                list("materials", &self.materials),
                list("textures", &self.textures),
                list("images", &self.images),
                list("nodes", &self.nodes),
                list("extensionsUsed", &quoted(&self.used)),
                list("extensionsRequired", &quoted(&self.required)),
            ]
            .into_iter()
            .flatten(),
        );
        fields.extend(self.top_level.iter().cloned());
        if !self.nodes.is_empty() {
            let roots: Vec<String> = (0..self.nodes.len())
                .filter(|n| !self.nodes.iter().any(|node| is_child(node, *n)))
                .map(|n| n.to_string())
                .collect();
            fields.push(format!(
                r#""scenes":[{{"nodes":[{}]}}],"scene":0"#,
                roots.join(",")
            ));
        }
        format!("{{{}}}", fields.join(","))
    }
}
