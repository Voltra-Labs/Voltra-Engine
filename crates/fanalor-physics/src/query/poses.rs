//! Poses a query reads in place of the world's: how a rewound query
//! ([`crate::rewind`]) asks the world as it was without changing it.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_scene::{Collider2D, Transform2D};

/// By entity, the collider and transform a query uses instead of the
/// world's — or `None`, to find nothing of the entity. An entity it does
/// not name is read from the world as it is.
pub(crate) type Poses = FastMap<Entity, Option<(Collider2D, Transform2D)>>;
