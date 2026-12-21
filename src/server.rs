//! Minimal single-request HTTP server backed by std::net.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use colored::Colorize;

use crate::crypto;
use crate::error::{Error, Result};

pub struct ServerConfig {
    pub path: PathBuf,
    pub keep: bool,
    /// Optional fixed PIN; a random one is generated when `None`.
    pub pin: Option<u16>,
}

/// Bring up an HTTP listener and serve `path` (file or folder).
///
/// Hangs until a client downloads the payload. With `--keep`, it keeps
/// listening after each successful transfer until the process is stopped.
pub fn serve(config: ServerConfig) -> Result<()> {
    let (payload_path, cleanup) = prepare_payload(&config.path)?;
    let metadata = fs::metadata(&payload_path)?;
    let size = metadata.len();
    let file_name = payload_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "payload".into());

    let listener = TcpListener::bind("0.0.0.0:0")
        .map_err(|e| Error::msg(format!("cannot bind listener: {e}")))?;
    let port = listener.local_addr()?.port();
    let token = crypto::generate_token(16);
    let url = crate::client::download_url(port, &token, &file_name);
    let pin = config.pin.unwrap_or_else(crate::discovery::generate_pin);
    let checksum = crypto::sha256_reader(BufReader::new(File::open(&payload_path)?))?;
    let kind = if metadata.is_file() && payload_path.extension().map(|e| e == "gz").unwrap_or(false)
    {
        "folder"
    } else {
        "file"
    };

    println!(
        "{} {}",
        "lanbeam".bright_green().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );
    println!(
        "{} {} ({} bytes)",
        "payload:".bold(),
        file_name.cyan(),
        size
    );
    println!("{} {}", "url:    ".bold(), url);
    println!("{} {}", "token:  ".bold(), token);
    println!(
        "{} {} {}",
        "pin:    ".bold(),
        format!("{pin:04}").bright_yellow().bold(),
        "(lanbeam get <PIN> from another machine)".dimmed()
    );
    println!("{} {}", "sha256: ".bold(), checksum);
    crate::qr::render_url(&url)?;
    println!(
        "{} listening on 0.0.0.0:{} — waiting for a download…",
        "◉".cyan(),
        port
    );

    // Announce the PIN on the LAN in the background so `lanbeam get` can find us.
    let announcement = crate::discovery::Announcement {
        pin,
        http_port: port,
        kind: kind.to_string(),
        file_name: file_name.clone(),
        token: token.clone(),
        checksum: checksum.clone(),
    };
    let announce_deadline = Instant::now() + Duration::from_secs(3600);
    thread::spawn(move || {
        if let Ok(announcer) = crate::discovery::Announcer::bind() {
            announcer.announce_until(&announcement, Duration::from_secs(1), announce_deadline);
        }
    });

    loop {
        let (stream, peer) = listener.accept()?;
        match handle_client(stream, &payload_path, &token, &file_name) {
            Ok(served) => {
                if served {
                    println!(
                        "{} delivered {} to {}",
                        "✓".bright_green(),
                        file_name.cyan(),
                        peer
                    );
                    if !config.keep {
                        break;
                    }
                }
            }
            Err(err) => eprintln!("{} request from {peer}: {err}", "!".yellow()),
        }
    }

    if let Some(path) = cleanup {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

/// Resolve the payload: files are served directly, folders are packed to a
/// temporary `.tar.gz` whose path is returned as the cleanup target.
fn prepare_payload(path: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    let metadata = fs::metadata(path)
        .map_err(|e| Error::msg(format!("cannot read {}: {e}", path.display())))?;
    if metadata.is_dir() {
        let archive = temp_archive_path(path)?;
        pack_dir(path, &archive)?;
        Ok((archive.clone(), Some(archive)))
    } else {
        Ok((path.to_path_buf(), None))
    }
}

fn handle_client(stream: TcpStream, payload: &Path, token: &str, file_name: &str) -> Result<bool> {
    let mut writer = stream.try_clone()?;
    let (method, target) = read_request_line(&stream)?;

    if method != "GET" {
        writer.write_all(&simple_response(405, "Method Not Allowed"))?;
        return Ok(false);
    }

    let prefix = format!("/dl/{token}/");
    if !target.starts_with(&prefix) {
        writer.write_all(&simple_response(403, "Forbidden: invalid token"))?;
        return Ok(false);
    }

    let file = File::open(payload)?;
    let length = file.metadata()?.len();
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{file_name}\"\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    writer.write_all(header.as_bytes())?;
    std::io::copy(&mut BufReader::new(file), &mut writer)?;
    writer.flush()?;
    Ok(true)
}

fn read_request_line(stream: &TcpStream) -> Result<(String, String)> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    // Drain the rest of the request head up to the blank line.
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }
    Ok((method, target))
}

fn simple_response(status: u16, message: &str) -> Vec<u8> {
    let reason = if status == 403 {
        "Forbidden"
    } else {
        "Method Not Allowed"
    };
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    )
    .into_bytes()
}

fn temp_archive_path(path: &Path) -> Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = format!(
        "{}.tar.gz",
        path.file_name()
            .map(|s| s.to_string_lossy())
            .unwrap_or_else(|| "folder".into())
    );
    Ok(parent.join(name))
}

/// Build a `.tar.gz` containing every entry under `dir`, streamed to `dest`.
pub fn pack_dir(dir: &Path, dest: &Path) -> Result<()> {
    let file = File::create(dest)?;
    let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    let mut builder = tar::Builder::new(encoder);
    builder.follow_symlinks(false);
    builder.append_dir_all(".", dir)?;
    let encoder = builder.into_inner()?;
    encoder.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_dir_creates_non_empty_archive() {
        let tmp = std::env::temp_dir().join(format!("lanbeam-test-{}", crypto::generate_token(8)));
        fs::create_dir_all(tmp.join("sub")).expect("create dir");
        fs::write(tmp.join("hello.txt"), b"hello").expect("write");
        fs::write(tmp.join("sub/world.txt"), b"world").expect("write");

        let archive = tmp.join("out.tar.gz");
        pack_dir(&tmp, &archive).expect("pack");
        let size = fs::metadata(&archive).expect("meta").len();
        assert!(size > 0);

        let _ = fs::remove_dir_all(&tmp);
    }
}
