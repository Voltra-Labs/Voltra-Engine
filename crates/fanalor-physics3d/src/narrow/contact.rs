//! A contact as the solver reads it, and how one of parry's manifolds
//! becomes one.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use parry3d::math::Pose;
use parry3d::query::ContactManifold;

use crate::colliders::Placed;
use crate::reduce;

/// Most points a contact keeps. A box face on a box face clips to as many
/// as eight; four spanning the patch hold it as well and cost half.
pub const MAX_POINTS: usize = 4;

/// One point of a [`Contact3D`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContactPoint3D {
    /// Where, in the world: midway between the two surfaces.
    pub point: Vec3,
    /// How far apart the surfaces are along the normal: negative while
    /// they overlap, positive for a speculative point not yet touching.
    pub separation: f32,
    /// What it is between, for warm starting: the two sub-shapes (a mesh's
    /// triangles) and the two features (parry's packed feature ids).
    pub id: [u32; 4],
}

/// Where two colliders touch: one normal, up to [`MAX_POINTS`] points.
///
/// The normal points from `a` to `b`. A pair touching across several of a
/// mesh's triangles is several contacts, one per triangle. `a` and `b` are
/// the colliders; `body_a` and `body_b` what they move with — their
/// compounds' bodies, or themselves when static — which is what the
/// solver pushes and the events name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact3D {
    /// The lower collider entity of the pair.
    pub a: Entity,
    /// The higher collider entity of the pair.
    pub b: Entity,
    /// What `a` moves with: its body, or `a` itself when static.
    pub body_a: Entity,
    /// What `b` moves with.
    pub body_b: Entity,
    /// Unit length, from `a` towards `b`.
    pub normal: Vec3,
    /// The two colliders' materials mixed by
    /// [`PhysicsMaterial::combine`](fanalor_scene::PhysicsMaterial::combine).
    pub friction: f32,
    /// Mixed the same way.
    pub restitution: f32,
    points: [ContactPoint3D; MAX_POINTS],
    count: u8,
}

impl Contact3D {
    /// The points, at least one.
    pub fn points(&self) -> &[ContactPoint3D] {
        &self.points[..self.count as usize]
    }

    /// The deepest point's separation: how far the pair overlaps.
    pub fn separation(&self) -> f32 {
        self.points()
            .iter()
            .map(|point| point.separation)
            .fold(f32::INFINITY, f32::min)
    }
}

/// One manifold, in world space, its points reduced to [`MAX_POINTS`].
pub(super) fn contact_of(
    a: &Placed,
    b: &Placed,
    manifold: &ContactManifold<(), ()>,
    all: &mut Vec<ContactPoint3D>,
) -> Option<Contact3D> {
    if manifold.points.is_empty() {
        return None;
    }
    // A manifold of a mesh is in the triangle's frame, which parry gives
    // when it is not the shape's own.
    let (sub_a, sub_b) = match &manifold.subshape_poses {
        Some(poses) => (
            poses.pos1.unwrap_or(Pose::IDENTITY),
            poses.pos2.unwrap_or(Pose::IDENTITY),
        ),
        None => (Pose::IDENTITY, Pose::IDENTITY),
    };
    let frame_a = a.pose * sub_a;
    let frame_b = b.pose * sub_b;
    let normal = (frame_a.rotation * manifold.local_n1).normalize_or_zero();
    if normal == Vec3::ZERO {
        return None;
    }
    all.clear();
    all.extend(
        manifold
            .points
            .iter()
            .map(|tracked| {
                let on_a = frame_a * tracked.local_p1;
                let on_b = frame_b * tracked.local_p2;
                ContactPoint3D {
                    point: (on_a + on_b) * 0.5,
                    separation: tracked.dist,
                    id: [
                        manifold.subshape1,
                        manifold.subshape2,
                        tracked.fid1.0,
                        tracked.fid2.0,
                    ],
                }
            })
            .filter(|point| point.point.is_finite() && point.separation.is_finite()),
    );
    if all.is_empty() {
        return None;
    }
    let reduced;
    let chosen: &[ContactPoint3D] = if all.len() > MAX_POINTS {
        reduced = reduce::to_four(all, normal);
        &reduced
    } else {
        all
    };
    let mut points = [ContactPoint3D::default(); MAX_POINTS];
    for (slot, point) in points.iter_mut().zip(chosen) {
        *slot = *point;
    }
    let (friction, restitution) =
        fanalor_scene::PhysicsMaterial::combine(a.material.as_ref(), b.material.as_ref());
    Some(Contact3D {
        a: a.entity,
        b: b.entity,
        body_a: a.owner,
        body_b: b.owner,
        normal,
        friction,
        restitution,
        points,
        count: chosen.len().min(MAX_POINTS) as u8,
    })
}
