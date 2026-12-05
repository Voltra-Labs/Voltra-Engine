//! Directional shadows through the engine's own frame, headless: the
//! shipped `scenes/shadows3d.ron` — a sun casting, a floating box's shadow
//! on the ground, a grate's cut-out, and a box told not to cast, a glass
//! box and a tile told not to receive, none of which shows a shadow. Each
//! picture is compared with the same frame with the sun's shadows off.
//! Skips without a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{DirectionalLight3D, Name, SceneId, Shadows3D, Transform3D};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

fn open() -> Headless {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    Headless::open(app, &AssetPath::new("scenes/shadows3d.ron").expect("valid"))
        .expect("the shadows sample loads")
}

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join(format!("{name}.png")))
            .expect("the picture is written");
    }
    Some(shot)
}

fn entity(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("{name} is in the scene"))
}

fn position(world: &World, name: &str) -> Vec3 {
    fanalor_scene::hierarchy::world_matrix_3d(world, entity(world, name))
        .translation
        .into()
}

/// The way the sun's light travels: its entity's −Z.
fn sunlight(world: &World) -> Vec3 {
    fanalor_scene::hierarchy::world_matrix_3d(world, entity(world, "Sun"))
        .transform_vector3(Vec3::NEG_Z)
        .normalize()
}

/// Where `name`'s centre would cast on the ground, along the sun.
fn shadow_of(world: &World, name: &str) -> Vec3 {
    let at = position(world, name);
    let d = sunlight(world);
    at + d * (at.y / -d.y)
}

/// The pixel `point` lands on through the scene's camera.
fn pixel_of(world: &World, point: Vec3) -> (u32, u32) {
    let view = fanalor_scene::camera3d::active_view(world, WIDTH as f32 / HEIGHT as f32)
        .expect("a 3D camera");
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let x = (ndc.x * 0.5 + 0.5) * WIDTH as f32;
    let y = (0.5 - ndc.y * 0.5) * HEIGHT as f32;
    (x as u32, y as u32)
}

fn sum(shot: &Screenshot, at: (u32, u32)) -> i32 {
    let p = shot.pixel(at.0, at.1).expect("on the picture");
    i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
}

fn set_shadows(session: &mut Headless, name: &str, shadows: Option<Shadows3D>) {
    let world = session.world_mut();
    let sun = entity(world, name);
    let mut light = *world.get::<DirectionalLight3D>(sun).expect("a sun");
    light.shadows = shadows;
    world.insert(sun, light);
}

/// The sample with its sun's shadows on, then off.
fn on_and_off(name: &str) -> Option<(Headless, Screenshot, Screenshot)> {
    let mut session = open();
    let on = shoot(&mut session, name)?;
    set_shadows(&mut session, "Sun", None);
    let off = shoot(&mut session, &format!("{name}-off"))?;
    Some((session, on, off))
}

#[test]
fn the_floating_box_shadows_the_ground_below_it_along_the_sun() {
    let Some((session, on, off)) = on_and_off("shadows3d") else {
        return;
    };
    let world = session.world();
    let shadow = pixel_of(world, shadow_of(world, "Floating Box"));
    let (lit, dark) = (sum(&off, shadow), sum(&on, shadow));
    assert!(lit - dark > 150, "its shadow: {dark}, unshadowed {lit}");
    // A metre and a half to the side of it, the ground is as lit.
    let beside = pixel_of(
        world,
        shadow_of(world, "Floating Box") + Vec3::new(1.5, 0.0, 1.0),
    );
    assert!((sum(&off, beside) - sum(&on, beside)).abs() <= 3);
}

#[test]
fn what_does_not_cast_or_receive_shows_no_shadow() {
    let Some((session, on, off)) = on_and_off("shadows3d-none") else {
        return;
    };
    let world = session.world();
    for name in ["Shy Box", "Glass Box", "Box Over Tile"] {
        let at = pixel_of(world, shadow_of(world, name));
        let (lit, seen) = (sum(&off, at), sum(&on, at));
        assert!(
            (lit - seen).abs() <= 3,
            "under {name}: {seen} with shadows, {lit} without"
        );
    }
}

#[test]
fn the_grate_casts_its_bars_and_not_its_holes() {
    let Some((session, on, off)) = on_and_off("shadows3d-grate") else {
        return;
    };
    let world = session.world();
    let center = shadow_of(world, "Grate");
    let (mut dark, mut lit, mut total) = (0, 0, 0);
    for i in 0..21 {
        for j in 0..21 {
            let offset = Vec3::new(i as f32 - 10.0, 0.0, j as f32 - 10.0) * 0.06;
            let at = pixel_of(world, center + offset);
            let drop = sum(&off, at) - sum(&on, at);
            total += 1;
            if drop > 60 {
                dark += 1;
            } else if drop.abs() <= 6 {
                lit += 1;
            }
        }
    }
    assert!(dark * 10 > total, "{dark} of {total} under the bars");
    assert!(lit * 4 > total, "{lit} of {total} under the holes");
}

#[test]
fn a_second_sun_with_shadows_is_drawn_unshadowed() {
    let mut session = open();
    // Straight down, shadows on: it would put the floating box's shadow
    // right under it.
    let world = session.world_mut();
    let second = world.spawn();
    world.insert(second, SceneId::new());
    world.insert(second, Name::new("Noon"));
    world.insert(
        second,
        Transform3D::default().with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    world.insert(
        second,
        DirectionalLight3D {
            energy: 0.5,
            shadows: Some(Shadows3D::default()),
            ..DirectionalLight3D::default()
        },
    );
    let Some(with) = shoot(&mut session, "shadows3d-second") else {
        return;
    };
    set_shadows(&mut session, "Noon", None);
    let Some(without) = shoot(&mut session, "shadows3d-second-off") else {
        return;
    };
    let world = session.world();
    let mut below = position(world, "Floating Box");
    below.y = 0.0;
    let at = pixel_of(world, below);
    assert!(
        (sum(&with, at) - sum(&without, at)).abs() <= 3,
        "the second sun casts nothing under the box"
    );
    // The first still casts.
    let first = pixel_of(world, shadow_of(world, "Floating Box"));
    assert!(sum(&without, first) + 100 < sum(&without, below_lit(world)));
}

/// A ground point in no shadow, near the floating box's.
fn below_lit(world: &World) -> (u32, u32) {
    pixel_of(
        world,
        shadow_of(world, "Floating Box") + Vec3::new(1.5, 0.0, 1.0),
    )
}
