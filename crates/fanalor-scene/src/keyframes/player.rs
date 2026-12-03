//! The component that plays a clip on its entity and the ones named under it.

use fanalor_assets::AssetPath;
use serde::{Deserialize, Serialize};

use super::fade::{Fade, Outgoing, Playing};
use super::layer::PlayerLayer;
use super::synced::SyncedClips;
use super::underneath::Underneath;

/// Plays [`clip`](Self::clip) on this entity, and on the children its
/// tracks name.
///
/// Godot's `AnimationPlayer` shape — one clip at a time, played from the
/// root of what it animates — without its library of named clips: a game
/// switches by writing [`play`](Self::play), as with `SpriteAnimation`, or
/// fades into the next with [`cross_fade`](Self::cross_fade). Choosing the
/// clip is an [`Animator`](crate::Animator)'s.
///
/// Instead of one clip it can play several at once, synced and mixed by
/// weight ([`play_synced`](Self::play_synced), a [`SyncedClips`]) — what an
/// animator's blend tree plays. A [`clip`](Self::clip) set wins: writing
/// one plays it, whatever was synced.
///
/// Over its own motion it can play [layers](Self::layers_mut): each a
/// motion of its own, masked to some targets, at a weight, overriding or
/// adding — an animator's layers. A player with none plays exactly as one
/// did before layers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimationPlayer {
    /// The `.anim.ron` it plays; `None` plays nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<AssetPath>,
    /// Whether the clock runs and the clip is applied. A clip that does not
    /// loop turns this off at its end, having applied its last frame.
    pub playing: bool,
    /// How fast it plays; negative plays it backwards from where it is.
    pub speed: f32,
    /// Seconds into the clip. Never saved: where a clip was at save time is
    /// not authoring data.
    #[serde(skip)]
    pub(super) time: f32,
    /// Seconds of the clip played since it started, through every loop —
    /// what an exit time above one counts. Never saved.
    #[serde(skip)]
    pub(super) played: f32,
    /// The fade into [`clip`](Self::clip) from what played before, while
    /// one runs. Never saved: a scene loads on its clip, not mid-fade.
    #[serde(skip)]
    pub(super) fade: Option<Fade>,
    /// The clips played together while [`clip`](Self::clip) is `None`.
    /// Never saved: a blend is what a running animator asks for.
    #[serde(skip)]
    pub(super) synced: Option<SyncedClips>,
    /// The clip whose missing targets were last logged, so a track naming a
    /// child that is not there warns once rather than every frame.
    #[serde(skip)]
    pub(super) reported: Option<AssetPath>,
    /// What is played over the motion, bottom up. Never saved: layers are
    /// what a running animator asks for.
    #[serde(skip)]
    pub(super) layers: Vec<PlayerLayer>,
    /// What the layers cover, and what is under them there.
    #[serde(skip)]
    pub(super) underneath: Underneath,
    /// Whether an animator made the layers, and so takes them out when it
    /// runs a machine without layers, or goes. Never saved.
    #[serde(skip)]
    pub(crate) layers_from_animator: bool,
}

impl Default for AnimationPlayer {
    fn default() -> Self {
        Self {
            clip: None,
            playing: true,
            speed: 1.0,
            time: 0.0,
            played: 0.0,
            fade: None,
            synced: None,
            reported: None,
            layers: Vec::new(),
            underneath: Underneath::default(),
            layers_from_animator: false,
        }
    }
}

impl AnimationPlayer {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "AnimationPlayer";

    /// A player of `clip`, playing.
    pub fn new(clip: AssetPath) -> Self {
        Self {
            clip: Some(clip),
            ..Self::default()
        }
    }

    /// Seconds into the clip.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Seconds of the clip played since it started, counting every loop
    /// and either direction: `2.5` lengths into a looping clip is two loops
    /// and a half.
    pub fn played(&self) -> f32 {
        self.played
    }

    /// The weight of [`clip`](Self::clip) while a fade into it runs, `0..1`;
    /// `None` when it plays alone.
    pub fn fade_weight(&self) -> Option<f32> {
        self.fade.as_ref().map(Fade::weight)
    }

    /// Moves the clock to `time` without playing — an editor's scrub. The
    /// next sample clamps or wraps it to the clip.
    pub fn seek(&mut self, time: f32) {
        self.time = if time.is_finite() { time } else { 0.0 };
        self.played = self.time.abs();
    }

    /// Plays `clip` from its start, cutting to it: whatever played before
    /// stops being written at once. The same clip again restarts it.
    pub fn play(&mut self, clip: AssetPath) {
        self.clip = Some(clip);
        self.synced = None;
        self.restart();
    }

    /// Plays `clips` together from their start, synced and mixed by their
    /// weights, cutting to them — [`play`](Self::play) for a blend.
    pub fn play_synced(&mut self, clips: SyncedClips) {
        self.clip = None;
        self.synced = Some(clips);
        self.restart();
    }

