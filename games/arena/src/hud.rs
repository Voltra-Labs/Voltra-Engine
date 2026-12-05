//! What every end draws of the match: each player in its own colour, and
//! the scores along the top.

use fanalor_core::net::PeerId;
use fanalor_core::replication::NetOwner;
use fanalor_ecs::World;
use fanalor_scene::{Name, Sprite2D, Text};

use crate::{Player, Round, Score};

/// A colour per player, by peer number.
const COLOURS: [[f32; 4]; 4] = [
    [0.35, 0.75, 1.0, 1.0],
    [1.0, 0.45, 0.35, 1.0],
    [0.5, 0.9, 0.4, 1.0],
    [0.85, 0.55, 1.0, 1.0],
];

/// What a player is called on the scores line: `You` for this end's own.
fn label(peer: u32, local: Option<u32>) -> String {
    if Some(peer) == local {
        "You".to_owned()
    } else if peer == PeerId::SERVER.0 {
        "Host".to_owned()
    } else {
        format!("P{peer}")
    }
}

/// Colours the players and writes the scores into the scene's `Scores`
/// text, naming `local` — this end's own player, if it has one — `You`.
/// Per frame, on every end, from replicated state only.
pub(crate) fn draw(world: &mut World, local: Option<u32>) {
    let mut scores: Vec<(u32, u32)> = Vec::new();
    let players: Vec<_> = world
        .query::<NetOwner>()
        .filter(|(entity, _)| world.get::<Player>(*entity).is_some())
        .map(|(entity, owner)| (entity, owner.0 .0))
        .collect();
    for (entity, peer) in players {
        if let Some(sprite) = world.get_mut::<Sprite2D>(entity) {
            sprite.color = COLOURS[peer as usize % COLOURS.len()];
        }
        scores.push((peer, world.get::<Score>(entity).map_or(0, |s| s.0)));
    }
    scores.sort_unstable();
    let round = world
        .query::<Round>()
        .map(|(_, r)| *r)
        .next()
        .unwrap_or_default();
    let line = match round.winner {
        Some(peer) if Some(peer) == local => "You win!".to_owned(),
        Some(peer) => format!("{} wins!", label(peer, local)),
        // The lobby, or a client not in yet: no scores to show.
        None if scores.is_empty() => format!("Arena — first to {}", round.target),
        None => {
            let parts: Vec<String> = scores
                .iter()
                .map(|(peer, score)| format!("{} {score}", label(*peer, local)))
                .collect();
            format!("{}   — first to {}", parts.join("   "), round.target)
        }
    };
    let text = world
        .query::<Name>()
        .find(|(_, name)| name.as_str() == "Scores")
        .map(|(entity, _)| entity);
    if let Some(text) = text.and_then(|entity| world.get_mut::<Text>(entity)) {
        if text.content != line {
            text.content = line;
        }
    }
}
