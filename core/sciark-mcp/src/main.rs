//! `sciark-mcp` — Model Context Protocol server executable for the SciArk core.
//!
//! Default transport is stdio: one JSON-RPC 2.0 message per line on stdin/stdout, with
//! diagnostics only on stderr. `--http <addr>` serves the same handler over local HTTP
//! (`POST /mcp`, `GET /health`).
//!
//! ```text
//! sciark-mcp                                   # stdio, data dir from SCIARK_* env or platform default
//! sciark-mcp --data-dir /abs/data              # stdio, explicit profile directory
//! sciark-mcp --db /abs/data/sciark.db          # stdio, explicit database file
//! sciark-mcp --read-only --data-dir /abs/data  # hide and refuse every write tool
//! sciark-mcp --http 127.0.0.1:8765            # local Streamable-HTTP-style endpoint
//! ```

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use sciark_core::{Core, CorePaths, CONTRACT_VERSION, VERSION};
use sciark_mcp::{run_http, run_stdio, McpServer, SERVER_NAME};

#[derive(Debug, Default)]
struct Args {
    help: bool,
    version: bool,
    read_only: bool,
    data_dir: Option<PathBuf>,
    db: Option<PathBuf>,
    http: Option<String>,
}

fn main() {
    match run() {
        Ok(()) => {}
        Err(message) => {
            eprintln!("{SERVER_NAME}: {message}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    if args.help {
        print_help();
        return Ok(());
    }
    if args.version {
        println!("{SERVER_NAME} {VERSION} (sciark-core {VERSION}, contract {CONTRACT_VERSION})");
        return Ok(());
    }
    let core = build_core(&args)?;
    let server = McpServer::new(core, args.read_only);
    match args.http {
        Some(addr) => run_http(&server, &addr),
        None => {
            let stdin = io::stdin();
            let stdout = io::stdout();
            let mut writer = BufWriter::new(stdout.lock());
            run_stdio(&server, stdin.lock(), &mut writer)
                .map_err(|err| format!("stdio transport error: {err}"))?;
            let _ = writer.flush();
            Ok(())
        }
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut rest = std::env::args().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => args.help = true,
            "-V" | "--version" => args.version = true,
            "--read-only" => args.read_only = true,
            "--data-dir" => args.data_dir = Some(next_value(&mut rest, "--data-dir")?.into()),
            "--db" => args.db = Some(next_value(&mut rest, "--db")?.into()),
            "--http" => args.http = Some(next_value(&mut rest, "--http")?),
            other => return Err(format!("unknown option '{other}' (try --help)")),
        }
    }
    Ok(args)
}

fn next_value(rest: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    rest.next()
        .ok_or_else(|| format!("{flag} requires a value"))
}

fn build_core(args: &Args) -> Result<Core, String> {
    if args.db.is_none() && args.data_dir.is_none() {
        return Ok(Core::from_env());
    }
    let data_dir = match args.data_dir.clone() {
        Some(dir) => dir,
        None => args
            .db
            .as_ref()
            .and_then(|path| path.parent())
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let db_path = args
        .db
        .clone()
        .unwrap_or_else(|| data_dir.join("sciark.db"));
    Ok(Core::new(CorePaths::new(data_dir, db_path)))
}

fn print_help() {
    println!(
        "{SERVER_NAME} {VERSION} — SciArk MCP (Model Context Protocol) server\n\
         \n\
         USAGE:\n\
         \x20 sciark-mcp [OPTIONS]\n\
         \n\
         TRANSPORT:\n\
         \x20 (default)           stdio: newline-delimited JSON-RPC 2.0 on stdin/stdout.\n\
         \x20 --http <addr>       Serve Streamable-HTTP-style MCP on POST /mcp (and GET /health).\n\
         \x20                     Example: --http 127.0.0.1:8765 (loopback by default).\n\
         \n\
         OPTIONS:\n\
         \x20 --data-dir <dir>    Data directory (settings.json + default database).\n\
         \x20 --db <path>         Explicit SQLite database file.\n\
         \x20 --read-only         Hide and refuse every write tool (safe read-only agent access).\n\
         \x20 -V, --version       Print server/core version.\n\
         \x20 -h, --help          Print this help.\n\
         \n\
         ENVIRONMENT (used when --data-dir/--db are absent):\n\
         \x20 SCIARK_DB_PATH      Database file (default: <data dir>/sciark.db).\n\
         \x20 SCIARK_DATA_DIR     Data directory (alias: SCIARK_USER_DATA).\n\
         \n\
         BOUNDARIES:\n\
         \x20 Local only: the server dispatches core JSON RPCs; the core is the only SQLite\n\
         \x20 writer. No model calls, no stored keys, no campus login automation. Diagnostics\n\
         \x20 go to stderr only; stdout carries JSON-RPC responses only."
    );
}
