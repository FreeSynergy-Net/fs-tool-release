# fs-tool-mcp (interim)

This is a rail, not a security boundary: the server runs as the same user as its callers, so it keeps a caller on the allowed workflows and checked parameters but cannot stop one who can run the chain by hand.

A thin MCP server (stdio, newline JSON-RPC) over the tool chain, for use from outside a session. Five tools: `workflow-list`, `workflow-get`, `workflow-run`, `workflow-run-status`, `workflow-run-log`. These are the names of the door-based MCP that replaces this crate; then this crate is deleted.

What may run is data: `data/mcp-workflows.toml` (name, argv template with whole-element placeholders, typed parameters, `writes`, `require_dry_run`, `env`). A real run of a writing workflow needs `after_dry_run` (the id of a finished dry run with the same parameters, used once, at most an hour old) unless the file sets `require_dry_run = false` for it; one writing run goes at a time. A run is a supervised child process with a size-capped log in the run folder (mode 0700, never under `/tmp`); it goes on after the client has gone. Every call may carry a `caller` (free text, logged with the run, used for no right yet). A run id is opaque.

A writing workflow runs only a program found in `--bin-dir` (no search path), and the server refuses to start with a writing workflow and no `--bin-dir`. The command runs in its own process group, which is killed at the log cap and when the command ends; the cap is read every 100 ms, so a log can pass it by what is written in that time.

Start: `fs-tool-mcp --allow-list data/mcp-workflows.toml --run-dir <folder outside /tmp> [--bin-dir <folder with fs-release-chain>]`. In a client configuration the server entry is that command.
