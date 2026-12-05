# A long clip is streamed by its settings file, and music cross-fades at equal power

Stage 104. Before it every clip decoded whole at load (`clip.rs`): fine for a
coin, 23 MB a minute for 48 kHz stereo music.

**Where `stream` is decided: on the asset.** Unity makes it an `AudioClip`
import setting (Load Type: Streaming), Godot an `.import` setting of the
Ogg stream (with `loop` and `loop_offset` beside it), FMOD a flag when the
sound is created — all three on the sound, none on the thing playing it.
The `AudioSource` was the alternative and was rejected: two sources naming
one file would disagree about how it is stored, and a tick playing a handle
has no source at all. This engine has no import sidecars, so the settings
are an asset of their own, `*.clip.ron`, named wherever a sound is:

```ron
(version: 1, file: "audio/theme.ogg", stream: true, loop_start: 4.0, loop_end: Some(62.5))
```

`Clips::load` follows it to the sound — `stream: true` probes only the
header (`decode::probe`), otherwise decodes whole as before — and applies the
loop points either way (`Clip::with_loop`; a looping voice plays the intro
once, then `loop_start..loop_end`). A plain `.wav`/`.ogg` named directly is
what it always was. `is_clip` accepts the suffix, so the watcher, the asset
browser and a drop on the viewport treat it as a sound; editing the `.ogg`
reloads every settings clip naming it (`Clips::reload` now answers every
handle that changed).

**One `Clip` type, two representations**, Unity's shape: resident samples
or an `Arc<StreamSource>` (a path natively; the pack's bytes where one is
mounted, which on the web is always). Everything that plays a clip plays
either.

**Who decodes.** Each voice of a streamed clip gets its own `StreamDecoder`,
made and primed with 100 ms on the calling thread at `Audio::play`, feeding
a fixed `ring` of one second of samples (`stream::BUFFER`; 384 KB at 48 kHz
stereo). The ring is single-producer single-consumer over `AtomicU32` slots,
no `unsafe`, no lock, nothing allocated after it is made; the voice's
`StreamReader` keeps the two frames it interpolates between and pulls the
next as the cursor crosses one. The device callback only copies out of it.
Natively a `fanalor-stream` thread (`Streamer`) tops every ring up every
5 ms, asleep on a channel when nothing streams. `wasm32-unknown-unknown`
has no threads, so there the same `Pump` runs from `Audio::end_frame` once
a frame — the second of buffer covers a slow frame many times over. A
decoder that falls behind leaves silence, not a skip, and the count is
logged from the decoder's side (the callback cannot log). A stopped voice's
feed is retired to the main thread like its clip (`Retired`); its ring's
`closed` flag ends the decoder. Only the first two channels are queued —
all the mixer reads.

**Loop points are the decoder's job**, so the voice never sees a seam. At
`loop_end` (or the file's end) it seeks to 4096 frames before `loop_start`
with `SeekMode::Accurate`, resets the decoder and drops frames by packet
timestamp until `loop_start`: exact for WAV, and for Vorbis whose first
packet after a reset is silenced. A container that cannot seek is opened
again and decoded through. A loop that keeps turning back with nothing in
it (a header longer than the file) ends the stream rather than spinning.

**`tick.audio.play_music(handle, fade)`** makes a clip the music: looping,
on the `music` bus, cross-fading from the last one. `Ramp` gained a
`Curve`; `EqualPower` fades along `from·cos θ + to·sin θ`, so the outgoing
cosine and incoming sine have squared gains summing to one at every frame —
two linear halves are each −6 dB at the middle, a dip anyone hears.
`Command::Play/Fade/Stop` carry the curve. Naming the track already playing
keeps it (`Clip::same`, by pointer), so a tick may name its area's music
every frame. `stop_music`, `play_music_with` for other params.

Pinned by `stream/tests.rs` (every frame in order then the end; intro then
loop, with and without a loop end; one second of ring and no more; primed
before the voice starts; a dropped feed ends the decoder; the thread fills
it; an empty loop ends), `stream/ring.rs` (order, wrap, all-or-nothing
frames, two threads), `tests/streaming_memory.rs` (a counting allocator: a
three-minute 16 kHz stereo WAV — 23 MB resident — plays start to end
through the mixer with a 237 KB peak, asserted under 2 MB, and no silent
block), `mixer/tests.rs` (an equal-power cross-fade's two voices hold
`L² + R²` at one, ±0.1 %, every frame), `ramp.rs`, `audio/tests.rs` (the
commands a cross-fade sends; the same track kept), `clips/tests.rs` and
`clips/settings.rs` (streamed from disk or from a pack, resident with a
loop, broken settings silent, edits of either file reaching the clip).
