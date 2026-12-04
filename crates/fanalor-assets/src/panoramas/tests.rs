use std::path::Path;

use super::*;

/// Writes a `width` × `height` Radiance file of one colour at `name`.
fn write_hdr(root: &Path, name: &str, (width, height): (u32, u32), color: [f32; 3]) {
    let texels = vec![image::Rgb(color); (width * height) as usize];
    let mut bytes = Vec::new();
    image::codecs::hdr::HdrEncoder::new(&mut bytes)
        .encode(&texels, width as usize, height as usize)
        .expect("encodes");
    let path = root.join(name);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).expect("a folder");
    }
    std::fs::write(path, bytes).expect("written");
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

#[test]
fn a_panorama_loads_once_under_a_stable_handle() {
    let root = fanalor_testkit::scratch_root();
    write_hdr(&root, "skies/dusk.hdr", (16, 8), [2.0, 1.0, 0.5]);
    let mut panoramas = Panoramas::new(&*root, 2048);
    let handle = panoramas.load(&path("skies/dusk.hdr"));
    assert_eq!(
        panoramas.load(&path("skies//dusk.hdr")),
        handle,
        "one path, one handle"
    );
    let panorama = panoramas.get(handle).expect("loaded");
    assert_eq!((panorama.width(), panorama.height()), (16, 8));
    assert_eq!(panorama.texels()[0], [2.0, 1.0, 0.5]);
    assert_eq!(panoramas.revision(handle), 0);
    assert_eq!(
        panoramas.by_path_handle(&path("skies/dusk.hdr")),
        Some(handle)
    );
}

#[test]
fn a_4096_wide_file_on_a_2048_limit_is_downsampled_as_it_loads() {
    let root = fanalor_testkit::scratch_root();
    write_hdr(&root, "wide.hdr", (4096, 2048), [1.0; 3]);
    let mut panoramas = Panoramas::new(&*root, 2048);
    let handle = panoramas.load(&path("wide.hdr"));
    let kept = panoramas.get(handle).expect("loaded");
    assert_eq!((kept.width(), kept.height()), (2048, 1024));
    assert_eq!(panoramas.limit(), 2048);
}

#[test]
fn a_missing_or_too_large_file_holds_its_reason_and_a_reload_repairs_it() {
    let root = fanalor_testkit::scratch_root();
    let mut panoramas = Panoramas::new(&*root, 2048);
    let missing = panoramas.load(&path("skies/none.hdr"));
    let why = panoramas.get(missing).expect_err("missing");
    assert!(
        why.contains("none.hdr") && why.contains("could not be read"),
        "{why}"
    );
    assert_eq!(
        panoramas.load(&path("skies/none.hdr")),
        missing,
        "cached, said once"
    );

    // Refused from the header, with the reason.
    std::fs::write(
        root.join("huge.hdr"),
        "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 8192 +X 16384\n",
    )
    .expect("written");
    let huge = panoramas.load(&path("huge.hdr"));
    let why = panoramas.get(huge).expect_err("too large");
    assert!(
        why.contains("16384 × 8192") && why.contains("8192 × 4096"),
        "{why}"
    );

    // The file appears: the reload reads it under the same handle.
    write_hdr(&root, "skies/none.hdr", (4, 2), [0.25; 3]);
    assert!(panoramas.reload(&path("skies/none.hdr")));
    assert_eq!(
        panoramas.get(missing).expect("repaired").texels()[0],
        [0.25; 3]
    );
    assert_eq!(panoramas.revision(missing), 1);
}

#[test]
fn a_reload_swaps_the_pixels_and_a_failed_one_keeps_them() {
    let root = fanalor_testkit::scratch_root();
    write_hdr(&root, "sky.hdr", (8, 4), [1.0, 0.0, 0.0]);
    let mut panoramas = Panoramas::new(&*root, 2048);
    let handle = panoramas.load(&path("sky.hdr"));
    write_hdr(&root, "sky.hdr", (8, 4), [0.0, 0.0, 1.0]);
    assert!(panoramas.reload(&path("sky.hdr")));
    assert_eq!(
        panoramas.get(handle).expect("swapped").texels()[0],
        [0.0, 0.0, 1.0]
    );
    assert_eq!(panoramas.revision(handle), 1);
    // Truncated mid-save: the blue stays.
    std::fs::write(root.join("sky.hdr"), b"#?RADIANCE\n").expect("written");
    assert!(!panoramas.reload(&path("sky.hdr")));
    assert_eq!(
        panoramas.get(handle).expect("kept").texels()[0],
        [0.0, 0.0, 1.0]
    );
    assert_eq!(panoramas.revision(handle), 1);
    // A path never asked for is not read.
    assert!(!panoramas.reload(&path("other.hdr")));
}

#[test]
fn a_mounted_pack_serves_a_panorama_as_the_web_build_reads_it() {
    let root = std::env::temp_dir().join(format!("fanalor-panorama-pack-{}", std::process::id()));
    let scratch = fanalor_testkit::scratch_root();
    write_hdr(&scratch, "sky.hdr", (4, 2), [3.0; 3]);
    let bytes = std::fs::read(scratch.join("sky.hdr")).expect("read");
    crate::fs::mount(&root, [("skies/packed.hdr".to_owned(), bytes)]);
    let mut panoramas = Panoramas::new(&root, 2048);
    let handle = panoramas.load(&path("skies/packed.hdr"));
    assert_eq!(
        panoramas.get(handle).expect("from the pack").texels()[0],
        [3.0; 3]
    );
    crate::fs::unmount(&root);
}

#[test]
fn a_panorama_unnamed_for_its_frames_is_let_go_and_read_again_when_named() {
    let root = fanalor_testkit::scratch_root();
    write_hdr(&root, "kept.hdr", (4, 2), [1.0; 3]);
    write_hdr(&root, "gone.hdr", (4, 2), [2.0; 3]);
    let mut panoramas = Panoramas::new(&*root, 2048);
    let kept = panoramas.load(&path("kept.hdr"));
    let gone = panoramas.load(&path("gone.hdr"));
    let broken = panoramas.load(&path("none.hdr"));
    for _ in 0..UNNAMED_FRAMES_KEPT {
        panoramas.tick();
        panoramas.load(&path("kept.hdr"));
    }
    assert!(panoramas.get(gone).is_ok(), "kept for its frames");
    panoramas.tick();
    panoramas.load(&path("kept.hdr"));
    assert!(panoramas.get(kept).is_ok(), "named every frame, kept");
    let why = panoramas.get(gone).expect_err("let go");
    assert!(why.contains("let go"), "{why}");
    assert_eq!(panoramas.by_path_handle(&path("gone.hdr")), None);
    assert!(
        panoramas.get(broken).is_err()
            && panoramas.by_path_handle(&path("none.hdr")) == Some(broken),
        "a broken path keeps its reason, said once"
    );
    assert_eq!(panoramas.len(), 2, "kept and the broken stand-in");
    let again = panoramas.load(&path("gone.hdr"));
    assert_eq!(
        panoramas.get(again).expect("read again").texels()[0],
        [2.0; 3]
    );
}
