//! 2D rigid bodies: integration, contact detection and the solver that
//! resolves them.
//!
//! The components are in `fanalor-scene`, not here: `ComponentRegistry` lives
//! there, and registering physics components from there would need
//! `fanalor-scene → fanalor-physics2d`, while integration needs `Transform2D` and so
//! needs the edge back. This crate is the simulation over those components and
//! holds nothing a scene file contains.
//!
//! [`PhysicsWorld2D`] is the entry point: it owns the fixed clock, the solver's
//! tuning and the contact impulses that have to survive from one step to the
//! next. The solver is TGS Soft — sub-stepping, warm starting, soft constraints
//! and relaxation — and [`solver`] documents each piece where it lives. Bodies
//! rotate; every shape — box, circle, capsule, convex polygon — is oriented,
//! and a contact carries up to two points ([`narrow`]).
//!
//! Bodies at rest sleep, by island, and wake when disturbed — [`sleep`].
//!
//! [`query`] asks the world without stepping it — rays, points, boxes and
//! shape casts — and [`character`] moves a game's character with them.
//! [`rewind`] asks the same of the world as it was a moment ago: a ring of
//! past collider poses, for a server's lag-compensated hit tests.
//!
//! A fast body stops at what it meets instead of passing through it in one
//! step: against static geometry always, against moving bodies when it is a
//! `RigidBody2D::bullet` — continuous collision, by speculative contacts ahead
//! of the solve and a time of impact after it (`continuous`).
//!
//! What is not simulated yet, so that its absence is not mistaken for a bug:
//! **rolling resistance** (a circle on a floor rolls forever), and a fast
//! body that is not a bullet still passes through a thin *moving* one. Mass ratios
//! past roughly a hundred to one squeeze the lighter body out sideways rather
//! than holding it, which is the ordinary limit of an impulse solver.

#![warn(missing_docs)]

pub mod broad;
pub mod character;
pub mod clock;
mod continuous;
pub mod debug;
pub mod events;
mod geometry;
/// The fast entity-keyed maps, which live in `fanalor-ecs` beside the type
/// they hash.
pub use fanalor_ecs::hash;
pub mod integrate;
pub mod narrow;
pub mod one_way;
pub mod query;
pub mod rewind;
pub mod sleep;
pub mod solver;
pub mod step;
pub mod world;

pub use broad::{candidate_pairs, sweep, Sweep};
pub use character::{move_and_slide, Slide2D};
pub use clock::PhysicsClock;
pub use events::{CollisionEvent2D, JointBroken, Touch, Touching};
pub use integrate::{integrate_positions, integrate_velocities};
pub use narrow::{Contact2D, Manifold, ManifoldPoint};
pub use one_way::OneWayPasses;
pub use query::{QueryFilter, RayHit2D, ShapeHit2D};
pub use rewind::{PoseHistory2D, Rewound2D};
pub use sleep::{Sleep, SleepParams};
pub use solver::{ImpulseCache, Softness, SolverBodies, SolverParams};
pub use step::{step, step_sleeping, Overlaps, Stepped};
pub use world::PhysicsWorld2D;

/// The 0.4 names of the types renamed for their dimension in 0.5, kept for
/// 0.5 only so a game moves at its own pace: each is the suffixed type, and
/// using it warns with the new name.
mod renamed {
    #![allow(missing_docs)]

    #[deprecated(since = "0.5.0", note = "renamed `CollisionEvent2D`")]
    pub type CollisionEvent = crate::CollisionEvent2D;
    #[deprecated(since = "0.5.0", note = "renamed `Contact2D`")]
    pub type Contact = crate::Contact2D;
    #[deprecated(since = "0.5.0", note = "renamed `PhysicsWorld2D`")]
    pub type PhysicsWorld = crate::PhysicsWorld2D;
    #[deprecated(since = "0.5.0", note = "renamed `PoseHistory2D`")]
    pub type PoseHistory = crate::PoseHistory2D;
    #[deprecated(since = "0.5.0", note = "renamed `RayHit2D`")]
    pub type RayHit = crate::RayHit2D;
    #[deprecated(since = "0.5.0", note = "renamed `Rewound2D`")]
    pub type Rewound<'w> = crate::Rewound2D<'w>;
    #[deprecated(since = "0.5.0", note = "renamed `ShapeHit2D`")]
    pub type ShapeHit = crate::ShapeHit2D;
    #[deprecated(since = "0.5.0", note = "renamed `Slide2D`")]
    pub type Slide = crate::Slide2D;
}
#[allow(deprecated)]
pub use renamed::{
    CollisionEvent, Contact, PhysicsWorld, PoseHistory, RayHit, Rewound, ShapeHit, Slide,
};
