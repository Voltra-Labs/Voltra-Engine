//! The pixels round the pointer a pick reads, and what they say: the
//! projection cropped to them, the drawn pixel nearest the pointer, and
//! the world point under it.

use glam::{Mat4, UVec2, Vec2, Vec3, Vec4};

use super::PICK_NONE;

/// How many pixels each side of the pointer a pick reads: a click within
/// three pixels of a thin thing — a wire, a far mesh's edge — still lands
/// on it, the nearest drawn pixel winning.
pub const PICK_RADIUS: u32 = 3;

/// The side of the square a pick reads, in pixels: the pointer's pixel
/// and [`PICK_RADIUS`] round it.
pub const PICK_SIDE: u32 = 2 * PICK_RADIUS + 1;

/// The square of [`PICK_SIDE`] pixels round a pointer's pixel in a view of
/// `size` pixels: what the pick pass draws, through [`crop`](Self::crop),
/// into a target of its own size. The square may reach past the view's
/// edge; those pixels are read as nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickWindow {
    /// The pointer, in pixels from the view's top left: where its ray
    /// runs through, not floored to a pixel.
    pub pointer: Vec2,
    /// The pointer's pixel, from the view's top left.
    pub pixel: UVec2,
    /// The view's size in pixels.
    pub size: UVec2,
}

impl PickWindow {
    /// The square round `pointer` — in pixels from the view's top left —
    /// in a view of `size` pixels; `None` when the pointer is outside the
    /// view, not a number, or the view is empty.
    pub fn new(pointer: Vec2, size: UVec2) -> Option<Self> {
        if size.x == 0 || size.y == 0 || !pointer.is_finite() {
            return None;
        }
        if pointer.x < 0.0 || pointer.y < 0.0 {
            return None;
        }
        let pixel = pointer.floor().as_uvec2();
        if pixel.x >= size.x || pixel.y >= size.y {
            return None;
        }
        Some(Self {
            pointer,
            pixel,
            size,
        })
    }

    /// The centre of the view's pixel `pixel` (from its top left; may be
    /// outside the view) in normalised device coordinates: x right, y up,
    /// −1 to 1 across the view.
    pub fn ndc_of(&self, pixel: Vec2) -> Vec2 {
        let size = self.size.as_vec2();
        Vec2::new(
            2.0 * (pixel.x + 0.5) / size.x - 1.0,
            1.0 - 2.0 * (pixel.y + 0.5) / size.y,
        )
    }

    /// The exact pointer in normalised device coordinates: where a ray
    /// through what was clicked runs, not its pixel's centre.
    pub fn pointer_ndc(&self) -> Vec2 {
        let size = self.size.as_vec2();
        Vec2::new(
            2.0 * self.pointer.x / size.x - 1.0,
            1.0 - 2.0 * self.pointer.y / size.y,
        )
    }

    /// The view's pixel under the window's texel `texel` (column, row from
    /// its top left), as signed pixels — off the view's edge it is negative
    /// or past the size.
    pub fn view_pixel(&self, texel: UVec2) -> Vec2 {
        self.pixel.as_vec2() + texel.as_vec2() - Vec2::splat(PICK_RADIUS as f32)
    }

    /// What multiplies a clip-space position of the view to put the
    /// window's square on the whole of the pick target: x and y scaled by
    /// the view's size over [`PICK_SIDE`] about the square's centre, depth
    /// left alone — so the depth the pass writes is the view's.
    pub fn crop(&self) -> Mat4 {
        let size = self.size.as_vec2();
        let side = PICK_SIDE as f32;
        let centre = self.ndc_of(self.pixel.as_vec2());
        let scale = size / side;
        Mat4::from_cols(
            Vec4::new(scale.x, 0.0, 0.0, 0.0),
            Vec4::new(0.0, scale.y, 0.0, 0.0),
            Vec4::Z,
            Vec4::new(-scale.x * centre.x, -scale.y * centre.y, 0.0, 1.0),
        )
    }
}

