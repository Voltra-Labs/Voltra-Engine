//! A 0.4 game naming the 2D physics types the old way through
//! `fanalor_core` still builds in 0.5: each name is a deprecated alias of
//! its `…2D` successor (the warning is allowed here, as a game would see
//! it), so the two are one type.

#![allow(deprecated)]

use fanalor_core::{CollisionEvent, Contact, RayHit, Rewound, ShapeHit, Slide};
use fanalor_core::{CollisionEvent2D, Contact2D, RayHit2D, Rewound2D, ShapeHit2D, Slide2D};

/// Compiles only when `Old` and `New` are the same type.
fn same<Old, New>(old: Option<Old>) -> Option<New>
where
    Old: Into<New>,
{
    old.map(Into::into)
}

#[test]
fn the_old_physics_names_are_the_new_types() {
    assert!(same::<Contact, Contact2D>(None).is_none());
    assert!(same::<CollisionEvent, CollisionEvent2D>(None).is_none());
    assert!(same::<RayHit, RayHit2D>(None).is_none());
    assert!(same::<ShapeHit, ShapeHit2D>(None).is_none());
    assert!(same::<Slide, Slide2D>(None).is_none());
    assert!(same::<Rewound<'static>, Rewound2D<'static>>(None).is_none());
}
