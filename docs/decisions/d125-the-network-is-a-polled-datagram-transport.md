# The network is a polled datagram transport, written in-house

Stage 111. A new crate, `fanalor-net`, owns every socket a game plays over.
One trait, `Transport`, moves datagrams of at most `MAX_DATAGRAM` (1200)
bytes: `update(now)` once a tick for the I/O that is neither a send nor a
receive (accepting, handshakes, flushes, releasing delayed datagrams),
`send(to, bytes)`, `recv()` drained until `None`, `reaches(address)` for
routing, and `take_closed`/`close` for transports with a stream per peer.
An `Address` names the transport kind as well as the peer (`Udp`,
`WebSocket`, `Memory`, and `Server` — the one peer a browser page dialled,
whose socket it never learns), so a UDP and a WebSocket peer on the same
`ip:port` are two peers.

- **Backends**: `UdpTransport` (`std::net::UdpSocket`, non-blocking);
  `WebSocketServer` and `WebSocketClient` natively, over `tungstenite`;
  `BrowserWebSocket` on wasm (`web-sys`'s `WebSocket`, its `onmessage`
  pushing into a queue the tick drains); `MemoryNetwork` endpoints in one
  process; `Conditioned<T>` wrapping any of them with seeded loss,
  latency, jitter (which reorders) and duplication; `MultiTransport` for a
  server on UDP and WebSockets at once, routing a send by address kind.
- **Polled, no runtime.** Godot's `PacketPeer.poll()` and renet's
  `update`/`send_packets` have the same shape; a browser can only call us
  back, and a tokio runtime (as `renet2`'s WebSocket and WebTransport
  servers need) would be a second scheduler beside the frame loop. The
  native WebSocket listener runs `tungstenite`'s handshakes on non-blocking
  streams and resumes them each update; only the native *client* uses a
  short-lived thread, because std has no non-blocking `connect` and a frame
  must not wait on one.
- **Unreliable by contract**, every backend: a full buffer or a stream
  still opening drops the datagram and answers `Ok`. Errors mean a wrong
  request (`TooLarge`, `Unreachable`) or a dead transport (`Closed`, `Io`).
  Over WebSockets nothing is lost, which makes stage 112's acks redundant
  there but harmless — one protocol over both.
- **Untrusted input is bounded at the transport.** UDP reads into a buffer
  one byte longer than the limit and drops a datagram that fills it (and
  skips Windows' ICMP resets), at most 256 skipped per call; WebSockets set
  `max_message_size` and `max_frame_size` to the datagram limit (a longer
  message ends the stream), a 256 KiB write buffer per stream, and cap
  streams (1024), half-open handshakes (64, 5 s each) and queued datagrams
  (8192) — `WebSocketLimits`.
- **Conditions are a wrapper, not a memory-network feature**, so the
  editor's network panel (stage 117) can put the same loss and latency on
  a real socket. Unity Transport's `SimulatorPipelineStage` and renet's
  conditioner sit in the same place. Applied on the way out; a bad link
  both ways wraps both ends.

**In-house, not `renet` or `laminar`.** Read from their sources (renet
2.0.1, laminar 0.5.0): renet's core is transport-agnostic and its channels
are good, but it has no unreliable-*sequenced* channel, its handshake lives
in `renet_netcode` (connect tokens from a matchmaker, UDP only), and a
browser needs the `renet2` fork's async servers. laminar binds and owns its
own `UdpSocket`, reaches the caller over `crossbeam` channels, is UDP only,
and drags `rand` 0.8 and `clap` 2. Either way the transports, the web path
and the handshake would be ours, and what is left — channels, acks,
fragmentation — is the part whose bounds on untrusted input we most want
to own and test (stage 112). CLAUDE.md's rule against framework crates
points the same way. `tungstenite` stays: it is a leaf (a protocol over any
`Read + Write`), and only `fanalor-net` may name it, as only `fanalor-core`
names `winit`.

Pinned by `fanalor-net/tests/udp.rs` (a client and server exchange
datagrams; a datagram one byte over the limit, sent raw, is dropped and the
next one arrives whole), `tests/websocket.rs` (an exchange; a closed client
reported and then unreachable; a hand-made client's over-long frame ending
its stream with nothing taken; a connection that never shakes hands timed
out while a real client still gets in), the unit tests of `memory.rs`,
`conditions.rs` (latency held to the millisecond, loss near its share and
counted, jitter reordering, duplicates, a seed replaying) and `multi.rs`,
and `crates/fanalor-player/web/test/net.mjs` in CI's web job: the wasm
`examples/web_probe.rs` in Chromium opens a `BrowserWebSocket` to the native
`examples/echo_server.rs` and gets its datagram back.
