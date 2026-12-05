# The mixer is ours; `cpal` is a device and `symphonia` a decoder

Stage 23a. Nothing made a sound; stage 21 had already given a game the moment a
coin is taken.

**What the engines actually do.** Unity ships a native mixer of FMOD descent
and drives the platform under it, with FMOD Studio and Wwise as replacements
rather than as the thing being wrapped. Unreal's Audio Mixer is Epic's, with
XAudio2, CoreAudio and SDL as backends beneath it. Godot writes its mixer and
its buses and talks to WASAPI, ALSA, PulseAudio and CoreAudio. The one engine
that delegates is Bevy, whose `bevy_audio` is a thin layer over `rodio` — and
the ecosystem's answer to it is `bevy_kira_audio`, which people reach for the
moment they want a bus or a tween. Four data points, and the odd one out is the
one that hands the mixer away.

So the layer we own is the mixer, and the layer we take is the same one they
take: a device to hand finished buffers to, and a decoder to turn files into
samples. `cpal` is the first, `symphonia` the second. `kira` and `rodio` were
rejected not for weight but for position — both sit exactly where the mixer
belongs, and every question below would have been answered by their API instead
of by this engine.

The second reason is testability. `Mixer` and `Voice` have no thread, no device
and no clock: they are `&mut [f32]` in, samples out. Every rule in this section
is a unit test that runs on a build machine with no sound card, which is the
property a wrapped mixer cannot give and the one that made the missing-device
question easy to answer.

**The layering.** `fanalor-audio` owns `cpal` and `symphonia`, the way
`fanalor-render` owns `wgpu` and `fanalor-core` owns `winit`. Inside it, `mixer`
and `voice` are pure arithmetic, `decode` is the only file reader, `device` is
the thin `cpal` shell with no tests of its own — what could be tested there is
`cpal` — and `audio` is the seam the engine holds. `fanalor-assets::Clips` is
the cache, beside `Textures` and `Atlases` and shaped like them.

**Nothing shared, nothing locked.** The device callback runs on a thread the OS
will not wait for: a mutex it blocks on is a gap in the speakers. The main
thread posts `Command`s down an `mpsc` channel and the callback drains them
with `try_iter` before rendering, so a sound triggered this frame starts in
this buffer. Clips travel *back* out through a second channel when a voice
ends, so the last `Arc` is dropped by the thread that can afford to free a
megabyte — freeing it inside the callback is the one unbounded piece of work
that would otherwise be there.

**A silent `Audio` is a working `Audio`.** No device is not an error: it logs
once and hands back an `Audio` that accepts every call and issues real
`VoiceId`s. That is the rule the rest of the engine already follows — a missing
texture draws the checker, a missing camera keeps the default framing — and it
is also why `App::default()` needs no sound card and every test above stays
headless. A device that dies mid-run collapses to the same state on the first
failed send.

**The decisions inside the mix.**

- *Panning* is constant power: the gains are `cos` and `sin` of the angle the
  pan describes, so a sound does not swell as it crosses the centre. A centred
  sound is −3 dB in each ear, as it is on every mixing desk.
- *Falloff* is squared linear, reaching exactly zero at the source's `range`.
  Unity and Godot default to an inverse law, which never reaches zero and
  therefore needs a `maxDistance` cut-off bolted on — a step in the curve
  exactly where a sound is quietest and most likely to be crossing it. A curve
  that arrives at zero on its own has no cut-off to hear, and near the listener
  it is within a few decibels of the inverse law. A tilemap of ambient sources
  (stage 25) is what makes this matter.
- *Only x* panning. Both ears are on the same horizontal line and this is a 2D
  engine; height reaches the mix through the distance, which is where it
  belongs. A vertical pan would be a head model for an axis with no interaural
  difference.
- *Voice stealing* takes the oldest at a ceiling of 64. The sound just asked
  for is tied to something that happened on screen; the one half-played is the
  one a listener misses least. Unity's rule, and its default too.
- *Hard clipping* at the end of the buffer, because a host handed a sample out
  of range may wrap it into a crack. Replaced in 23b by a limiter, with the
  clamp kept underneath it — see below.
- *Whole-file decode*, no streaming. Streaming is a second asset kind with its
  own buffering, which is the line Unity draws between `Decompress On Load` and
  `Streaming`; nothing this engine ships is long enough to need the other side
  of it yet.
- *WAV and OGG Vorbis only*, `default-features = false`, exactly as `image` is
  PNG-only. MP3 buys nothing over Vorbis for a game's own assets.

**In the scene.** `AudioSource` carries a path and a `#[serde(skip)]` handle,
like `Sprite`, and `App` resolves every one of them when the loop resumes and
when Open replaces the world. `AudioListener` deliberately has no `priority`
where `Camera` has one: a scene holds several framings and renders through one,
which is real authoring; a scene does not hold several sets of ears. Two active
listeners is a mistake to make deterministic — lowest entity index wins — not a
knob to add. No listener at all plays every source flat with a line in the log,
which is the same call `SceneFraming` makes for a missing camera: a scene that
went silent because nobody added a component would be a worse answer than one
that plays.

`play_on_spawn` is started once, recorded by the same map that tracks which
voice each source is playing on, and the whole thing is gated on the simulation
switch — so an editor's Stop silences everything and its Play starts the
scene's sounds afresh. Sources are moved every frame from the listener; a
one-shot from `Tick::audio` is not, because it is not tied to an entity, which
is exactly what lets a coin be heard after it is despawned.
