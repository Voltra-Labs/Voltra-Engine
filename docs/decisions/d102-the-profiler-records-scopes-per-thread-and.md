# The profiler records scopes per thread, and summarises them as a tree

Stage 73. `fanalor-profile` (standard library only, at the bottom of the
graph so any crate can time itself) records named scopes —
`let _scope = fanalor_profile::scope("solve");`, timed until dropped — and
counters (`count("contacts", n)`), frame by frame, into a ring of the last
600 frames. `Summary::of` turns a run of frames into the frame's time and a
tree of scopes by path (`update/physics/step/solve`): calls per frame,
average and worst milliseconds, own time (outside nested scopes).

- **Unity's markers, Godot's monitors.** Scopes are Unity's
  `ProfilerMarker.Auto()` — a named marker, a guard — and counters are
  Godot's monitors (entities, contacts). Bevy's `tracing` spans were the
  other option; a tracing subscriber is a framework to configure and its
  spans cost more than a timestamp pair, for a profile that wants frame
  times and a tree.
- **Per thread, no lock.** Each thread records into its own recorder and
  closes its own frames (`end_frame`, called by `App::update` and by
  `Headless::step`). An `App` lives on one thread, so its numbers are its
  thread's, and two Apps — parallel tests, two headless runs on the MCP
  server's blocking pool — never mix. The cost is that a scope on a worker
  thread is read by nobody; none of the frame's work runs on one today.
- **Off until asked for.** A disabled scope is a thread-local flag read.
  The editor's Profiler window starts recording when opened (as Unity's
  does); `editor_profile` starts it, waits for the frames and stops it
  again if it found it off; `run_scene` with `profile` records only its
  own run, on a cleared recorder.
- **What is timed now:** the frame (`update`: input, tick, animation,
  particles, audio, physics with each `step` and its `collide`, `islands`,
  `solve`, `settle`, asset reload; `draw`: ui, present or render) on the
  CPU, where `present` includes waiting for the display — and each render
  pass on the GPU (below).
- **GPU time per pass** (stage 74). `fanalor_render::GpuTimer` writes a
  timestamp into the encoder before and after each named pass
  (`CommandEncoder::write_timestamp`): every pass of the render graph by
  its name, plus `scene`, `normals`, `light layers`, `hud`, `overlay` and
  `egui`. When the encoder is finished the timestamps are resolved and
  copied into one of eight readback buffers, mapped after the submit and
  read with a non-blocking poll when they land — a frame or a few later,
  since the GPU runs behind; nothing ever waits for it. Timings arrive in
  the frame they land in (`fanalor_profile::gpu`) and summarise per pass
  (average, worst, samples). Timing needs `TIMESTAMP_QUERY` and
  `TIMESTAMP_QUERY_INSIDE_ENCODERS`, asked for when the adapter has both
  and never required; without them the timer times nothing. Encoder-level
  timestamps rather than `timestamp_writes` on each pass descriptor: one
  hook around a graph pass covers whatever it records, however many passes
  that is, without threading a query set through every pass's code — the
  shape of Bevy's render-graph diagnostics. A pass that turns out to draw
  nothing (normals in an unlit frame) reads as near zero rather than
  missing.
- **The tree is ordered as a tree**: a scope right after its parent,
  siblings in the order they first ran — first appearance alone would put
  a child first seen in a later frame (the first physics step) after
  unrelated scopes.

Pinned by `fanalor-profile`'s tests (nesting and depths, the history cap,
threads kept apart, the tree with own time and calls, a late child under
its parent), `app/headless/tests.rs` (a profiled session naming
`update/physics/step/solve` and counting entities and contacts),
`fanalor-mcp/tests/run.rs` (a profiled run, and none unless asked) and
`fanalor-mcp/tests/editor.rs` (recording until the frames are there, and
left off as found).
