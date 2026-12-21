//! Command-line interface definition (v0.1.0: single `send` command).

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Serve a file once and print a QR code to fetch it.
    Send {
        /// File to beam to the other device.
        #[arg(value_name = "PATH")]
        path: PathBuf,
        /// Keep serving after the first successful download.
        #[arg(long)]
        keep: bool,
    },
}

#[derive(Debug, Parser)]
#[command(
    name = "lanbeam",
    version,
    about = "Zero-config encrypted LAN file & clipboard beam",
    long_about = "Beam files, folders, and text across your LAN with a QR code — no internet, no servers, no accounts."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// Parse CLI arguments from the process command line.
    pub fn parse_args() -> Self {
        Cli::parse()
    }
}
