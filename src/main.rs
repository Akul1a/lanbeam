//! lanbeam — zero-config encrypted LAN file & clipboard beam.
//!
//! Entry point: parse the CLI, then hand off to the server module. All
//! fallible work returns `Result` so the process can exit cleanly with a
//! non-zero status and a readable message instead of panicking.

mod cli;
mod client;
mod crypto;
mod error;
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
        Command::Send { path, keep } => server::serve(ServerConfig { path, keep }),
        Command::Receive { out } => receive::run(&out, 0),
    }
}