/// One pixel of a pick: the id drawn there and its depth (reversed Z: 1 at
/// the near plane, 0 at the far one or where nothing was drawn).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickTexel {
    /// The instance's id, [`PICK_NONE`] where nothing was drawn.
    pub id: u32,
    /// The fragment's depth.
    pub depth: f32,
}

/// A pick read back: its window's [`PICK_SIDE`]² texels, top row first,
/// and the tag the caller asked with.
#[derive(Debug, Clone, PartialEq)]
pub struct PickPixels {
    /// The window drawn.
    pub window: PickWindow,
    /// What the caller tagged the pick with.
    pub tag: u64,
    /// Its texels, row by row from the top.
    pub texels: Vec<PickTexel>,
}

impl PickPixels {
    /// The drawn texel nearest the pointer's — the pointer's own first —
    /// and the view's pixel it is at; `None` when nothing in the window
    /// was drawn. Ties go to the nearer depth, then to the top left, so
    /// the answer does not depend on how the texels are walked. Texels off
    /// the view's edge are never answered.
    pub fn nearest(&self) -> Option<(Vec2, PickTexel)> {
        let side = PICK_SIDE as usize;
        if self.texels.len() != side * side {
            return None;
        }
        let r = PICK_RADIUS as i64;
        let mut best: Option<(i64, f32, usize)> = None;
        for (at, texel) in self.texels.iter().enumerate() {
            if texel.id == PICK_NONE {
                continue;
            }
            let (x, y) = ((at % side) as u32, (at / side) as u32);
            let pixel = self.window.view_pixel(UVec2::new(x, y));
            let size = self.window.size.as_vec2();
            if pixel.x < 0.0 || pixel.y < 0.0 || pixel.x >= size.x || pixel.y >= size.y {
                continue;
            }
            let (dx, dy) = (i64::from(x) - r, i64::from(y) - r);
            let distance = dx * dx + dy * dy;
            let better = match best {
                None => true,
                Some((d, depth, _)) => distance < d || (distance == d && texel.depth > depth),
            };
            if better {
                best = Some((distance, texel.depth, at));
            }
        }
        let (_, _, at) = best?;
        let texel = self.texels[at];
        let pixel = self
            .window
            .view_pixel(UVec2::new((at % side) as u32, (at / side) as u32));
        Some((pixel, texel))
    }
}

/// The world point at `ndc` (normalised device coordinates) and `depth`
/// (reversed Z) through `view_projection` — what a picked pixel's depth
/// says is under it. `None` where the matrix has no inverse, the depth is
/// the far plane's of an infinite projection (0: nothing drawn), or the
/// answer is not finite.
pub fn unproject(view_projection: Mat4, ndc: Vec2, depth: f32) -> Option<Vec3> {
    if !(depth.is_finite() && depth > 0.0 && ndc.is_finite()) {
        return None;
    }
    let inverse = view_projection.inverse();
    if !inverse.is_finite() {
        return None;
    }
    let world = inverse * Vec4::new(ndc.x, ndc.y, depth, 1.0);
    if world.w.abs() <= f32::EPSILON {
        return None;
    }
    let point = world.truncate() / world.w;
    point.is_finite().then_some(point)
}

#[cfg(test)]
mod tests {
    use glam::Affine3A;

    use super::*;
    use crate::render3d::View3D;

    #[test]
    fn a_window_is_refused_outside_the_view() {
        let size = UVec2::new(100, 50);
        assert!(PickWindow::new(Vec2::new(0.0, 0.0), size).is_some());
        assert!(PickWindow::new(Vec2::new(99.9, 49.9), size).is_some());
        assert!(PickWindow::new(Vec2::new(100.0, 10.0), size).is_none());
        assert!(PickWindow::new(Vec2::new(-0.5, 10.0), size).is_none());
        assert!(PickWindow::new(Vec2::new(f32::NAN, 10.0), size).is_none());
        assert!(PickWindow::new(Vec2::new(1.0, 1.0), UVec2::new(0, 10)).is_none());
    }

