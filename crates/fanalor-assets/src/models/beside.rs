//! A file a model names beside itself — a `.bin` buffer, a texture —
//! confined to the asset root.

use crate::path::AssetPath;

/// The asset path of `relative` — a glTF URI already percent-decoded and
/// judged no other scheme — read from the folder `model` is in.
///
/// `..` may climb out of the model's folder (`../textures/brick.png` is
/// how an exporter shares a texture between models) but never out of the
/// root: this is where a model's URI meets the root's security boundary,
/// and the answer is still checked by [`AssetPath::new`] after.
pub(crate) fn resolve(model: &AssetPath, relative: &str) -> Result<AssetPath, String> {
    let mut parts: Vec<&str> = model.as_str().split('/').collect();
    // The model's own file name.
    parts.pop();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err("it escapes the asset root".to_owned());
                }
            }
            other => parts.push(other),
        }
    }
    AssetPath::new(&parts.join("/")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> AssetPath {
        AssetPath::new("models/props/crate.gltf").expect("a path")
    }

    #[test]
    fn a_file_beside_the_model_and_one_up_resolve_under_the_root() {
        let at = |rel: &str| resolve(&model(), rel).expect(rel).as_str().to_owned();
        assert_eq!(at("crate.bin"), "models/props/crate.bin");
        assert_eq!(at("./tex/a.png"), "models/props/tex/a.png");
        assert_eq!(at("../../textures/a.png"), "textures/a.png");
    }

    #[test]
    fn climbing_out_of_the_root_is_refused() {
        let e = resolve(&model(), "../../../secret.bin").expect_err("escapes");
        assert!(e.contains("escapes the asset root"), "{e}");
        let top = AssetPath::new("crate.gltf").expect("a path");
        assert!(resolve(&top, "../x.bin").is_err());
        // What `AssetPath` refuses is still refused.
        assert!(resolve(&top, "C:/x.bin").is_err());
        assert!(resolve(&top, "..").is_err());
    }
}
