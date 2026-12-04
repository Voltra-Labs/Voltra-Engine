//! A contact patch of many points, kept as the four that hold it.
//!
//! A face resting on a face clips to as many as eight points, and every
//! point is a constraint the solver visits in every sub-step. Four chosen
//! to span the patch support it as well — the reduction Bullet, Jolt and
//! Rapier make: the deepest point (it must not be lost), the one farthest
//! from it, then on each side of the line through those two the point
//! that adds the most area.

use fanalor_render::glam::Vec3;

use crate::narrow::ContactPoint3D;

/// At most four of `points`, spanning them, given the patch's `normal`.
pub fn to_four(points: &[ContactPoint3D], normal: Vec3) -> Vec<ContactPoint3D> {
    if points.len() <= 4 {
        return points.to_vec();
    }
    let deepest = (0..points.len())
        .min_by(|&i, &j| points[i].separation.total_cmp(&points[j].separation))
        .expect("more than four points");
    let origin = points[deepest].point;
    // Distances in the contact plane: depth along the normal says nothing
    // about how wide the patch is.
    let flat = |point: Vec3| {
        let d = point - origin;
        d - normal * d.dot(normal)
    };
    let farthest = (0..points.len())
        .max_by(|&i, &j| {
            flat(points[i].point)
                .length_squared()
                .total_cmp(&flat(points[j].point).length_squared())
        })
        .expect("more than four points");
    let edge = flat(points[farthest].point);
    let area = |i: usize| normal.dot(edge.cross(flat(points[i].point)));
    let left = (0..points.len())
        .max_by(|&i, &j| area(i).total_cmp(&area(j)))
        .expect("more than four points");
    let right = (0..points.len())
        .min_by(|&i, &j| area(i).total_cmp(&area(j)))
        .expect("more than four points");

    let mut chosen = vec![deepest];
    for index in [farthest, left, right] {
        if !chosen.contains(&index) {
            chosen.push(index);
        }
    }
    chosen.into_iter().map(|index| points[index]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, z: f32, separation: f32) -> ContactPoint3D {
        ContactPoint3D {
            point: Vec3::new(x, 0.0, z),
            separation,
            id: [0, 0, (x * 10.0) as u32, (z * 10.0) as u32],
        }
    }

    #[test]
    fn an_octagon_keeps_the_deepest_and_spans_the_patch() {
        let points: Vec<ContactPoint3D> = (0..8)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 8.0;
                point(angle.cos(), angle.sin(), if i == 3 { -0.05 } else { -0.01 })
            })
            .collect();

        let kept = to_four(&points, Vec3::Y);

        assert_eq!(kept.len(), 4);
        assert!(
            kept.iter().any(|p| p.separation == -0.05),
            "the deepest stays"
        );
        // Spanning: the kept points' bounds cover most of the octagon's.
        let width = kept.iter().map(|p| p.point.x).fold(f32::MIN, f32::max)
            - kept.iter().map(|p| p.point.x).fold(f32::MAX, f32::min);
        let depth = kept.iter().map(|p| p.point.z).fold(f32::MIN, f32::max)
            - kept.iter().map(|p| p.point.z).fold(f32::MAX, f32::min);
        assert!(width * depth > 1.9, "{width} × {depth}");
    }

    #[test]
    fn four_or_fewer_are_left_alone() {
        let points = vec![point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0)];

        assert_eq!(to_four(&points, Vec3::Y), points);
    }
}
