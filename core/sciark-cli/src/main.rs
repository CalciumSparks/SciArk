//! `sciark-cli` — a thin harness around the shared core.
//!
//! It speaks the same JSON envelope as the native clients and is used for smoke tests
//! on machines without WinUI/Android/GTK toolchains.
//!
//! ```text
//! sciark-cli core.version
//! sciark-cli projects.create '{"title":"Demo","field":"Sociology"}'
//! sciark-cli --json '{"id":"1","method":"projects.list","params":{}}' --pretty
//! echo '{"id":"2","method":"app.bootstrap","params":{}}' | sciark-cli
//! sciark-cli --db C:\tmp\sciark-test.db projects.list
//! ```
//!
//! Exit status is the C ABI status: `0` transported response, `1` undecodable request,
//! `2` CLI usage error (or a core panic).

use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;

use sciark_core::{Core, CorePaths, CONTRACT_VERSION, VERSION};

#[derive(Debug, Default)]
struct Args {
    help: bool,
    version: bool,
    pretty: bool,
    db: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    json: Option<String>,
    request_file: Option<PathBuf>,
    method: Option<String>,
    params: Option<String>,
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(message) => {
            eprintln!("sciark-cli: {message}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<i32, String> {
    let args = parse_args()?;

    if args.help {
        print_help();
        return Ok(0);
    }
    if args.version {
        println!("sciark-cli {VERSION} (contract {CONTRACT_VERSION})");
        return Ok(0);
    }

    let request = build_request(&args)?;
    let core = build_core(&args)?;
    let outcome = core.dispatch(&request);

    let rendered = if args.pretty {
        match serde_json::from_str::<serde_json::Value>(&outcome.body) {
            Ok(value) => serde_json::to_string_pretty(&value).unwrap_or(outcome.body),
            Err(_) => outcome.body,
        }
    } else {
        outcome.body
    };

    let stdout = io::stdout();
    let mut handle = stdout.lock();
    writeln!(handle, "{rendered}").map_err(|err| format!("cannot write response: {err}"))?;
    Ok(outcome.status)
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut rest = std::env::args().skip(1);
    let mut positionals: Vec<String> = Vec::new();

    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => args.help = true,
            "-V" | "--version" => args.version = true,
            "--pretty" => args.pretty = true,
            "--db" => args.db = Some(next_value(&mut rest, "--db")?.into()),
            "--data-dir" => args.data_dir = Some(next_value(&mut rest, "--data-dir")?.into()),
            "--json" => args.json = Some(next_value(&mut rest, "--json")?),
            "--request-file" => {
                let path = next_value(&mut rest, "--request-file")?;
                args.request_file = Some(path.into());
            }
            "--method" => args.method = Some(next_value(&mut rest, "--method")?),
            "--params" => args.params = Some(next_value(&mut rest, "--params")?),
            other if other.starts_with("--") => {
                return Err(format!("unknown option '{other}' (try --help)"));
            }
            other => positionals.push(other.to_string()),
        }
    }

    if args.method.is_none() {
        args.method = positionals.first().cloned();
    }
    if args.params.is_none() {
        args.params = positionals.get(1).cloned();
    }
    if positionals.len() > 2 {
        return Err("too many positional arguments".to_string());
    }
    Ok(args)
}

fn next_value(rest: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    rest.next()
        .ok_or_else(|| format!("{flag} requires a value"))
}

fn build_request(args: &Args) -> Result<String, String> {
    if let Some(json) = &args.json {
        return Ok(json.clone());
    }
    if let Some(path) = &args.request_file {
        return fs::read_to_string(path)
            .map_err(|err| format!("cannot read '{}': {err}", path.display()));
    }
    if let Some(method) = &args.method {
        let params = match &args.params {
            Some(text) => serde_json::from_str::<serde_json::Value>(text)
                .map_err(|err| format!("params is not valid JSON: {err}"))?,
            None => serde_json::Value::Object(serde_json::Map::new()),
        };
        let request = serde_json::json!({
            "id": "cli",
            "method": method,
            "params": params,
        });
        return Ok(request.to_string());
    }
    if io::stdin().is_terminal() {
        return Err(
            "no request given (pass a method, --json, --request-file, or pipe stdin)".into(),
        );
    }
    let mut buffer = String::new();
    io::stdin()
        .read_to_string(&mut buffer)
        .map_err(|err| format!("cannot read stdin: {err}"))?;
    if buffer.trim().is_empty() {
        return Err("stdin was empty".to_string());
    }
    Ok(buffer)
}

fn build_core(args: &Args) -> Result<Core, String> {
    if args.db.is_none() && args.data_dir.is_none() {
        return Ok(Core::from_env());
    }
    let db_path = args.db.clone();
    let data_dir = match args.data_dir.clone() {
        Some(dir) => dir,
        None => db_path
            .as_ref()
            .and_then(|path| path.parent())
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let db_path = db_path.unwrap_or_else(|| data_dir.join("sciark.db"));
    Ok(Core::new(CorePaths::new(data_dir, db_path)))
}

fn print_help() {
    println!(
        "sciark-cli {VERSION} — SciArk native core harness\n\
         \n\
         USAGE:\n\
         \x20 sciark-cli <method> [params-json] [--pretty]\n\
         \x20 sciark-cli --json '<envelope>' [--pretty]\n\
         \x20 sciark-cli --request-file <path>\n\
         \x20 echo '<envelope>' | sciark-cli\n\
         \n\
         OPTIONS:\n\
         \x20 --json <json>         Dispatch a complete request envelope.\n\
         \x20 --request-file <path> Read the request envelope from a file.\n\
         \x20 --method <method>     Method name (also accepted as first positional).\n\
         \x20 --params <json>       Method params (also accepted as second positional).\n\
         \x20 --db <path>           Override SCIARK_DB_PATH for this call.\n\
         \x20 --data-dir <dir>      Override SCIARK_DATA_DIR for this call.\n\
         \x20 --pretty              Pretty-print the response.\n\
         \x20 -V, --version         Print harness/core version.\n\
         \x20 -h, --help            Print this help.\n\
         \n\
         ENVIRONMENT:\n\
         \x20 SCIARK_DB_PATH   Database file (default: <data dir>/sciark.db).\n\
         \x20 SCIARK_DATA_DIR  Data directory (settings.json + default database).\n\
         \n\
         EXIT STATUS:\n\
         \x20 0  JSON response produced (including ok:false errors)\n\
         \x20 1  request envelope could not be decoded\n\
         \x20 2  usage error"
    );
}
