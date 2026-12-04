//! A material's numbers as the standard surface reads them: factors out of
//! range clamped, and a normal or occlusion texture's own UV transform
//! warned about, since one transform applies to every texture.

use fanalor_gltf::{parse, Limits, Model};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::png_bytes;

fn read_material(json: impl FnOnce(usize) -> String) -> Model {
    let mut builder = GltfBuilder::new();
    let image = builder.add_image_bytes(&png_bytes(1, 1, [255; 4]), "image/png");
    let texture = builder.add_texture(image);
    builder.uses("KHR_texture_transform");
    let material = builder.add_material_json(json(texture));
    builder.add_quad(Some(material));
    parse(
        builder.to_gltf().as_bytes(),
        &Limits::DEFAULT,
        &mut |uri, _| panic!("nothing should be fetched, but {uri} was"),
    )
    .expect("read")
}

#[test]
fn a_normal_textures_own_transform_is_warned_about() {
    let model = read_material(|texture| {
        format!(
            r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}},
            "normalTexture":{{"index":{texture},
            "extensions":{{"KHR_texture_transform":{{"scale":[4,4]}}}}}}}}"#
        )
    });
    assert!(
        model
            .warnings
            .iter()
            .any(|w| w.contains("KHR_texture_transforms")),
        "{:?}",
        model.warnings
    );
    // The base colour's transform is the one applied.
    assert_eq!(model.materials[0].uv_transform.scale, [1.0, 1.0]);
}

#[test]
fn factors_out_of_range_are_clamped_and_warned_about() {
    let model = read_material(|_| {
        r#"{"pbrMetallicRoughness":{"baseColorFactor":[2,0.5,-1,1],"metallicFactor":3},
        "emissiveFactor":[1e40,0,0]}"#
            .to_owned()
    });
    let m = &model.materials[0];
    assert_eq!(m.base_color, [1.0, 0.5, 0.0, 1.0]);
    assert_eq!(m.metallic, 1.0);
    // 1e40 overflows f32 to infinity: clamped to the emissive range.
    assert_eq!(m.emissive, [1.0, 0.0, 0.0]);
    assert!(
        model
            .warnings
            .iter()
            .any(|w| w.starts_with("material factors")),
        "{:?}",
        model.warnings
    );
}
