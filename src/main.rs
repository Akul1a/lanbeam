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
use server::ServerConfig;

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
        Command::Send { path, keep, pin } => {
            let pin = match pin {
                Some(code) => Some(crypto::parse_pin(&code)?),
                None => None,
            };
            server::serve(ServerConfig { path, keep, pin })
        }
        Command::Receive { out } => receive::run(&out, 0),
        Command::Get { code, timeout } => get::run(&code, timeout),
    }
}
