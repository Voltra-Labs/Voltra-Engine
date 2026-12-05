# The 0.4 stages played together (stage 130)

Each 0.4 stage (119–129) was reviewed alone; this pass ran the whole: every
suite as CI does, the games played headless and shot, and the stages made
to meet in throwaway probes — kept as tests where they found something.

- **Found and fixed.** A networked build's opening level had fresh ids, so
  no client entity was the server's (*Both ends hold the level under the
  file's ids*, under replication above) — the arena's coin invisible and
  its bot idle on native and web. A region unloading let go of every swept
  level entity, not its own (interest, above). An MCP run's screenshot drew
  HUD buttons unlaid out, in their sprites' white (the screenshot section).
  Test scratch folders were never removed and filled the disk (testkit
  section). The new benchmarks of a few microseconds or less
  (`keyframes/sample`, `keyframes/blend`, `lag/*`, `interest/grid` ×2)
  spread 24–74 % over three runs taken while another build shared the
  machine; they now take three times the samples (`Config::steady`: a
  median of more is not moved by a few bursts slowed whole) and keep
  their limits. An A/A over six runs with nothing else running (the
  one-minute load average 4.1, 2.7 and 2.0 at the first three runs as the
  build before it wound down, under 1.5 from the fourth; `fanalor-bench
  noise`, best of three against best of three) found every benchmark's A/A under 10 %, each within its limit
  but `interest/server-frame-without` (7.5 %), raised from 15 to
  `noise::suggest`'s 20.
- **Met and held** (probes; the first two kept as tests in
  `fanalor-editor`): a base's instance and its variant's multi-edited
  together, each overriding against its own prefab and the base's edit
  still reaching what neither overrides; a variant instance duplicated —
  numbered, still the variant's, its overrides copied; a lag-compensated
  `CharacterBody2D` moved by `move_and_slide`, hit where its shooter saw
  it; the character example's blend tree, crossfades, landing squash,
  crate push and a rotated camera, shot headless; the editor and the
  platformer built together, the editor loading the game under its stamp;
  the hot reload test with every new component type in the stamp.
- **Needs no code.** A rotated camera and interest: relevance is a radius,
  which a view's turn does not change. Multi-editing an animator's layers
  or trees: they live in the `.animator.ron`; the component's runtime
  state is not serialized, so nothing of it is written across.
- **Not yet**: a joint's break replicating (the joints section); camera
  shake in the editor's three-client network play was read, not run — a
  shake is per camera entity and view-only, each client's world its own.
