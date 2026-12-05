# A running editor is driven through a bridge, not by speaking MCP

MCP M3. The editor, started with `--bridge [port]`, listens on
`127.0.0.1` (port 47810 unless given) for `fanalor-bridge` commands — one
JSON object per line, a `Request { id, command }` in and a
`Response { id, ok, error }` out. `fanalor-mcp`'s `editor_*` tools are its
client. Without the flag nothing is opened.

- **Split as the established bridges split.** The Unity and Godot MCP
  bridges put a small listener inside the editor (a package, an editor
  plugin) and the MCP server in a separate process that connects to it;
  the editor never links the protocol. Ours is the same shape, for the same
  reason and one more: the editor stays free of `rmcp` and `tokio`, and the
  bridge protocol is ours to keep small — a closed `Command` enum, not a
  general RPC — so it changes only when a tool needs it.
- **Applied in the frame, not on the socket's thread.** Each connection
  gets a thread that reads a line, queues it as a `Pending` and waits for
  its answer; `Editor::ui` polls the queue once a frame — after the history
  has watched, before any panel draws — and answers each request with what
  it did. A client's requests land one at a time, in order.
- **An AI edit is a person's edit.** Spawn, delete, reparent, rename and
  component set/remove go through `fanalor_scene::edit` — the same
  operations the file tools use — wrapped in `History::begin` /
  `commit_including`, one entry per call, labelled `AI: spawn`, `AI: set
  component`…: Ctrl+Z takes it back, and the Edit menu says what it would
  undo. A refused edit records nothing. Edits are refused while playing, as
  the inspector's are; reads answer the live world.
- **Play through the toolbar's paths.** `play`, `pause`, `step` (pauses
  first; 1–600 fixed steps) and `stop` (the authored scene back) call what
  the toolbar calls. Input while playing holds an action for N frames
  (`fanalor_core::input::HeldActions`, ticked in `App::update` and shared
  with `Headless` through `drive_action`), as a player would press it.
- **Seeing is the viewport as drawn.** `UiFrame::capture_viewport` reads
  back the graded viewport target — the scene lit and post-processed, no
  overlay — as a PNG, base64 in the answer and an image block in MCP.
- **Explicit, not a silent fallback.** The file tools and the `editor_*`
  tools are separate names rather than one set that falls back to files
  when no editor answers: a file written under an editor holding the same
  scene open would be overwritten by its next save. No editor is an
  answer naming the `--bridge` flag.
- **Local only.** Bound to loopback, and each peer is checked to be
  loopback all the same.

Pinned by `fanalor-bridge`'s `client.rs` and `protocol.rs` tests (a request
queued for the frame and its answer carried back, no editor listening an
error, every command reading back from its line),
`fanalor-core/src/input/drive.rs` (an action held its frames then let go,
held again restarting the count) and
`fanalor-editor/src/bridge/edits/tests.rs` (a spawn and a component set by
name path each one entry that undo restores; a refused edit records
nothing) and `fanalor-mcp/tests/editor.rs` (tools reach a stand-in editor
and carry its answers, the screenshot as an image block; no editor is an
answer naming the flag).
