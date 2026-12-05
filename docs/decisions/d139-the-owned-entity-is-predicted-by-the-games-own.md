# The owned entity is predicted by the game's own movement, and replayed on correction

Stage 116. The entity a client owns (`NetOwner`, set by the server's game
on the entity it spawned for a peer, carried in its spawn) is simulated
ahead on the client and reconciled with the server, through a
`Prediction<I>` the game holds and steps from its fixed tick:
`tick.predict(&mut prediction, input, simulate)`.

- **Inputs by tick.** Each fixed step the client simulates its entity with
  the input it just read, numbers the input by its own step and queues it;
  every frame's replication message carries the newest eight not yet
  acknowledged (`input_redundancy`), so a lost one costs nothing. The
  server holds a client's inputs by number (`server/inputs.rs`) and gives
  one to each of its fixed steps, oldest first — `tick.net.input::<I>(peer)`
  in the server's fixed tick; none waiting is `None`, and the game leaves
  the entity be, never repeats the last (which would move it a step the
  client never took). A queue past `max_buffered_inputs` drops its oldest
  — a client running fast must not queue itself into latency. Each
  snapshot says the newest input simulated (`input_ack`).
- **Rewind and replay.** The predicted entity is not interpolated: its
  server values are kept as a `Correction` (every replicated component the
  server says it has, and the `input_ack` they include). At the next step,
  `Prediction` puts the entity back to that state, drops the
  acknowledged inputs and replays the rest through the same `simulate`,
  then simulates the new input. When both ran the same inputs, the replay
  lands exactly on the prediction — the steady state shows nothing;
  where they differ (a push only the server saw), the server wins.
  `PredictionStats` count corrections, replayed inputs and the distance a
  correction moved the entity. Unity Netcode's predicted ghosts, Overwatch
  and Rocket League replay commands the same way; Gaffer On Games'
  "client-side prediction" is the reference.
- **Where the fixed step is not deterministic** (in `prediction.rs`):
  only the one entity is replayed, by the game's `simulate`, not the
  world's physics step, which moves every body. So `simulate` must read
  only the entity's own replicated state, the input and the step — another
  entity is where it is *now* on the client, not where it was on the
  server at the replayed step; an entity moved by its body's velocity or
  pushed by contacts mispredicts and is corrected — move a predicted
  entity kinematically. `f32` is the same for the same operations in the
  same order on one build; a server built for another architecture may
  fuse multiply-adds differently, an ulp a step, corrected by the next
  snapshot. Errors are not smoothed on screen: a misprediction snaps. Full
  rollback of the whole world (fighting games) is its own design.
- A listen server's own player needs none of this: its entity is the
  server's. `Net::owned_by(world, peer)` finds a peer's entity there.

Pinned by `fanalor-core/tests/prediction.rs`, 150 ms of latency each way
(a 300 ms round trip): the player moves the very step it is pressed,
while the server has not heard; held for two seconds with a turn, over
60 corrections each replaying a round trip of inputs, every one landing
within 1e-5 of the prediction; let go, client and server at the same
place exactly, with only a round trip of inputs still held. And a push
the server makes alone is corrected to: the client ends where the server
put it. Unit tests of the input queue (each input once, in order; a flood
cut to the newest; oversized ones dropped).
