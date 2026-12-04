# 12. Working with an AI client

`fanalor-mcp` is an MCP server: it gives an AI client (Claude Code, Claude
Desktop, any MCP client) tools to read and edit a project's scenes and
assets, run a scene headless and look at a screenshot, and build and test.
With an editor open, it drives that editor live. The full tool list is in
[docs/MCP.md](../MCP.md); this chapter is the short way in.

## On the project's files

Build it once, so the client's first start is not a compile:

```sh
cargo build -p fanalor-mcp
```

Then tell the client how to start it. For Claude Code, a `.mcp.json` at the
repository root:

```json
{
  "mcpServers": {
    "fanalor": {
      "command": "cargo",
      "args": ["run", "-q", "-p", "fanalor-mcp", "--", "--project", "."]
    }
  }
}
```

The asset root is `<project>/assets`; `--assets` names another, for a game
crate's own (`--assets games/my-game/assets`). Ask the client for something
concrete — "put a sprite named Crate at (2, 1) in `scenes/main.ron` and
run the scene for 120 frames holding `move_right`" — and it answers with
where things ended up and a screenshot.

Each edit is saved whole or not at all, and entities are named by id or by
a path of names (`"Player/Arm"`). A component is written as the scene file
holds it; the client starts from `components_list`'s template. The file
tools know the engine's components, not the ones a game crate registers.

## In a running editor

```sh
cargo run -p fanalor-editor -- --bridge
```

With the bridge on, the `editor_*` tools act on the scene you have open, and
you watch each change appear. Every AI edit is one undo entry, labelled
`AI: …`, so `Ctrl+Z` takes it back like your own. The client can select,
play, pause, step, hold input actions, profile and take a screenshot of the
viewport. Edits and saves are refused while playing.

With an editor open on a scene, edit that scene through the `editor_*`
tools, not the file tools: the editor's next save would overwrite a file
written underneath it.

## What it can reach

Only the project: every path is an asset path inside the asset root, and
`..`, absolute paths and links out of it are refused. The server speaks
over stdio to the client that started it; the bridge is off unless
`--bridge` is given, and listens on `127.0.0.1` only. cargo is run only
with arguments the server builds from checked names.
