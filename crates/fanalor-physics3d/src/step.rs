//! One fixed step of the 3D world: find what touches, then solve it away.

use fanalor_assets::Meshes;
use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::Vec3;
use fanalor_scene::BodyType;

use crate::body::SolverBodies;
use crate::broad;
use crate::cache::ImpulseCache;
use crate::colliders::{Placed, ShapeCache};
use crate::constraint::{prepare, ContactConstraint};
use crate::integrate::{integrate_positions, integrate_velocities};
use crate::narrow::{Contact3D, Narrow, PARALLEL_PAIRS};
use crate::params::SolverParams;
use crate::sleep::{Settle, Sleep};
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
    /// Which bodies are asleep, and how each was left.
    pub sleep: Sleep,
}

impl StepState {
    /// Forgets everything: a new scene.
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.narrow.clear();
        self.impulses.clear();
        self.constraints.clear();
        self.warnings.reset();
        self.sleep.clear();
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

/// What a step found.
#[derive(Debug, Clone, Default)]
pub struct Stepped {
    /// Every solid contact it began with, solved or resting.
    pub contacts: Vec<Contact3D>,
    /// Every pair of sides touching ([`crate::events`]): the two, and
    /// whether through a sensor. A pair may be given more than once.
    pub touching: Vec<(Entity, Entity, bool)>,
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
/// Sleep ([`crate::sleep`]) wraps it: a sleeper something disturbed
/// wakes before the collide, an island touched by something awake wakes
/// after it, only a contact with an awake dynamic body on one side is
/// solved — the rest keep their impulses warm — and the bodies that rested
/// long enough go to sleep at the end.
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
) -> Stepped {
    // A step of no time changes nothing, and dividing the speculative gap
    // by it would be an infinite bias. The cache is left alone: a frame that
    // owed no step must not forget contacts that are still there.
    if !(dt > 0.0 && dt.is_finite()) {
        return Stepped::default();
    }
    let margin = params.margin();
    let shared = jobs.is_some();

    let collide = fanalor_profile::scope("collide 3d");
    let placed = state.shapes.place(world, meshes, margin);
    if params.sleep.enabled {
        state.sleep.wake_disturbed(world, &placed);
    } else {
        state.sleep.clear();
    }
    state.start_jobs(placed.len() >= broad::PARALLEL_COLLIDERS, shared);
    let pairs = broad::sweep(&placed, jobs.or(state.jobs.as_ref()));
    state.start_jobs(pairs.pairs.len() >= PARALLEL_PAIRS, shared);
    let pool = jobs.or(state.jobs.as_ref());
    let collided = state.narrow.collide(&placed, &pairs.pairs, margin, pool);
    let contacts = collided.contacts;
    fanalor_profile::count("contacts 3d", contacts.len() as f64);
    // Sleep's bookkeeping only while something sleeps: an awake pile pays
    // nothing for it here.
    let resting = if state.sleep.any_asleep() {
        let links: Vec<(Entity, Entity)> = contacts.iter().map(|c| (c.body_a, c.body_b)).collect();
        state.sleep.wake_on_new_contacts(&contacts);
        state.sleep.wake_islands(world, &links);
        // A contact with nothing awake and dynamic on it — a sleeper on the
        // floor, two sleepers in a pile — is not solved: nothing in it moves.
        contacts
            .iter()
            .filter(|contact| {
                !state.sleep.is_awake_dynamic(world, contact.body_a)
                    && !state.sleep.is_awake_dynamic(world, contact.body_b)
            })
            .map(|contact| (contact.a, contact.b))
            .collect()
    } else {
        FastSet::default()
    };
    let only_awake: Vec<Contact3D>;
    let solved: &[Contact3D] = if resting.is_empty() {
        &contacts
    } else {
        only_awake = contacts
            .iter()
            .filter(|contact| !resting.contains(&(contact.a, contact.b)))
            .copied()
            .collect();
        &only_awake
    };
    let touching = sides(&contacts, &collided.sensors, &placed);
    drop(collide);

    let _solve = fanalor_profile::scope("solve 3d");
    let mut bodies = SolverBodies::gather(world, &placed, &state.sleep, &mut state.warnings);
    let h = params.sub_step(dt);
    let mut constraints = std::mem::take(&mut state.constraints);
    prepare(
        &mut constraints,
        solved,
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
    if !resting.is_empty() {
        state.impulses.keep(|pair| resting.contains(&pair));
    }
    state.impulses.commit();
    let stepped: Vec<Entity> = (0..bodies.len())
        .map(|index| bodies.get(index))
        .filter(|body| !body.asleep && body.body_type != BodyType::Static)
        .map(|body| body.entity)
        .collect();
    bodies.scatter(world);
    state.constraints = constraints;
    let solved_links: Vec<(Entity, Entity)> = solved.iter().map(|c| (c.body_a, c.body_b)).collect();
    state.sleep.settle(
        world,
        Settle {
            stepped: &stepped,
            links: &solved_links,
            placed: &placed,
            dt,
        },
        &params.sleep,
    );
    Stepped { contacts, touching }
}

/// The pairs of sides touching: a solid contact's two bodies, and a
/// sensor overlap's — the sensor itself, the other's body unless it is a
/// sensor too.
fn sides(
    contacts: &[Contact3D],
    sensors: &[(usize, usize)],
    placed: &[Placed],
) -> Vec<(Entity, Entity, bool)> {
    let side = |collider: &Placed| {
        if collider.sensor {
            collider.entity
        } else {
            collider.owner
        }
    };
    contacts
        .iter()
        .map(|contact| (contact.body_a, contact.body_b, false))
        .chain(
            sensors
                .iter()
                .map(|&(a, b)| (side(&placed[a]), side(&placed[b]), true)),
        )
        .collect()
}
