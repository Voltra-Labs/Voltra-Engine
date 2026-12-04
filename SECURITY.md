# Security policy

## Reporting a vulnerability

Do not open a public issue for a security problem.

Report it privately through GitHub:
[Security ▸ Report a vulnerability](https://github.com/Fanalor-Labs/Fanalor-Engine/security/advisories/new)
on the repository. If that form is not available, write to the maintainers
at the address in [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md#5-enforcement) and
ask for a private channel before sending details.

Include:

- the commit or version, and the platform;
- what an attacker controls (a file, a packet, a page) and what they get;
- the smallest input that shows it: a scene, an asset, a packet capture, or
  a test.

We aim to acknowledge a report within a week, agree on a fix and a date with
you, and credit you in the advisory and the changelog unless you would rather
not be named.

## Supported versions

Fanalor is before 1.0. Fixes land on `main` and in the next release; older
releases are not patched.

| Version | Supported |
| --- | --- |
| `main` | yes |
| latest release (0.4.x) | yes |
| older | no |

## Scope

The engine reads files and packets that a player or a stranger can hand it.
These are in scope:

**Asset and scene loading.** Everything read through the asset root or a web
build's pack:

- scenes, prefabs and project files in RON (`.ron`, `.prefab.ron`,
  `.world.ron`, `.anim.ron`, `.animator.ron`, `.atlas.ron`, input maps,
  locale tables, bus layouts, `build.ron`);
- images (PNG), fonts, audio (decoded by `symphonia`), WGSL sprite materials;
- the web pack (`game.pak`) and save-game slots.

A crafted file that panics the player, hangs it, makes it allocate without
bound, or reads or writes outside the asset root or the save folder is a
vulnerability.

**The network protocol** (`fanalor-net`, `fanalor-replication`,
`fanalor-server`): UDP and WebSocket transports, connections and channels,
replication snapshots and deltas, client input, lag-compensated queries, the
lobby and LAN discovery. A packet from a client or a stranger that crashes or
stalls a server or another client, takes over another peer's entity, bypasses
the protocol or game-id checks, or amplifies traffic (discovery answers
included) is a vulnerability.

Out of scope:

- **Game code.** A game crate is native Rust that the editor loads as a
  library and the player links. Running one runs its code, as in any engine.
  Only build and load games you trust.
- **The editor bridge and the MCP server** (`fanalor-bridge`, `fanalor-mcp`)
  are local development tools. The bridge listens on `127.0.0.1` only, and
  the MCP server speaks over stdio to the client that started it. Something
  already running as your user can drive them; that is by design.
- **Denial of service by volume alone** against a server you host on the
  open internet, without an amplification or a crash.
- Bugs in dependencies that Fanalor does not reach. Report those upstream;
  tell us if Fanalor is affected and we will update.
