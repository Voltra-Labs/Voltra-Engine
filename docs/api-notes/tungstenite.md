# `tungstenite` 0.30 notes

| Thing | 0.30.0 |
| --- | --- |
| `WebSocketConfig` | `#[non_exhaustive]`: build it from `default()` with the setters (`max_message_size(Some(n))`, `max_frame_size`, `write_buffer_size`, `max_write_buffer_size`, `read_buffer_size`); `max_write_buffer_size` must exceed `write_buffer_size` or it panics |
| Defaults | 64 MiB messages, 16 MiB frames, unlimited write buffer: far too trusting for a game server — set all three |
| Non-blocking accept | `accept_with_config(stream, Some(config))` on a non-blocking stream returns `Err(HandshakeError::Interrupted(mid))`; keep `mid` and call `mid.handshake()` again later. Types: `handshake::{MidHandshake, HandshakeError}`, `handshake::server::{ServerHandshake, NoCallback}` |
| Client over our own stream | `client::client_with_config(url, stream, config)`; `&str`/`String` are `IntoClientRequest` without the `url` feature |
| `send` | write + flush. `Err(Io(WouldBlock))` means the frame **is** buffered — flush later, do not resend. `Err(WriteBufferFull(msg))` means it was not |
| `read` | `Err(Io(WouldBlock))` when nothing complete is in; partial frames are kept inside. Pings are answered on the next read/write/flush |
| `Message::Binary` | holds a `bytes::Bytes`; `Message::binary(vec)` builds one |
| Over-long message | `Err(Capacity(..))` from `read`: treat as the end of that stream |
| Closing a stream | `close(None)` only queues the close frame. Dropping the `TcpStream` with the peer's bytes unread makes the OS send a reset, and **Windows discards what the peer had not read yet** (Linux keeps it) — a kick's reason lost. `WebSocketServer::close` keeps the stream, draining its input, until the peer answers the close or `CLOSE_TIMEOUT` (2 s); pinned by `tests/sockets.rs` on the Windows CI job |
