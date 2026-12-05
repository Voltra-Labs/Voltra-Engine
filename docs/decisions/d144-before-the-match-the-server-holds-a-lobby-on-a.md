# Before the match the server holds a lobby; on a LAN a server answers a probe

Stage 129. Two pieces in `fanalor-net`, both optional, wired through
`tick.net`, and a screen in `fanalor-core` that drives them.

- **The lobby** (`fanalor_net::lobby`): a `Lobby` — slots
  (`max_players`), a minimum to start (`min_players`), entries in join
  order (`peer`, `name`, `ready`), a host, a phase (`Waiting`,
  `Playing`) — held by the server and changed only there, by its rules:
  a join under a name (sanitised: see **Names** below; then made
  unique as `Ada 2`); ready, before the match; start, by the host, only
  with every player ready and enough of them; a leave.
  `LobbySession` pumps it with the endpoint (`receive` after the
  endpoint's, `send` before its flush — the loop does both): the server
  sends every player the whole lobby whenever it changed, a client
  mirrors it and asks (`Hello { name }`, `Ready`, `Start`). Both ends see
  the same `LobbyEvent`s (`Joined`, `Left`, `Renamed`, `ReadyChanged`,
  `HostChanged`, `Started`, `Finished`, and to a client `Refused`,
  `Closed`), derived on both by diffing the lobby before and after —
  leaves first, then joins and changes, then the phase, so `Started`
  comes after every `Joined`. What this end's player does is an event
  of the next frame, as everyone else's is. What "start" does is the
  game's: the engine says when (the arena spawns a player per entry).
- **Names** (`lobby/name.rs`) are untrusted text drawn beside others,
  so Unicode's own tools decide, not a hand-written list: every format
  character (general category Cf — zero-width ones, bidi overrides and
  isolates, a BOM, tags) goes, but a ZWJ between two emoji and VS16
  after an emoji or a keycap digit; control, private-use and
  unassigned code points too; NFC before the cut, so a name is cut
  between characters as typed; at most `MAX_MARKS_PER_BASE` (3)
  combining marks on a base (Vietnamese needs two; Zalgo is capped);
  uniqueness by the compatibility caseless match (D145: NFKC with full
  case folding — `ＡＤＡ`, `ADA`, `ada`, `STRASSE`/`straße` are one
  name). `unique_name` never answers longer than its cap, and
  `max_name_chars` is always at least the digits of `max_players`, so a
  full lobby's names can all be told apart. Leaf crates:
  `unicode-normalization`, `unicode-general-category`, `caseless`.
- **Bounded snapshot.** The whole lobby goes in one message, so its
  worst case — every slot, every name at its longest in four-byte
  characters — must fit: `max_name_chars` gives way in a lobby so large
  it would pass `MAX_LOBBY_SNAPSHOT` (60 KiB, under the default 64 KiB
  message limit; 255 slots take 58-character names), and
  `LobbyConfig::net_config` raises a smaller `max_message_size` to that
  constant — not to this config's own worst case: the limit is in the
  fingerprint, and a client and a server with other slots or name
  lengths must make the same session.
- **Peers are counted out by the session, not by events.** A server
  ignores lobby messages from a peer no longer connected (a hello and a
  goodbye read in one receive would otherwise leave an entry nobody
  takes out, a slot lost for good), and at the end of every receive
  drops the entry of any non-host peer not connected. A connected peer
  that has not said hello within `LobbyConfig::join_deadline` is cut
  off, so silent connections cannot hold every session slot. The
  deadline is the session's `NetConfig::timeout` plus `JOIN_GRACE`
  (2 s): 12 s by default, and `join_timeout` may lengthen it, never
  shorten it below that — a client the session keeps through an outage
  must not lose its join to the same outage. With the lobby on, `tick.net`'s replication
  server replicates only to lobby members
  (`ReplicationServer::set_audience`): a peer not in it — not yet
  joined, or refused and waiting out its grace — is sent nothing of
  the match, which keeps `LateJoin::Refuse` true.
- **A lobby made on a session under way catches up**: a listen host's
  own player is in at once, a client already connected asks in at the
  next send, and a server gives connected peers the join deadline from
  then. `tick.net.enable_lobby` while a session's lobby runs leaves it
  be (rebuilding it would empty the room and cut every client at the
  join deadline), warns, and keeps the config for the next session.
- **A match started and finished between two snapshots** is still both
  events: the lobby counts the matches it started (`Lobby::matches`,
  on the wire), the diff emits `Started` then `Finished` when the count
  moved, and a client diffs each snapshot it reads in turn (and none
  read after its goodbye).
- **Its own channel**, reliable-ordered (`LobbyConfig::channel`, 6:
  after the game's three and replication's three), not the game's
  reliable channel — a lobby message must never be in the game's
  `received()`, as a snapshot is not. Its wire is versioned
  (`LOBBY_WIRE_VERSION` 1) in a field of its own,
  `NetConfig::lobby_version`, hashed into the handshake fingerprint
  behind a tag so it cannot collide with replication's
  `layer_version`: a client with another build's lobby, or none, is
  refused as `ProtocolMismatch` at the door. `NetConfig::fingerprint()`
  is public now: discovery advertises it.
- **Decided**: a full lobby, and a join while the match is played with
  `LateJoin::Refuse` (the default), are told why
  (`LobbyRefusal::{Full, MatchUnderway}`) on the lobby channel and cut
  off after `refusal_grace` (2 s) unless they leave first — a reason
  sent with a kick would be lost with the connection. `LateJoin::Play`
  lets them into the match (the arena's: drop-in, drop-out); a spectator
  queue is not built. The host is a listen server's own player — its
  leaving is the session ending, which closes every client's lobby
  (`Closed`); no migration. On a dedicated server it is the first
  player in, passed to the next in join order when they leave; the
  server's game may also start the match itself (`start()` there needs
  readiness, not a host's word) — the "admin flag", which a game's
  server binary owns. `finish()` (server) ends the match: back to
  waiting, nobody ready. A message that does not decode gets its
  sender kicked; a snapshot no server would send (a peer twice, more
  entries than slots, a host not in it) is dropped by the client, and
  its names are sanitised again.
- **Where it sits.** UNET's `NetworkLobbyManager` (slots, ready flags,
  `minPlayers`, the match started when all are ready) is the shape;
  Godot's multiplayer demos and renet's examples write the same thing
  as game code with RPCs, and Unity's Lobby and Steam's lobbies are
  online services (a non-goal: no matchmaking, no relay). Engine code
  because every networked game needs the same bounded, versioned
  protocol, and the names it shows are untrusted input; the game's part
  — what start loads, who spawns — stays the game's.
- **LAN discovery** (`fanalor_net::discovery`, native only): a host with
  `HostOptions::discovery: Some(Advertise { port, name, game, limits })`
  answers probes on a socket of its own (`DEFAULT_DISCOVERY_PORT` 7779,
  one above the WebSocket port), polled with the session; a client's
  `LanSearch` (or `tick.net.discover`) broadcasts a probe to
  `255.255.255.255` and any `targets`, again every `resend` (500 ms),
  and lists who answered — `ServerInfo { name, game, players,
  max_players, in_match, compatible, udp, websocket }` — until its
  `timeout` (1.5 s). `compatible` is the protocol version and the
  fingerprint the client would join with (`Net::session_fingerprint`:
  replication's channels and the lobby's in); another build is listed,
  greyed by the screen, and would be refused at the handshake. A probe
  names its game, and a server of another game does not answer.
  Mirror's and UNET's `NetworkDiscovery` (a broadcast on a known port,
  unicast answers, a key/version) is the shape; the fingerprint is our
  key, so "same game, other build" is shown rather than hidden.
- **Untrusted, bounded, no amplification.** A probe is exactly
  `PROBE_SIZE` (192) bytes, padded; an answer is at most
  `MAX_ANSWER_SIZE` (131: fixed fields, a 32-byte game id, a 64-byte
  name), asserted at compile time to be no larger — a forged source
  gets back no more than it sent. Answers are token-bucketed per source
  IP (a burst of 4, then 2 a second) and in all (128, then 64 a second),
  over a table of at most 1024 sources (idle ones forgotten to make
  room; with none idle, a new source is not answered); at most 64
  datagrams are read a poll. Anything of another size, magic, version or
  kind is dropped unread and counted (`DiscoveryStats`). A client takes
  only answers carrying its own probe's nonce, at most 64 servers, and
  sanitises the names it shows. A server is listed once per address and
  game ports, not per answering socket, so an answer for other ports
  never replaces it. Read errors about another datagram (Windows'
  `WSAEMSGSIZE` for one too long) neither end a search nor warn every
  tick — `udp.rs`'s `is_transient` decides for both ends — and a game
  id past `MAX_GAME_ID` is matched as cut, as its probe carried it.
- **The local network only, by default** (`DiscoveryScope::Local`, in
  `Advertise::scope`): a responder answers private, link-local and
  loopback sources (`10/8`, `172.16/12`, `192.168/16`, `169.254/16`,
  `127/8`, `100.64/10` — shared address space, carrier NAT and mesh
  VPNs such as Tailscale's, never publicly routed — `fc00::/7`,
  `fe80::/10`, `::1`, and IPv4-mapped ones) and
  drops the rest unread (`DiscoveryStats::out_of_scope`). A broadcast
  never crosses a router, so every probe a LAN game wants comes from
  those ranges; a public responder serves only strangers — scanners,
  and forged sources the rate limit alone would still answer a
  trickle. `DiscoveryScope::Anyone` (`fanalor-server
  --discovery-public`) answers everyone, for a server probed by
  address across networks; listen hosts from the lobby screen keep the
  default.
- **The probe socket is a warning, not a failed host**: a second server
  on one machine cannot bind 7779 (std has no `SO_REUSEADDR`), and is
  hosted, off the lists, with the reason logged. Container networks
  and some VPNs drop broadcasts: `SearchOptions::targets` probes named
  addresses (a subnet's broadcast address, `127.0.0.1`), which is how
  every test here probes.
- **The web**: no UDP, so `LanSearch::start` and
  `DiscoveryResponder::bind` are `DiscoveryError::Unsupported` there
  (the API compiles for `wasm32`); a page joins by address. The lobby
  works over the page's WebSocket as natively.
- **The lobby screen** (`fanalor_core::lobby`, the options screen's
  pattern): `assets/prefabs/lobby.prefab.ron` — a menu page (Name, Host,
  Find on LAN and its `Servers` list, Address, Join) and a room page
  (`Players`, Ready, Start, Leave), parts found by name
  (`prefab_parts::Parts`, now shared with the options screen).
  `LobbyScreen::open(tick, &LobbyScreenConfig)` turns the lobby on if
  the game has not; `update` hosts (a listen server, advertised as
  "<name>'s game"), searches, joins from a row or the address, readies
  and starts, shows the page the session calls for, greys Start for all
  but a host who may start, and answers `LobbyOutcome::Started` in the
  frame the match begins. A row is two texts, the name (`Server
  label`, `Player label`) and the screen's words about it (`Server
  detail`, `Player detail`: "1/4 · full", "you · host · ready"),
  right-aligned in another colour, so a name like "Eve host" reads as a
  name only. Those and `Status` are not rich (`rich: false`), and the
  screen escapes the words where a game's own prefab makes them rich
  (`markup::escape`): a peer's name is never read as `[size=…]`,
  `[color=…]`, `[font=…]` or `[icon=…]`. The parser itself shows a
  `[size=]` past `markup::MAX_SIZE` (4096) as written. The list rows are copies of the prefab's
  template rows, kept hidden and stamped again when what they show
  changes. On the web Host and Find are greyed. `cargo xtask new-game`
  copies the prefab, with a test (`tests/lobby.rs`) that hosts, readies
  and starts from it.
- **`fanalor-server`**: answers probes by default (`--discovery
  PORT|off`, `--discovery-public`, `--name`, `--game`), holds a lobby
  with `--lobby`, `--min-players`, `--max-players`; both sets of flags
  are read in any order and laid over what a game's server sets
  (`ServerOptions::lobby`, `HostOptions::discovery`) by
  `Args::apply_flags`, so the command line wins. It writes `discovery
  PORT` to its port file. **`games/arena`** starts on the lobby screen (`--solo` to
  play alone): two to four players, drop-in; its bots ready up and,
  hosting, start; the server spawns a player per entry at `Started` and
  per late join, and falls back to spawning on connect for a session
  with no lobby (the editor's network play).
- **Not yet**: host migration; a spectator queue for late joiners;
  kicking or banning from the lobby screen; a password; teams or slots
  with roles; chat; matchmaking, NAT punch-through, relays (0.4's
  non-goals); IPv6 discovery (the probe socket is IPv4, multicast would
  be the IPv6 way); several servers on one machine sharing the probe
  port; a server id in the answer (one server answering on two
  interfaces — broadcast and a loopback target — is listed twice, once
  per address, and a forged answer for a server's own address and ports
  replaces its entry: a nonce seen on the LAN is enough to forge one);
  confusable scripts in names (Cyrillic `а` for Latin `a`: UTS #39's
  skeletons would be the tool).

Pinned by `fanalor-net/tests/lobby.rs` over a lossy memory network: two
players joining (names cleaned and made unique), readying, the
non-host's start refused, the host's started everywhere with every
`Joined` before `Started`, `finish` back to waiting; a full lobby
refusing a third with its reason, which leaves; a late joiner refused
or playing by `LateJoin`; a dedicated server's host passing on; a listen
host hosting and its shutdown closing a client's lobby; a client of
another lobby version, and one with none, refused as `ProtocolMismatch`;
a malformed lobby message getting its sender kicked; a match started
and finished between two snapshots seen as both events.
`fanalor-net/tests/lobby_peers.rs`: a hello and a goodbye in one server
receive, four times over a two-slot lobby, leaving no entry; a peer that
never says hello cut off at its join deadline, its slot free.
`fanalor-net/tests/discovery.rs` over loopback (a directed probe — the
same packet a broadcast carries): a server found with how to join it;
another build listed incompatible and another game not listed; 200
probes from one source answered 4–6 times, none larger than a probe;
junk of every size dropped unanswered while a real probe gets through; a
search with nobody there finishing empty at its timeout. Unit tests of
the names, the state machine, the wire (round trip, impossible lobbies
refused, random bytes), the config (fingerprint moved, channel taken
over, limits), the packets (round trip, the largest answer no larger
than a probe, names cut on a character boundary, wrong size, magic,
version, kind, random bytes) and the limiter (burst then rate, the
total shared, the table bounded). `fanalor-core/tests/lobby.rs`: a
listen host and a client readying and starting through their ticks,
no lobby message in the game's `received()`, the host's stop closing
the client's lobby; a host found on the LAN by a client that can join
it and listed incompatible to one without the lobby, whose join is then
refused; with a lobby, replication only to its player, not to a
connected peer that never joined, which is then cut off at the join
deadline. `lobby/screen/tests.rs`: the shipped prefab's pages and
templates; hosting alone, Ready, Start → `Started`, Leave back to the
menu; a second screen finding the first on loopback and joining from
its row. `fanalor-server/tests/session.rs`: the binary found by a probe
under its `--name`. `games/arena/tests/match.rs`: the arena's server
found on the LAN as a compatible arena with no one in, two bots readying
up and the first in starting the match, then playing it as before.
