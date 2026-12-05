//! What every 3D physics test builds its scene from.

#![allow(dead_code)]

use fanalor_assets::Meshes;
use fanalor_ecs::{Entity, World};
use fanalor_physics3d::PhysicsWorld3D;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{Collider3D, PhysicsMaterial, RigidBody3D, SceneId, Transform3D};

/// 60 Hz, the gate's rate.
pub const DT: f32 = 1.0 / 60.0;

/// Earth's gravity, down.
pub const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);

/// A scene and the simulation stepping it.
pub struct Scene {
    pub world: World,
    pub physics: PhysicsWorld3D,
    pub meshes: Meshes,
}

impl Scene {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            physics: PhysicsWorld3D::new(),
            meshes: Meshes::new(),
        }
    }

    /// A scene whose bodies never sleep: for a test of the solver itself,
    /// which a body asleep would no longer exercise.
    pub fn sleepless() -> Self {
        let mut scene = Self::new();
        scene.physics.params_mut().sleep.enabled = false;
        scene
    }

    /// One fixed step.
    pub fn step(&mut self) {
        self.physics
            .step_once(&mut self.world, &self.meshes, GRAVITY, DT);
    }

    /// `seconds` of fixed steps.
    pub fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT).round() as usize {
            self.step();
        }
    }

    /// An entity with an identity, as a scene's are.
    pub fn spawn(&mut self, transform: Transform3D) -> Entity {
        let entity = self.world.spawn();
        self.world.insert(entity, SceneId::new());
        self.world.insert(entity, transform);
        entity
    }

    /// A static floor, its top at y = 0, `half` metres to each side.
    pub fn floor(&mut self, half: f32) -> Entity {
        let floor = self.spawn(Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)));
        self.world
            .insert(floor, Collider3D::cuboid(Vec3::new(half, 0.5, half)));
        floor
    }

    /// A dynamic body of `collider` and `mass` at `at`.
    pub fn body(&mut self, at: Vec3, collider: Collider3D, mass: f32) -> Entity {
        let body = self.spawn(Transform3D::from_translation(at));
        self.world.insert(body, collider);
        self.world.insert(body, RigidBody3D::new_dynamic(mass));
        body
    }

    /// Gives `entity` this surface.
    pub fn surface(&mut self, entity: Entity, friction: f32, restitution: f32) {
        self.world.insert(
            entity,
            PhysicsMaterial {
                friction,
                restitution,
            },
        );
    }

    pub fn position(&self, entity: Entity) -> Vec3 {
        self.transform(entity).translation
    }

    pub fn rotation(&self, entity: Entity) -> Quat {
        self.transform(entity).rotation
    }

    pub fn transform(&self, entity: Entity) -> Transform3D {
        *self.world.get::<Transform3D>(entity).expect("a transform")
    }

    pub fn velocity(&self, entity: Entity) -> Vec3 {
        self.world
            .get::<RigidBody3D>(entity)
            .expect("a body")
            .velocity
    }

    pub fn body_mut(&mut self, entity: Entity) -> &mut RigidBody3D {
        self.world.get_mut::<RigidBody3D>(entity).expect("a body")
    }
}