    /// Plays nothing from now: no clip, no blend, no fade. What was written
    /// stays as it was.
    pub fn stop(&mut self) {
        self.clip = None;
        self.synced = None;
        self.restart();
    }

    /// The clips it plays together, when it plays a blend.
    pub fn synced(&self) -> Option<&SyncedClips> {
        self.synced.as_ref().filter(|_| self.clip.is_none())
    }

    /// The clips it plays together, to change their weights as they play.
    pub fn synced_mut(&mut self) -> Option<&mut SyncedClips> {
        self.synced.as_mut().filter(|_| self.clip.is_none())
    }

    /// Plays `clip` from its start, fading into it over `duration` seconds:
    /// until then each property is written once, with the mix of what
    /// played before — which keeps playing from where it was — and `clip`,
    /// `clip`'s weight going from 0 to 1 linearly. Unity's `CrossFade`,
    /// Godot's `xfade_time`.
    ///
    /// Called mid-fade, it fades from the mix last written, held still, so
    /// nothing jumps. A `duration` that is not a positive number, or a
    /// player that had nothing playing, is [`play`](Self::play): a cut.
    pub fn cross_fade(&mut self, clip: AssetPath, duration: f32) {
        let from = self.outgoing(duration);
        self.play(clip);
        self.fade = from.map(|from| Fade::new(from, duration));
    }

    /// [`cross_fade`](Self::cross_fade) into `clips` played together: a
    /// fade into a blend, from a clip, a blend or a fade.
    pub fn cross_fade_synced(&mut self, clips: SyncedClips, duration: f32) {
        let from = self.outgoing(duration);
        self.play_synced(clips);
        self.fade = from.map(|from| Fade::new(from, duration));
    }

    /// What a fade of `duration` seconds starting now fades out, taken out
    /// of the player; `None` for a cut.
    fn outgoing(&mut self, duration: f32) -> Option<Outgoing> {
        if !(duration.is_finite() && duration > 0.0) {
            return None;
        }
        let synced = self.synced.take();
        match (self.fade.take(), self.clip.take(), synced) {
            // Interrupted after a frame of mixing: what is on screen.
            (
                Some(Fade {
                    last: Some(mix), ..
                }),
                ..,
            ) => Some(Outgoing::Pose(mix)),
            // Interrupted before any: still all the old side.
            (Some(fade), ..) => Some(fade.from),
            (None, Some(previous), _) => Some(Outgoing::Clip(Playing {
                clip: previous,
                time: self.time,
                speed: self.speed,
                playing: self.playing,
            })),
            (None, None, Some(set)) => Some(Outgoing::Synced {
                set,
                speed: self.speed,
                playing: self.playing,
            }),
            (None, None, None) => None,
        }
    }

    /// The layers played over its own motion, bottom up.
    pub fn layers(&self) -> &[PlayerLayer] {
        &self.layers
    }

    /// The layers, to add, remove or drive: each layer's
    /// [`player`](PlayerLayer::player) is played as a player is. A layer
    /// taken out hands back what it wrote, as one whose weight falls to
    /// zero does. [`play`](Self::play), [`stop`](Self::stop) and
    /// [`restart`](Self::restart) are the player's own motion's, and leave
    /// the layers alone.
    pub fn layers_mut(&mut self) -> &mut Vec<PlayerLayer> {
        &mut self.layers
    }

    /// Whether a frame of it goes through the layers: it has some, or had
    /// some whose values are still to be handed back.
    pub(super) fn is_layered(&self) -> bool {
        !self.layers.is_empty() || !self.underneath.is_empty()
    }

    /// Plays from the start again, cutting any fade short.
    pub fn restart(&mut self) {
        self.time = 0.0;
        self.played = 0.0;
        self.playing = true;
        self.fade = None;
        if let Some(set) = &mut self.synced {
            set.rewind();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_fade_of_no_length_or_from_nothing_is_a_cut() {
        let clip = |name: &str| AssetPath::new(name).expect("valid");
        let mut player = AnimationPlayer::default();
        player.cross_fade(clip("a.anim.ron"), 0.3);
        assert_eq!(player.fade_weight(), None, "nothing played before");
        player.cross_fade(clip("b.anim.ron"), 0.3);
        assert_eq!(player.fade_weight(), Some(0.0));
        player.cross_fade(clip("c.anim.ron"), f32::NAN);
        assert_eq!(player.fade_weight(), None);
        player.cross_fade(clip("d.anim.ron"), 0.3);
        player.play(clip("e.anim.ron"));
        assert_eq!(player.fade_weight(), None, "play cuts a fade short");
    }

    #[test]
    fn a_default_player_writes_nothing_but_its_defaults() {
        let text = ron::to_string(&AnimationPlayer::default()).expect("writes");
        assert!(!text.contains("time") && !text.contains("clip"), "{text}");
        let back: AnimationPlayer =
            ron::from_str("(clip: Some(Path(\"a.anim.ron\")))").expect("reads");
        assert!(back.playing && back.speed == 1.0);
    }
}
