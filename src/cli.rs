//! Command-line interface definition.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Serve a file or folder once and print a QR code to fetch it.
    Send {
        /// File or directory to beam; omit (or pipe) to read from stdin.
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
        /// Keep serving after the first successful download.
        #[arg(long)]
        keep: bool,
        /// Announce a fixed 4-digit PIN instead of a random one.
        #[arg(long, value_name = "PIN")]
        pin: Option<String>,
        /// Treat stdin as text and serve a copy-to-clipboard page.
        #[arg(long = "text", conflicts_with = "path")]
        text: bool,
        /// Stop waiting for a download after this many seconds.
        #[arg(long, value_name = "SEC")]
        timeout: Option<u64>,
        /// Bind the HTTP server to a fixed port instead of a random one.
        #[arg(long, value_name = "PORT")]
        port: Option<u16>,
    },
    /// Receive files from a phone or PC via a drag-and-drop web page.
    Receive {
        /// Directory where uploaded files are saved.
        #[arg(short, long, value_name = "DIR", default_value = ".")]
        out: PathBuf,
    },
    /// Find a sender by its 4-digit PIN on the LAN and download the payload.
    Get {
        /// 4-digit PIN announced by `lanbeam send`.
        #[arg(value_name = "CODE")]
        code: String,
        /// Give up discovery/download after this many seconds.
        #[arg(long, value_name = "SEC", default_value_t = 60)]
        timeout: u64,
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
