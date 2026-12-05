# The server sends what each client has not acknowledged, most important first

Stage 114. A new crate, `fanalor-replication`, between `fanalor-net`'s
connections and the scene; `fanalor-core` drives it from the loop and
`tick.net` (`app/tick_replication.rs`).

- **What is replicated** is chosen twice. A *type* opts in at registration:
  `registry.replicate::<T>()` (or `.replicated()` on the `register` chain),
  `replicate_interpolated::<T>()` for one drawn between snapshots
  (`Interpolate`, stage 115); `Transform` is, by default. An *entity* opts
  in with the `Replicated` component (`priority`, default 1). Unreal's
  `UPROPERTY(Replicated)` plus `bReplicates`, Bevy replicon's
  `replicate::<C>()` plus `Replicated`, Unity's `NetworkObject` — the same
  two switches. The registry keeps the wire conversions beside the RON ones
  (`format/registry/replicate.rs`): `postcard`, so a `Transform` is 20
  bytes, not the 50 of its RON. The server sends the component *names*
  once per client (the schema, reliable); snapshots number them by that
  list, and a client maps by name, logging a type it does not replicate.
- **Server authority.** Nothing a client sends changes a replicated
  component on the server: its say is its acknowledgements and its
  inputs (stage 116). The game moves its entities on the server; the
  loop sends the world as the frame left it, after the fixed steps.
- **Snapshots and deltas.** One snapshot per server tick (a fixed step;
  `snapshot_interval` to thin them) per client, unreliable-sequenced on a
  channel of replication's own (`ReplicationChannels`: three channels put
  after the game's by `ReplicationConfig::net_config`, which `tick.net`'s
  `host`/`join` apply once `enable_replication` / `App::with_replication`
  turned it on; a session made without them is refused by replication
  with an error, and the handshake's fingerprint refuses a client whose
  layout differs). Per client and entity the server keeps the value
  acknowledged and the value last sent, per component, and sends a
  component when the current value differs from *either*: the first is
  "a delta against the last acknowledged snapshot" (a lost change is sent
  again because it was never acknowledged), the second covers a value
  gone back to the acknowledged one while another was in flight. Values
  travel whole, so a client applies each update on its own with no
  baseline of its own — Quake 3's per-snapshot baselines would need the
  client to keep every snapshot it acknowledged; Unreal's per-connection
  shadow state, resent on a NAK, is this rule seen from the other side.
  The client reports which snapshots arrived as the newest tick and 64
  bits before it, every frame, on its own channel.
- **Spawn and despawn.** An entity's first update carries its spawn — its
  `SceneId`, the prefab it came from (`PrefabInstance`) and its owner
  (`NetOwner`) — until a snapshot carrying it is acknowledged. The client
  adopts an entity with that id if its own copy of the level has one, or
  spawns the prefab (the sprite and the children that only draw, as
  Godot's `MultiplayerSpawner` spawns by scene path and Unity by prefab
  hash), or a bare entity; a replicated part of that prefab is despawned
  locally, since it comes in a spawn of its own. Its assets are resolved
  by the loop like a tick's spawns. A despawn is in every snapshot until
  one carrying it is acknowledged, then forgotten; ids (`NetId`, a `u32`
  varint) are never reused in a session, and the sequenced channel drops
  any older snapshot, so a despawned entity is never brought back. The
  first *complete* snapshot (see below) also despawns the replicated
  entities of the client's level the server never had (one it despawned
  before the client joined) — once only, since a replicated entity spawned
  on the client later races the server's spawn of the same.
