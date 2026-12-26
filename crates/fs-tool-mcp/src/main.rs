//! `fs-tool-mcp --allow-list <file> --run-dir <folder> [--bin-dir <folder>]`: the MCP server on stdin and stdout.
//! `fs-tool-mcp --supervise <run folder>`: the supervisor of one run (started by the server itself).

use fs_tool_mcp::runs::Store;
use fs_tool_mcp::tools::Server;
use fs_tool_mcp::{allow_list, protocol, supervise};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    if let Some(dir) = value("--supervise") {
        std::process::exit(supervise::supervise(&dir));
    }
    match start(
        value("--allow-list").as_ref(),
        value("--run-dir").as_ref(),
        value("--bin-dir"),
    ) {
        Ok(server) => serve(&server),
        Err(message) => {
            eprintln!("fs-tool-mcp: {message}");
            std::process::exit(2);
        }
    }
}

fn start(
    allow_list: Option<&PathBuf>,
    run_dir: Option<&PathBuf>,
    bin_dir: Option<PathBuf>,
) -> Result<Server, String> {
    let file = allow_list
        .as_ref()
        .ok_or("--allow-list <file> is required")?;
    let run_dir = run_dir
        .as_ref()
        .ok_or("--run-dir <folder> is required (never /tmp)")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let workflows = allow_list::parse(&text).map_err(|e| e.to_string())?;
    let store = Store::open(run_dir).map_err(|e| e.to_string())?;
    if bin_dir.is_none() && workflows.iter().any(|w| w.writes) {
        return Err(
            "--bin-dir <folder> is required when a workflow writes (no search path for those)"
                .to_owned(),
        );
    }
    let supervisor = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(Server {
        workflows,
        store,
        bin_dir,
        supervisor,
    })
}

fn serve(server: &Server) {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines().map_while(Result::ok) {
        if let Some(answer) = protocol::handle_line(server, &line) {
            if writeln!(out, "{answer}")
                .and_then(|()| out.flush())
                .is_err()
            {
                break;
            }
        }
    }
}
