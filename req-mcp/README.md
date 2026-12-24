# req-mcp: Model Context Protocol Server for Requirements Management

An MCP server for discovering, navigating, and managing requirement graphs.

## Running

Set `REQ_ROOT` to point to your requirements directory (typically `docs/src/requirements`), then run:

```sh
cargo run --release --bin req-mcp
```

The server listens on stdin/stdout for JSON-RPC messages (MCP protocol).

## Tools

- **`list_requirement_kinds`**: List all requirement kinds
- **`list_requirements`**: List requirements by kind with optional substring filtering
- **`get_requirement`**: Fetch a requirement by HRID with title, body, parents, and children
- **`get_children`**: Get direct child requirements
- **`get_parents`** / **`get_ancestors`** / **`get_descendants`**: Traverse the requirement graph
- **`review`**: List suspect parent-child links with fingerprint drift
- **`create_requirement_kind`**: Create a new requirement kind
- **`create_requirement`**: Create a new requirement with optional parent links
- **`update_requirement`**: Update the title, body, and/or tags of an existing requirement in place
- **`link_requirement`** / **`unlink_requirement`**: Manage parent-child traceability links between existing requirements
- **`delete_requirement`**: Delete a requirement, with `refuse`/`orphan`/`cascade` handling for children and a dry-run preview
- **`review_requirement`**: Mark a suspect parent-child link as reviewed

Planned but not yet available: cross-kind text search.

## Changes on disk

Every tool call reloads the requirements and `.req/config.toml` first, so edits made by your editor, git, or the `req` CLI are picked up without restarting the server.

If the files can't be loaded, for example because one is half-written or invalid:

- Read tools answer from the last valid state. The response starts with a `WARNING: stale data` text block, and its structured data has a `stale.reason` field naming the problem.
- Mutating tools make no changes and return an error with the reason.

Both recover on the next call once the files are valid. The server won't start if the files are invalid at launch.

With `allow_unrecognised = true`, a file that held a requirement but no longer parses counts as invalid, not as deleted. If you meant to turn it into an ordinary page, add it to `exclude` or restart the server.

Nothing locks the files themselves, so an edit saved in the brief moment while a mutating tool is running can still be overwritten.

## Local Setup

### Claude (claude-code)

Claude supports per-repo MCP configuration via `.mcp.json` **or** via its CLI.

**Local config (`.mcp.json` in repo root):**
```json
{
  "mcpServers": {
    "requiem": {
      "command": "cargo",
      "args": ["run", "-r", "--manifest-path", "{REPO_ROOT}/Cargo.toml", "--bin", "req-mcp"],
      "env": {
        "REQ_ROOT": "{REPO_ROOT}/docs/src/requirements"
      }
    }
  }
}
```
Open Claude in this directory; it will pick up the config. In chat, run `/mcp list` or ask the agent to use `req`.

**CLI add (from repo root):**
```sh
claude mcp add --transport stdio requiem --env REQ_ROOT=$(pwd)/docs/src/requirements --scope project -- cargo run -r --manifest-path $(pwd)/Cargo.toml --bin req-mcp
```

### Codex CLI

Codex uses `~/.codex/config.toml`. Add:

```toml
[mcp_servers.requiem]
command = "cargo"
args = ["run", "-r", "--manifest-path", "{REPO_ROOT}/Cargo.toml", "--bin", "req-mcp"]

[mcp_servers.requiem.env]
REQ_ROOT = "{REPO_ROOT}/docs/src/requirements"

[features]
rmcp_client = true
```

Restart Codex. Alternatively, add via CLI:

```sh
codex mcp add requiem --env REQ_ROOT=$(pwd)/docs/src/requirements -- cargo run -r --manifest-path $(pwd)/Cargo.toml --bin req-mcp
```
