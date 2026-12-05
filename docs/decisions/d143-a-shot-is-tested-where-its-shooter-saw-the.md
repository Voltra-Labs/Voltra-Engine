# A shot is tested where its shooter saw the target, no further back than a bound

Stage 128. A client draws remote entities a jitter buffer behind the
newest snapshot (stage 115), which is a round trip and that buffer behind
where the server has them. A server that tested a client's shot against
the world as it is now would make every player lead their target by
their own latency. So the server keeps the recent past of what can be
shot and tests each shot there.

- **What is remembered**: entities marked `LagCompensated` (fanalor-scene,
  a unit marker beside `Replicated`; registered, `"LagCompensated": ()`
  in a file; the inspector's checkbox under *Replicated*, shown on any
  replicated entity or one already marked). Each server tick, after the
  fixed step, the loop records every marked entity's `Collider` and
  `Transform` (`PoseHistory::record`, `fanalor-physics2d/src/rewind.rs`) as
  that tick — the tick the snapshot carries, so the history and what the
  client draws are the same values. The *shape* is recorded with the pose
  (a `Collider` is `Copy`; a crouch that swaps the box is tested at the box
  it had). Sorted by entity, binary-searched; the ring reuses its oldest
  tick's storage. A tick not after the newest (a new session) starts it
  again. Unity Netcode's `PhysicsWorldHistory` keeps every collider; Source
  keeps only players; this keeps what the game marks, so the walls cost
  nothing and an unmarked game costs an empty query a tick.
- **The view time travels with each input** (`ViewTime`: the server tick
  and 256ths of the next, a few bytes; `ReplicationClient::queue_input`
  takes it from the `Timeline`'s drawn moment when the input is made —
  the frame the player was looking at). Per input, not per message or from
  an RTT estimate: the server's input queue keeps each input's moment and
  `ReplicationServer::view_time(peer)` is the one of the input this step
  simulates. Valve computes the target from `cl_interp` and the latency
  the server measures; reporting the drawn moment instead covers the
  measured, moving jitter buffer of stage 115 exactly, which a fixed
  `cl_interp` does not have. **Wire version 3** (`REPLICATION_WIRE_VERSION`):
  the input list's entries grew the moment, so a 0.4-stage-127 peer is
  refused at the handshake.
