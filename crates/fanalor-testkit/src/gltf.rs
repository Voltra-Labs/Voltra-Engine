//! glTF fixtures written by the tests that read them: a small builder
//! over one binary buffer, out as a `.gltf` (its buffer a `data:` URI or a
//! file beside it) or a `.glb`.
//!
//! JSON by hand rather than through `gltf`'s serializer: only
//! `fanalor-gltf` may name `gltf`, and a fixture must be able to say what
//! no valid document would (an accessor past its buffer, a required
//! extension nobody reads).

mod write;

/// A glTF document under construction. Every `add_*` returns the index
/// the new object has, as JSON would name it.
#[derive(Debug, Default, Clone)]
pub struct GltfBuilder {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
    meshes: Vec<String>,
    materials: Vec<String>,
    textures: Vec<String>,
    images: Vec<String>,
    nodes: Vec<String>,
    required: Vec<String>,
    used: Vec<String>,
    top_level: Vec<String>,
}

impl GltfBuilder {
    /// An empty document.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `bytes` to the buffer, 4-byte aligned, as a buffer view.
    pub fn add_view(&mut self, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{}}}"#,
            bytes.len()
        ));
        self.views.len() - 1
    }

    /// An accessor written as given — for one no exporter would write.
    pub fn add_accessor_json(&mut self, json: impl Into<String>) -> usize {
        self.accessors.push(json.into());
        self.accessors.len() - 1
    }

    /// `VEC3` floats with the `min`/`max` a `POSITION` must carry.
    pub fn add_positions(&mut self, positions: &[[f32; 3]]) -> usize {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in positions {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        let view = self.add_view(&floats(positions.iter().flatten()));
        self.add_accessor_json(format!(
            r#"{{"bufferView":{view},"componentType":5126,"count":{},"type":"VEC3","min":{min:?},"max":{max:?}}}"#,
            positions.len()
        ))
    }

    /// `VEC3` floats: normals.
    pub fn add_vec3(&mut self, values: &[[f32; 3]]) -> usize {
        let view = self.add_view(&floats(values.iter().flatten()));
        self.add_accessor_json(format!(
            r#"{{"bufferView":{view},"componentType":5126,"count":{},"type":"VEC3"}}"#,
            values.len()
        ))
    }

    /// `VEC2` floats: UVs.
    pub fn add_vec2(&mut self, values: &[[f32; 2]]) -> usize {
        let view = self.add_view(&floats(values.iter().flatten()));
        self.add_accessor_json(format!(
            r#"{{"bufferView":{view},"componentType":5126,"count":{},"type":"VEC2"}}"#,
            values.len()
        ))
    }

    /// `VEC4` floats: colours, tangents.
    pub fn add_vec4(&mut self, values: &[[f32; 4]]) -> usize {
        let view = self.add_view(&floats(values.iter().flatten()));
        self.add_accessor_json(format!(
            r#"{{"bufferView":{view},"componentType":5126,"count":{},"type":"VEC4"}}"#,
            values.len()
        ))
    }

    /// Unsigned 16-bit indices.
    pub fn add_indices(&mut self, indices: &[u16]) -> usize {
        let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.add_view(&bytes);
        self.add_accessor_json(format!(
            r#"{{"bufferView":{view},"componentType":5123,"count":{},"type":"SCALAR"}}"#,
            indices.len()
        ))
    }

    /// A mesh of the given primitives (see [`primitive`]).
    pub fn add_mesh(&mut self, name: &str, primitives: &[String]) -> usize {
        self.meshes.push(format!(
            r#"{{"name":"{name}","primitives":[{}]}}"#,
            primitives.join(",")
        ));
        self.meshes.len() - 1
    }

    /// A material written as given.
    pub fn add_material_json(&mut self, json: impl Into<String>) -> usize {
        self.materials.push(json.into());
        self.materials.len() - 1
    }

    /// An image whose bytes are a buffer view of the document.
    pub fn add_image_bytes(&mut self, bytes: &[u8], mime_type: &str) -> usize {
        let view = self.add_view(bytes);
        self.images.push(format!(
            r#"{{"bufferView":{view},"mimeType":"{mime_type}"}}"#
        ));
        self.images.len() - 1
    }

    /// An image named by a URI.
    pub fn add_image_uri(&mut self, uri: &str) -> usize {
        self.images.push(format!(r#"{{"uri":"{uri}"}}"#));
        self.images.len() - 1
    }

    /// A texture showing `image`.
    pub fn add_texture(&mut self, image: usize) -> usize {
        self.textures.push(format!(r#"{{"source":{image}}}"#));
        self.textures.len() - 1
    }

    /// A node written as given.
    pub fn add_node_json(&mut self, json: impl Into<String>) -> usize {
        self.nodes.push(json.into());
        self.nodes.len() - 1
    }

    /// Lists `extension` in `extensionsRequired` (and `extensionsUsed`).
    pub fn require(&mut self, extension: &str) {
        self.required.push(extension.to_owned());
        self.uses(extension);
    }

    /// A top-level field written as given — `"cameras":[…]`, the
    /// `"extensions"` object holding `KHR_lights_punctual`'s lights.
    pub fn add_top_level_json(&mut self, field: impl Into<String>) {
        self.top_level.push(field.into());
    }

    /// Lists `extension` in `extensionsUsed`.
    pub fn uses(&mut self, extension: &str) {
        if !self.used.iter().any(|e| e == extension) {
            self.used.push(extension.to_owned());
        }
    }

    /// The binary buffer's bytes.
    pub fn bin(&self) -> &[u8] {
        &self.bin
    }

    /// A unit quad facing +Z, `(0, 0)` its image's top-left, two triangles,
    /// with normals and UVs and no tangents, drawn with `material`: one
    /// mesh, one node.
    pub fn add_quad(&mut self, material: Option<usize>) -> usize {
        let builder = self;
        let positions = builder.add_positions(&[
            [-0.5, 0.5, 0.0],
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
        ]);
        let normals = builder.add_vec3(&[[0.0, 0.0, 1.0]; 4]);
        let uvs = builder.add_vec2(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        let indices = builder.add_indices(&[0, 1, 2, 0, 2, 3]);
        let mesh = builder.add_mesh(
            "Quad",
            &[primitive(
                &[
                    ("POSITION", positions),
                    ("NORMAL", normals),
                    ("TEXCOORD_0", uvs),
                ],
                Some(indices),
                material,
            )],
        );
        builder.add_node_json(format!(r#"{{"name":"Quad","mesh":{mesh}}}"#));
        mesh
    }
}

/// A primitive's JSON: its attributes by semantic, its indices and
/// material.
pub fn primitive(
    attributes: &[(&str, usize)],
    indices: Option<usize>,
    material: Option<usize>,
) -> String {
    let attributes: Vec<String> = attributes
        .iter()
        .map(|(name, accessor)| format!(r#""{name}":{accessor}"#))
        .collect();
    let mut fields = vec![format!(r#""attributes":{{{}}}"#, attributes.join(","))];
    if let Some(indices) = indices {
        fields.push(format!(r#""indices":{indices}"#));
    }
    if let Some(material) = material {
        fields.push(format!(r#""material":{material}"#));
    }
    format!("{{{}}}", fields.join(","))
}

fn floats<'a>(values: impl Iterator<Item = &'a f32>) -> Vec<u8> {
    values.flat_map(|v| v.to_le_bytes()).collect()
}

/// Whether the node JSON `node` lists `child` among its children.
fn is_child(node: &str, child: usize) -> bool {
    let Some(start) = node.find(r#""children":["#) else {
        return false;
    };
    let rest = &node[start + 12..];
    let Some(end) = rest.find(']') else {
        return false;
    };
    rest[..end]
        .split(',')
        .any(|c| c.trim().parse::<usize>() == Ok(child))
}
