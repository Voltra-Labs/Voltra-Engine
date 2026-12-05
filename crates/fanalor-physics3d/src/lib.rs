//! 3D rigid bodies: integration, contact detection over `parry3d`, and the
//! solver that resolves them.
//!
//! The 3D twin of `fanalor-physics2d`, with one decision of its own
//! (docs/decisions/3d-overview.md, "Physics: `parry3d` geometry, our dynamics"): the
//! numerical geometry — shapes, contact manifolds with feature ids, mass
//! properties, a mesh's internal edges — is parry's, and everything that is
//! engine is ours. Bodies stay in the `World` as `RigidBody3D` and
//! `Collider3D` (in `fanalor-scene`, as 2D's are); there is no second
//! world to synchronise. This is the only crate that names `parry3d`.
//!
//! [`PhysicsWorld3D`] is the entry point. A step ([`step`]) places every
//! collider ([`colliders`], [`shape`]), sweeps their bounds
//! ([`broad`]), asks parry for manifolds ([`narrow`]) and solves them with
//! 2D's TGS Soft — sub-steps, soft contacts, warm starting by feature,
//! relaxation, restitution — with the same [`SolverParams`] names. The
//! inertia tensor is put in world space at gather ([`body`], [`mass`]).
//!
//! A body is a compound of every collider on it and under it
//! ([`colliders`]); a collider with no body above it is static where the
//! hierarchy puts it. Bodies at rest sleep in islands ([`sleep`]); layers
//! and sensors filter the pairs ([`broad`], [`narrow`]); what begins and
//! ends touching is reported once each ([`events`]).
//!
//! **Not yet**, so its absence is not mistaken for a bug: queries,
//! continuous collision and characters (152); joints (153); gyroscopic
//! torque (a long body spun about an unstable axis does not tumble as it
//! should); rolling resistance; a model's mesh colliders where no renderer
//! loads models (a headless server refuses them, said once).

#![warn(missing_docs)]

pub mod body;
pub mod broad;
pub mod cache;
pub mod colliders;
pub mod constraint;
pub mod events;
pub mod integrate;
pub mod mass;
pub mod narrow;
pub mod outline;
pub mod params;
mod reduce;
pub mod shape;
pub mod sleep;
pub mod softness;
pub mod solve;
pub mod step;
pub mod usable;
pub mod world;

pub use events::{CollisionEvent3D, Touching3D};
pub use narrow::{Contact3D, ContactPoint3D};
pub use params::{SleepParams, SolverParams};
pub use softness::Softness;
pub use world::PhysicsWorld3D;
