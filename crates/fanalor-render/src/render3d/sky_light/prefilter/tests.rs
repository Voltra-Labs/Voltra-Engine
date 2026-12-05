use super::*;

#[test]
fn mips_go_down_to_eight_and_roughness_spans_them() {
    assert_eq!(cube_mips(256), 6);
    assert_eq!(cube_mips(128), 5);
    assert_eq!(cube_mips(16), 2);
    assert_eq!(cube_mips(8), 1);
    assert_eq!(cube_mips(1), 1);
    assert_eq!(mip_roughness(0, 6), 0.0);
    assert_eq!(mip_roughness(5, 6), 1.0);
    assert_eq!(mip_roughness(0, 1), 0.0);
}

#[test]
fn each_face_looks_down_its_axis_with_the_lookup_s_orientation() {
    let axes = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    for (face, axis) in axes.into_iter().enumerate() {
        assert!(face_direction(face as u32, 0.0, 0.0).abs_diff_eq(axis, 1e-6));
    }
    // +Z's top left (s −1, t −1) is up and to −X; +X's is up and +Z.
    let corner = Vec3::new(-1.0, 1.0, 1.0).normalize();
    assert!(face_direction(4, -1.0, -1.0).abs_diff_eq(corner, 1e-6));
    let corner = Vec3::new(1.0, 1.0, 1.0).normalize();
    assert!(face_direction(0, -1.0, -1.0).abs_diff_eq(corner, 1e-6));
}

#[test]
fn a_mirror_copies_and_a_rough_mip_reads_blurrier_levels() {
    // A 2048 × 1024 panorama into a 256² cube: a mirror texel covers
    // about two panorama texels, a level up.
    let texels = 2048.0 * 1024.0;
    let mirror = PrefilterUniform::new(2, 256, 0.0, texels, 12);
    assert_eq!(mirror.params[0], 2.0);
    assert_eq!(mirror.params[1], 0.0, "no samples: a copy");
    assert!((mirror.params[2] - 0.5 * (texels / (6.0 * 256.0 * 256.0)).log2()).abs() < 1e-4);
    let rough = PrefilterUniform::new(0, 8, 1.0, texels, 12);
    let smooth = PrefilterUniform::new(0, 128, 0.2, texels, 12);
    let mean = |u: &PrefilterUniform| {
        u.samples.iter().map(|s| s[3]).sum::<f32>() / PREFILTER_SAMPLES as f32
    };
    assert!(
        mean(&rough) > mean(&smooth) + 2.0,
        "{} {}",
        mean(&rough),
        mean(&smooth)
    );
    for s in rough.samples.iter().chain(&smooth.samples) {
        assert!((Vec3::new(s[0], s[1], s[2]).length() - 1.0).abs() < 1e-5);
        assert!(s[2] >= 0.0 && (0.0..=11.0).contains(&s[3]), "{s:?}");
    }
    assert_eq!(size_of::<PrefilterUniform>() as u64, UNIFORM_SIZE);
}

#[test]
fn the_prefilter_shader_validates_and_writes_as_webgl2_s_glsl() {
    use wgpu::naga;
    let source = crate::shader::SKY_PREFILTER_3D;
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    crate::shader_check::webgl2(&module, &info).expect("WebGL2 runs it");
    // Its block fits WebGL2's 16 KiB with room to spare.
    let limits = wgpu::Limits::downlevel_webgl2_defaults();
    assert!(UNIFORM_SIZE <= limits.max_uniform_buffer_binding_size);
}
