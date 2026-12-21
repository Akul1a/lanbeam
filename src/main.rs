//! lanbeam — zero-config encrypted LAN file & clipboard beam.
//!
//! Entry point: parse the CLI, then hand off to the server module. All
//! fallible work returns `Result` so the process can exit cleanly with a
//! non-zero status and a readable message instead of panicking.

mod cli;
mod client;
mod crypto;
mod discovery;
mod error;
mod get;
mod qr;
mod receive;
mod server;

use std::process::ExitCode;

use cli::{Cli, Command};
use error::Result;
use server::{Payload, ServerConfig};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse_args();
    match cli.command {
        Command::Send {
            path,
            keep,
            pin,
            text,
            timeout,
            port,
        } => {
            let pin = match pin {
                Some(code) => Some(crypto::parse_pin(&code)?),
                None => None,
            };
            let payload = resolve_payload(path, text)?;
            server::serve(ServerConfig {
                payload,
                keep,
                pin,
                port,
                timeout,
            })
        }
        Command::Receive { out } => receive::run(&out, 0),
        Command::Get { code, timeout } => get::run(&code, timeout),
    }
}

/// Decide what to beam: an explicit path, a `--text` stdin read, or an
/// implicit stdin read when no path is given and stdin is piped.
fn resolve_payload(path: Option<std::path::PathBuf>, text: bool) -> Result<Payload> {
    match path {
        Some(path) => server::payload_from_path(&path),
        None => {
            let body = read_stdin()?;
            let _ = text; // text and stdin share the same clipboard rendering
            Ok(server::payload_from_text(body))
        }
    }
}

/// Read all of stdin as UTF-8, with a helpful error when it is a terminal.
fn read_stdin() -> Result<String> {
    use std::io::{IsTerminal, Read};
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err(error::Error::msg(
            "no PATH given and stdin is a terminal — pass a file/folder, pipe text in, or use --text",
        ));
    }
    let mut buffer = String::new();
    stdin
        .lock()
        .read_to_string(&mut buffer)
        .map_err(error::Error::Io)?;
    if buffer.is_empty() {
        return Err(error::Error::msg("stdin was empty — nothing to beam"));
    }
    Ok(buffer)
}