    #[test]
    fn the_crop_puts_the_window_s_pixels_on_the_target_s() {
        let window = PickWindow::new(Vec2::new(40.3, 12.8), UVec2::new(200, 100)).expect("inside");
        assert_eq!(window.pixel, UVec2::new(40, 12));
        let crop = window.crop();
        let side = PICK_SIDE as f32;
        for (tx, ty) in [(0, 0), (PICK_RADIUS, PICK_RADIUS), (PICK_SIDE - 1, 2)] {
            let ndc = window.ndc_of(window.view_pixel(UVec2::new(tx, ty)));
            // A point at that NDC, at w = 3 to check the perspective divide.
            let clip = crop * Vec4::new(ndc.x * 3.0, ndc.y * 3.0, 0.4 * 3.0, 3.0);
            let target = clip.truncate() / clip.w;
            let expected = Vec2::new(
                2.0 * (tx as f32 + 0.5) / side - 1.0,
                1.0 - 2.0 * (ty as f32 + 0.5) / side,
            );
            assert!(
                (target.truncate() - expected).length() < 1.0e-4,
                "texel ({tx}, {ty}): {target:?} vs {expected:?}"
            );
            assert!((target.z - 0.4).abs() < 1.0e-6, "depth kept");
        }
    }

    fn pixels(window: PickWindow, drawn: &[(u32, u32, u32, f32)]) -> PickPixels {
        let side = PICK_SIDE as usize;
        let mut texels = vec![
            PickTexel {
                id: PICK_NONE,
                depth: 0.0
            };
            side * side
        ];
        for &(x, y, id, depth) in drawn {
            texels[y as usize * side + x as usize] = PickTexel { id, depth };
        }
        PickPixels {
            window,
            tag: 7,
            texels,
        }
    }

    #[test]
    fn the_nearest_drawn_texel_wins_and_off_view_texels_never_do() {
        let window = PickWindow::new(Vec2::new(50.0, 50.0), UVec2::new(100, 100)).expect("in");
        let none = pixels(window, &[]);
        assert_eq!(none.nearest(), None);
        let c = PICK_RADIUS;
        let picked = pixels(window, &[(c + 2, c, 4, 0.5), (c, c + 1, 9, 0.2)]);
        let (pixel, texel) = picked.nearest().expect("drawn");
        assert_eq!(texel.id, 9, "one pixel away beats two");
        assert_eq!(pixel, Vec2::new(50.0, 51.0));
        // Two at the same distance: the nearer depth (reversed Z: larger).
        let tie = pixels(window, &[(c + 1, c, 4, 0.3), (c - 1, c, 5, 0.6)]);
        assert_eq!(tie.nearest().expect("drawn").1.id, 5);
        // At the corner of the view, the texels off it are ignored.
        let corner = PickWindow::new(Vec2::new(0.0, 0.0), UVec2::new(100, 100)).expect("in");
        let off = pixels(corner, &[(0, 0, 3, 0.9)]);
        assert_eq!(off.nearest(), None, "texel (0, 0) is 3 px off the view");
    }

    #[test]
    fn a_picked_depth_unprojects_to_the_point_drawn() {
        let eye = Affine3A::from_translation(Vec3::new(1.0, 2.0, 8.0));
        for view in [
            View3D::perspective(eye, 1.0, 1.5, 0.05, None),
            View3D::orthographic(eye, 3.0, 1.5, 0.05, 100.0),
        ] {
            let vp = view.view_projection();
            let point = Vec3::new(1.3, 1.6, -4.0);
            let clip = vp * point.extend(1.0);
            let ndc = clip.truncate() / clip.w;
            let back = unproject(vp, ndc.truncate(), ndc.z).expect("a point");
            assert!((back - point).length() < 1.0e-3, "{back:?} vs {point:?}");
        }
        let vp = View3D::perspective(eye, 1.0, 1.5, 0.05, None).view_projection();
        assert_eq!(unproject(vp, Vec2::ZERO, 0.0), None, "nothing drawn");
        assert_eq!(unproject(vp, Vec2::ZERO, f32::NAN), None);
    }
}