- **Both ends hold the level under the file's ids** (stage 130). A
  dedicated server opens its scene as authored (`Headless::open`); a game's
  binary opens its first one with `App::load_scene`, whose copy gave every
  entity a fresh id — so no level entity of a client (or of a listen host)
  was ever the other end's, every one was swept and sent back bare,
  without the sprite the level gave it: the arena's coin was invisible and
  its bot idle in every build (the tests open their scenes as authored,
  which hid it). With replication on (`Net::replicates`), on either end,
  **a level keeps its file's ids** on exactly these paths:
  `Headless::open`; `App::load_scene` / `Tick::load_scene`
  (`prefab::spawn_scene_as_authored`); `App::change_scene` /
  `Tick::change_scene` (`StagedScene::keep_ids`). Fresh ids on the rest:
  an additive load (`add_scene`, which may load a scene twice), a
  streamed region (a world's regions are fresh on both ends, so a
  client's region copy is never the server's), any load without
  replication, and every prefab spawn. A record whose id a `Persistent`
  entity holds — one that outlives the change — is left out, with what
  hangs under it, so no two entities answer to one id.
  **A client's change sets the level's replicated entities aside**
  rather than spawning them (`Replicas::SetAside` →
  `ReplicationClient::keep_level`): kept in the stash under their file's
  ids, unnumbered, the server's copy of each is spawned from them when
  its spawn arrives — sprite and children and all, whenever it comes,
  before or after the client's own load — and one the server never
  sends stays aside until the level goes — a coin taken before the
  client loaded the level does not come back as a ghost. A synchronous
  replace (`load_scene`) sets them aside the same way
  (`spawn_scene_as_authored` answers what it left out). The set-aside
  records outlive the session connecting (a game's opening level is
  loaded before it joins) — and, by design, a reconnect: a client that
  joins a server on another level without loading it keeps records
  nothing matches, a stale `level_waiting`, until its next scene change;
  bounded by one level and never spawned, so no ghost — and are counted
  apart from interest (`ReplicaStats::level_waiting`). A server copy of the new level that
  arrived before the change swept the old one went with it; the client
  asks for it again (`resync_despawned`) rather than when it next
  changes — and keeps asking (`client/resync.rs`), 64 a message at
  most, the ones asked longest ago first, until its spawn arrives, the
  server despawns it, it goes out of interest or the level goes: the ask
  rides the lossy input channel. An ask is listed again only once its
  answer could have come back — the round trip plus four times its
  variation, RFC 6298's bound — since each ask the server reads starts
  the entity over and sends it whole; the client knows an ask is
  outstanding, so the throttle is the client's. The server answers an
  ask for an entity it no longer has with a despawn, which travels in
  every snapshot until acknowledged: despawned while its view was being
  started over (no spawn sent, so none owed), it would otherwise be
  asked for for good. Only an id the server has issued is answered so,
  and at most 256 such despawns (`MAX_ASKED_GONE`, four messages' worth)
  wait per client, counted apart from the real ones, which are never
  refused and go first in a snapshot: a client asking for made-up ids and
  never acknowledging cannot grow what the server keeps (`server/ask.rs`). A client's streamed region still leaves them out
  (`Replicas::LeaveOut`).
  Pinned by `tests/opening_level.rs` (the opening level; both ends
  changing scene together, the server first and the client first; a
  level reloaded over a persistent entity it holds, by load and by
  change; a coin the server took before the client loaded its level, by
  load and by change, not coming back; the asks lost for twenty frames
  around a change, the coin still coming back; an ask whose entity the
  server despawned while the answer was lost, settled).
- **Budget and priorities.** `bytes_per_snapshot` (1000 by default: one
  datagram with room for its header, 60 KB/s at 60 Hz) bounds each
  client's snapshot. Due entities are taken by banked priority — each
  snapshot an entity waits, its `priority` is added to its bank; sent, it
  starts again from zero (Gaffer On Games' priority accumulator; Unreal's
  `NetPriority` times the time since last sent) — and encoded one by one
  until the next does not fit; a smaller one after it still may. A single
  update larger than the whole budget goes alone, with a warning, rather
  than starve. A snapshot that held everything due says so (`complete`).
  With interest management (stage 127, below) the budget is shared only
  by the entities relevant to that client; without it, every client is
  sent every replicated entity.
- **Untrusted input.** A snapshot or client message that will not decode
  is dropped whole; a client's lists are cut at 64; a component value that
  will not decode changes nothing. A client whose game despawned a
  replicated entity asks for it whole again (`resync`).

Pinned by `fanalor-core/tests/replication.rs`: a server and two clients
over 20 % loss, 30–50 ms latency and 2 % duplication — a level entity
adopted (not doubled) and a client-only one removed, 20 entities spawned,
moved for two seconds, seven despawned and three spawned, and both
clients' replicated entities and transforms equal to the server's,
exactly; 301 moving entities under a 600-byte budget, every snapshot at
or under it and every frame's bytes within a datagram's header of it, the
priority-40 entity kept closer than the crowd, and all of them through
once they rest; a prefab-spawned entity spawned from its prefab on the
client (its child too) and despawned with it. Unit tests of the snapshot
wire format (written in parts, read whole; junk), the ack bits, the
delta rule (`server/view.rs`), the input queue, the registry's
replication (a `Transform` is 20 bytes; junk and trailing bytes change
nothing; an unregistered type is refused) and `Interpolate`.