- **The bound** (`LagCompensation { history, max_rewind, slack }`, a
  field of `ReplicationConfig`, on by default; only the server's is
  read): the reported moment is the client's word, so
  `LagCompensation::target` takes it no later than the newest tick held
  (a client claiming the future gets the present) and no further back
  than what the server *measured* of that client allows —
  `LagCompensation::allowed` of a `MeasuredLag`
  (`ReplicationServer::measured_lag`): `rtt + 4 × rtt_variation` (TCP's
  RFC 6298 bound on a round trip; fanalor-net's connection now keeps
  `RTTVAR` beside the smoothed RTT, `ConnectionStats::rtt_variation`),
  plus two snapshot intervals (a client's jitter buffer is its worst
  staleness — up to an interval of waiting for the next snapshot, plus
  the jitter — and one interval on top), plus the ticks that input
  waited in the server's queue (`InputQueue` notes each input's arrival
  tick), plus `slack` (50 ms: the frame an input waits for the client's
  fixed step, jitter the buffer saw and the round trip did not) — capped
  by the absolute `max_rewind` (500 ms); `PoseHistory` then takes it no
  earlier than its oldest tick (`history`, a second, Source's). A view
  lags the server by a round trip, the jitter buffer and the queue wait:
  a fixed bound alone is either too tight for a slow link and sparse
  snapshots (the first 200 ms bound sat exactly at the cap at 40 ms each
  way with a snapshot every three ticks, and missed a fifth of perfectly
  aimed shots at 60 ms each way or 100 ms at every tick) or lets a quick
  client claim a slow one's past. Relative, a player is rewound as far
  as their link really is; the cap is what a *target* can feel at worst
  — shot behind cover half a second after reaching it, by someone whose
  link truly is a 300 ms round trip with a 100 ms buffer, past what an
  action game is played over. Source rewinds by its client's
  `cl_interp` plus measured latency up to `sv_maxunlag` (one second);
  Overwatch favours the shooter within a bound and makes the rest lead.
  Pinned: with `max_rewind` 50 ms, shots are tested three ticks back at
  most and the laggy shooter misses; a forged client claiming the full
  cap on a quick link is held under ten ticks.
- **The query** (`fanalor-physics2d/src/rewind/rewound.rs`): `Rewound` — the
  same `ray`, `cast`, `point` and `overlap_aabb` as `query`, reading a
  table of past poses in place of the world's. Each marked collider is put
  between the two recorded ticks around the moment with the `Interpolate`
  the client draws with (so the history interpolated is what the client
  interpolated), everything unmarked is read where it is now. The live
  world is never changed: `query`'s collider walk takes an optional
  pose table (`query/poses.rs`), so there is nothing to swap in and out,
  no state another system or a panic halfway could see. Source moves its
  players back and forward around the test
  (`StartLagCompensation`/`FinishLagCompensation`), which is cheaper per
  query and needs every reader of a position to know a rewind is on;
  Unity tests against a copied collision world. A table of a hundred poses
  is the cost of one rewound query — measured below.
- **Who is there**: an entity spawned after the moment (not in the tick at
  or before it) is not; one despawned since is not either — it is not in
  the world to report, as in Source, where a player gone is gone from
  every rewind, and a hit on an entity that no longer exists would hand
  the game an id it cannot use. One recorded before the moment and not
  after (it lost its collider) is held at the earlier pose.
- **Interest** (stage 127) is enforced: `Net::rewound` hides every
  collider the server replicates — marked or not — that was not relevant
  to the peer at the last snapshot: the client had no copy of it to aim
  at. Read from the relevance set the snapshot already built, so it is a
  set lookup per replicated collider; what is not replicated (the
  level's walls, loaded on every end) stays, and a peer that is not one
  of the server's clients (the listen host) or a session without
  interest hides nothing.
- **Moved in the fixed tick**: poses are recorded after each fixed step,
  so a lag-compensated entity moved in the per-frame `update` is in the
  history only from the next step, and the guide says so.
- **Through `tick.net`** (`fanalor-core/src/app/tick_lag.rs`):
  `rewound(world, peer)` in the server's fixed tick — the world as `peer`
  saw it when it made this step's input; the world as it is for a peer
  with no input this step, the listen host, off a server, or with lag
  compensation off. `rewind_target(peer)` says the tick it chose,
  `rewound_to(world, tick)` rewinds to a tick of the game's own within the
  same bound, `pose_history()` reads the ring. The shooter is where it is
  now: it predicted itself, so the server's copy is where it fired from.
- **The arena zaps**: a player zaps the nearest other player in reach
  (`games/arena/src/zap.rs`; `Steer` grew `zap: Option<(i8, i8)>`, the
  keys' `zap` action (Space) or the bot always, a second's cooldown on the server); a
  zap that lands is worth a point. The server fires it from where the
  shooter stood before the step's walk, as its client aimed, into
  `tick.net.rewound`, and logs how many ticks back and whether the same
  ray at the live world would have missed. Players gained a `Collider` and
  `LagCompensated` in their prefab (no body: statics never pair).

Measured in release (`fanalor-bench`, `lag/…`, 100 lag-compensated boxes
over a second of history, ten unmarked walls; two runs): a **rewound
ray is 13–18 µs**, the same ray at the live world 5–7 µs — the table of
a hundred past poses (two binary searches and an interpolation each, one
hash insert) is most of the difference, and is made once per
`rewound`, so a game testing several shots of one input asks once and
casts many. Recording the hundred each tick is 2.6–4 µs. A zap a player
a second at 60 Hz is noise beside a frame; a server testing every
client's every input against a hundred targets (8 × 60 a second) spends
under 1 % of its time there.

- **Not yet**: rewinding anything but colliders (an animation's hitboxes
  per bone, a sprite's frame); a rewound physics *step* (projectiles flown
  in the past); relevance at the view time rather than at the last
  snapshot (an entity that entered interest within the rewind is hittable
  a few ticks early); a newly spawned entity is drawn at its spawn pose
  for one interpolation delay before the server's history says it
  existed, so a shot aimed at it in that time misses (the spawn sample
  could be taken as valid from the moment it is first drawn); the editor
  drawing a rewound pose.

Pinned by `fanalor-core/tests/lag_compensation.rs`, 40 ms each way: a
client aiming at a target moving up to 8 units a second where it draws
it — every shot hits the rewound world, most miss the live one, rewound
5–12 ticks; at least 99 % of perfectly aimed shots hitting at 40 ms each
way with a snapshot every three ticks, 60 ms with every three, and
100 ms with every tick; a client forging the full cap's claim on a quick
link held under ten ticks by its measured lag; `max_rewind` 50 ms
holding every rewind to three ticks; no history, every query live; a
far target and a far unmarked collider out of interest both hidden.
`games/arena/tests/match.rs`: one of the two bots, its sends 60 ms
slower, lands zaps the server tested further back than the other's
(four ticks and more, the other's two or so), none past twelve (its
measured lag allows about ten); an
input made before its client drew anything carries no moment and is
tested at the present. Unit
tests of the ring (`rewind/tests.rs`: past pose hit and present missed
and the reverse, interpolation between two ticks, spawned after,
despawned, wraparound and the oldest clamp, newest-or-later and empty =
live, unmarked live, every query, hidden, the recorded shape, a tick
going back), of `ViewTime` and `LagCompensation` (in the bound, the far
past clamped at the cap, a quick link held to its measured lag and each
measurement widening it, the future clamped to now), of the input queue
(each input's own view time and wait; none without input), and of
fanalor-net's round-trip variation (measured on a jittery link).
