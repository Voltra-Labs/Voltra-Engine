//! One fixed step of the 3D world: find what touches, then solve it away.

use fanalor_assets::Meshes;
use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::glam::Vec3;

use crate::body::SolverBodies;
use crate::broad;
use crate::cache::ImpulseCache;
use crate::colliders::ShapeCache;
use crate::constraint::{prepare, ContactConstraint};
use crate::integrate::{integrate_positions, integrate_velocities};
use crate::narrow::{Contact3D, Narrow, PARALLEL_PAIRS};
use crate::params::SolverParams;
use crate::solve::{apply_restitution, solve, store, warm_start};
use crate::usable::Warnings;

/// Most workers a world's own pool has. The parallel phases are about a
/// third of a big step; past three workers (four threads with the caller)
/// the gate gained nothing measurable, and a pool per world sized to every
/// core competes with every other pool the engine keeps (stage 148
/// review). An engine that has a pool hands it in instead.
pub const OWN_WORKERS: usize = 3;

/// What a step keeps between calls: geometry, parry's per-pair state and
/// the impulses.
#[derive(Debug, Default)]
pub struct StepState {
    /// Every collider's parry geometry.
    pub shapes: ShapeCache,
    /// Every overlapping pair's manifolds.
    pub narrow: Narrow,
    /// Every contact point's last impulses.
    pub impulses: ImpulseCache,
    /// The constraints' storage, reused: only the step that fills it reads it.
    pub constraints: Vec<ContactConstraint>,
    /// The world's own threads, used when no pool is handed in: made the
    /// first time a step has [`broad::PARALLEL_COLLIDERS`] colliders or
    /// [`PARALLEL_PAIRS`] pairs (a small scene never starts one), and at
    /// most [`OWN_WORKERS`] of them.
    pub jobs: Option<JobPool>,
    /// What was said about bodies the step cannot simulate as they are.
    pub warnings: Warnings,
}

impl StepState {
    /// Forgets everything: a new scene.
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.narrow.clear();
        self.impulses.clear();
        self.constraints.clear();
        self.warnings.reset();
    }

    /// Starts the world's own threads the first time a step is `big`
    /// enough to want them and none were handed in; they then stay.
    fn start_jobs(&mut self, big: bool, shared: bool) {
        if big && !shared && self.jobs.is_none() {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            self.jobs = Some(JobPool::new(cores.saturating_sub(1).min(OWN_WORKERS)));
        }
    }
}

/// Advances `world` by `dt` and returns the contacts it began with.
///
/// TGS Soft (`fanalor-physics2d`'s `step` argues each part): collide once
/// from the start of the step; prepare; sub-step — integrate velocities,
/// warm start, solve with the soft bias, integrate positions, relax
/// without it; restitution; store the impulses. Warm start and relaxation
/// run in every sub-step, which is Box2D v3's loop and 2D's for its joints
/// (2D's contacts do both once per step); why is in the loop below. The
/// contacts describe the step's start, the one-step lag the debug overlay
/// draws in 2D too.
///
/// `jobs` is a pool to share — the engine's — for the parallel phases
/// (sweep, narrow phase, prepare); without one, a big step starts the
/// world's own, small one.
pub fn step(
    world: &mut World,
    state: &mut StepState,
    meshes: &Meshes,
    params: &SolverParams,
    gravity: Vec3,
    dt: f32,
    jobs: Option<&JobPool>,
) -> Vec<Contact3D> {
    // A step of no time changes nothing, and dividing the speculative gap
    // by it would be an infinite bias. The cache is left alone: a frame that
    // owed no step must not forget contacts that are still there.
    if !(dt > 0.0 && dt.is_finite()) {
        return Vec::new();
    }
    let margin = params.margin();
    let shared = jobs.is_some();

    let collide = fanalor_profile::scope("collide 3d");
    let placed = state.shapes.place(world, meshes, margin);
    state.start_jobs(placed.len() >= broad::PARALLEL_COLLIDERS, shared);
    let pairs = broad::sweep(&placed, jobs.or(state.jobs.as_ref()));
    state.start_jobs(pairs.pairs.len() >= PARALLEL_PAIRS, shared);
    let pool = jobs.or(state.jobs.as_ref());
    let contacts = state.narrow.collide(&placed, &pairs.pairs, margin, pool);
    fanalor_profile::count("contacts 3d", contacts.len() as f64);
    drop(collide);

    let _solve = fanalor_profile::scope("solve 3d");
    let mut bodies = SolverBodies::gather(world, &placed, &mut state.warnings);
    let h = params.sub_step(dt);
    let mut constraints = std::mem::take(&mut state.constraints);
    prepare(
        &mut constraints,
        &contacts,
        &bodies,
        params.softness(h),
        &state.impulses,
        params.warm_starting,
        jobs.or(state.jobs.as_ref()),
    );
    // Box2D v3's loop, which 2D already runs for its joints: every sub-step
    // warm starts, solves with the bias, moves, then relaxes without it. The
    // accumulated impulse is then one sub-step's, which is what the soft
    // spring's `impulse_scale` leaks against; carried across a whole step
    // instead it is four times that, and a ten-box stack sinks a
    // centimetre per contact under its own weight.
    for _ in 0..params.sub_steps.max(1) {
        integrate_velocities(&mut bodies, gravity, h, params.max_rotation);
        warm_start(&constraints, &mut bodies);
        solve(
            &mut constraints,
            &mut bodies,
            h,
            true,
            params.max_push_speed,
        );
        integrate_positions(&mut bodies, h);
        // Relaxation: the same solve without the bias, and deliberately
        // without moving anything after it.
        solve(
            &mut constraints,
            &mut bodies,
            h,
            false,
            params.max_push_speed,
        );
    }
    apply_restitution(&mut constraints, &mut bodies, params.restitution_threshold);
    store(&constraints, &mut state.impulses);
    state.impulses.commit();
    bodies.scatter(world);
    state.constraints = constraints;
    contacts
}
