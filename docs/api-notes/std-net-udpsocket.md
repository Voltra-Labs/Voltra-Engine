# `std::net::UdpSocket` broadcast notes

| Thing | std (Rust 1.9x) |
| --- | --- |
| Sending to `255.255.255.255` | needs `set_broadcast(true)` first, else `EACCES` (Linux) / `WSAEACCES` |
| Receiving a broadcast | a socket bound to `0.0.0.0:port` gets them with no option set (Linux, Windows, macOS); one bound to `127.0.0.1` does not |
| No route | in a container or VPN with no broadcast route `send_to` fails (`ENETUNREACH`): log it, probe named addresses instead |
| One port, one socket | std sets no `SO_REUSEADDR`/`SO_REUSEPORT`: a second bind of the probe port on a machine fails with `AddrInUse` |
| An oversized datagram | `recv_from` into a buffer one byte longer than the largest wanted: a read that fills it was something else (truncated silently on Unix, `WSAEMSGSIZE` on Windows) |
