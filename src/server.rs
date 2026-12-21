//! Minimal single-request HTTP server backed by std::net.
//!
//! Serves exactly one payload — a file, a folder packed to tar.gz, or a text
//! snippet — and shuts down after the first successful transfer (unless
//! `--keep`). A random URL token guards access; the payload kind decides both
//! the response body and the browser page.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use colored::Colorize;

use crate::crypto;
use crate::error::{Error, Result};

/// What the sender is beaming.
pub enum Payload {
    /// A regular file copied verbatim.
    File { path: PathBuf, name: String },
    /// A directory packed to a temporary tar.gz (`cleanup` removes it later).
    Folder { archive: PathBuf, name: String },
    /// A UTF-8 text snippet served as an HTML copy page.
    Text { body: String, name: String },
}

impl Payload {
    pub fn name(&self) -> &str {
        match self {
            Payload::File { name, .. }
            | Payload::Folder { name, .. }
            | Payload::Text { name, .. } => name,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Payload::File { .. } => "file",
            Payload::Folder { .. } => "folder",
            Payload::Text { .. } => "text",
        }
    }

    fn cleanup_path(&self) -> Option<&Path> {
        match self {
            Payload::Folder { archive, .. } => Some(archive),
            _ => None,
        }
    }
}

pub struct ServerConfig {
    pub payload: Payload,
    pub keep: bool,
    /// Optional fixed PIN; a random one is generated when `None`.
    pub pin: Option<u16>,
    /// Optional fixed TCP port; a random one is chosen when `None`.
    pub port: Option<u16>,
    /// Optional timeout (seconds) for waiting on an incoming connection.
    pub timeout: Option<u64>,
}

/// Bring up the HTTP listener and serve the payload.
pub fn serve(config: ServerConfig) -> Result<()> {
    let payload = Arc::new(config.payload);
    let name = payload.name().to_string();
    let kind = payload.kind();

    let bind_addr = format!("0.0.0.0:{}", config.port.unwrap_or(0));
    let listener = TcpListener::bind(&bind_addr)
        .map_err(|e| Error::msg(format!("cannot bind {bind_addr}: {e}")))?;
    let port = listener.local_addr()?.port();
    let token = crypto::generate_token(16);
    let url = crate::client::download_url(port, &token, &name);
    let pin = config.pin.unwrap_or_else(crate::discovery::generate_pin);
    let checksum = payload_checksum(&payload)?;
    let size = payload_size(&payload);

    println!(
        "{} {}",
        "lanbeam".bright_green().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );
    println!(
        "{} {} [{}] ({} bytes)",
        "payload:".bold(),
        name.cyan(),
        kind,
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
    match config.timeout {
        Some(secs) => println!(
            "{} listening on 0.0.0.0:{} — waiting up to {}s for a download…",
            "◉".cyan(),
            port,
            secs
        ),
        None => println!(
            "{} listening on 0.0.0.0:{} — waiting for a download…",
            "◉".cyan(),
            port
        ),
    }

    // Announce the PIN on the LAN so `lanbeam get` can find us.
    let announcement = crate::discovery::Announcement {
        pin,
        http_port: port,
        kind: kind.to_string(),
        file_name: name.clone(),
        token: token.clone(),
        checksum: checksum.clone(),
    };
    let announce_for = config.timeout.unwrap_or(3600).max(1);
    thread::spawn(move || {
        if let Ok(announcer) = crate::discovery::Announcer::bind() {
            let deadline = Instant::now() + Duration::from_secs(announce_for);
            announcer.announce_until(&announcement, Duration::from_secs(1), deadline);
        }
    });

    let deadline = config
        .timeout
        .map(|secs| Instant::now() + Duration::from_secs(secs));

    loop {
        if let Some(deadline) = deadline {
            let now = Instant::now();
            if now >= deadline {
                println!("{} no download before timeout, exiting", "!".yellow());
                break;
            }
        }
        // Poll so the timeout is honoured even with no incoming connection.
        listener.set_nonblocking(true)?;
        match listener.accept() {
            Ok((stream, peer)) => {
                listener.set_nonblocking(false)?;
                let payload = Arc::clone(&payload);
                let token = token.clone();
                let name = name.clone();
                let served = handle_client(stream, &payload, &token, &name)?;
                if served {
                    println!(
                        "{} delivered {} to {}",
                        "✓".bright_green(),
                        name.cyan(),
                        peer
                    );
                    if !config.keep {
                        break;
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(150));
            }
            Err(err) => {
                listener.set_nonblocking(false)?;
                return Err(Error::Io(err));
            }
        }
    }

    if let Some(path) = payload.cleanup_path() {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

fn payload_size(payload: &Payload) -> u64 {
    match payload {
        Payload::File { path, .. } | Payload::Folder { archive: path, .. } => {
            fs::metadata(path).map(|m| m.len()).unwrap_or(0)
        }
        Payload::Text { body, .. } => body.len() as u64,
    }
}

fn payload_checksum(payload: &Payload) -> Result<String> {
    match payload {
        Payload::File { path, .. } | Payload::Folder { archive: path, .. } => {
            crypto::sha256_reader(BufReader::new(File::open(path)?))
        }
        Payload::Text { body, .. } => Ok(crypto::sha256_hex(body.as_bytes())),
    }
}

fn handle_client(stream: TcpStream, payload: &Payload, token: &str, name: &str) -> Result<bool> {
    let mut writer = stream.try_clone()?;
    let (method, target) = read_request_line(&stream)?;

    if method != "GET" {
        writer.write_all(&simple_response(405, "Method Not Allowed"))?;
        return Ok(false);
    }

    let dl_prefix = format!("/dl/{token}/");
    let raw_prefix = format!("/raw/{token}/");

    if target.starts_with(&raw_prefix) {
        serve_raw(&mut writer, payload)?;
        return Ok(true);
    }
    if !target.starts_with(&dl_prefix) {
        writer.write_all(&simple_response(403, "Forbidden: invalid token"))?;
        return Ok(false);
    }

    match payload {
        Payload::File { path, .. } | Payload::Folder { archive: path, .. } => {
            let file = File::open(path)?;
            let length = file.metadata()?.len();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            writer.write_all(header.as_bytes())?;
            std::io::copy(&mut BufReader::new(file), &mut writer)?;
            writer.flush()?;
        }
        Payload::Text { body, .. } => {
            let page = text_page(body);
            write_body(&mut writer, "text/html; charset=utf-8", page.as_bytes())?;
        }
    }
    Ok(true)
}

/// Serve the raw payload bytes (used by `lanbeam get` for text and files).
fn serve_raw(writer: &mut TcpStream, payload: &Payload) -> Result<()> {
    match payload {
        Payload::File { path, .. } | Payload::Folder { archive: path, .. } => {
            let file = File::open(path)?;
            let length = file.metadata()?.len();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            writer.write_all(header.as_bytes())?;
            std::io::copy(&mut BufReader::new(file), writer)?;
            writer.flush()?;
        }
        Payload::Text { body, .. } => {
            write_body(writer, "text/plain; charset=utf-8", body.as_bytes())?;
        }
    }
    Ok(())
}

fn write_body(writer: &mut TcpStream, content_type: &str, body: &[u8]) -> Result<()> {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    writer.write_all(header.as_bytes())?;
    writer.write_all(body)?;
    writer.flush()?;
    Ok(())
}

fn read_request_line(stream: &TcpStream) -> Result<(String, String)> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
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

/// Build the dark, mobile-friendly page shown for a text beam.
fn text_page(body: &str) -> String {
    let escaped = html_escape(body);
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>lanbeam — text</title>
<style>
  :root {{ color-scheme: dark; }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; min-height: 100vh; display: grid; place-items: center;
    background: radial-gradient(1200px 800px at 50% -10%, #1b2a41 0%, #0b1220 55%, #070b13 100%);
    font: 15px/1.55 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; color: #e6edf7;
  }}
  main {{ width: min(92vw, 640px); padding: 26px; }}
  header {{ display: flex; align-items: center; justify-content: space-between; margin-bottom: 14px; }}
  header h1 {{ margin: 0; font-size: 20px; }}
  pre {{
    margin: 0; padding: 18px; border-radius: 14px;
    background: rgba(255,255,255,.04); border: 1px solid #23324a;
    white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    max-height: 60vh; overflow: auto;
  }}
  button {{
    border: 0; border-radius: 10px; padding: 9px 16px; cursor: pointer;
    font-size: 14px; font-weight: 600; color: #04121f;
    background: linear-gradient(90deg,#5ec2ff,#6fdc8c);
  }}
  button:active {{ transform: scale(.97); }}
</style>
</head>
<body>
<main>
  <header>
    <h1>lanbeam ✦ text</h1>
    <button id="copy" type="button">Copy</button>
  </header>
  <pre id="text">{escaped}</pre>
</main>
<script>
  const btn = document.getElementById('copy');
  const text = document.getElementById('text').innerText;
  btn.onclick = async () => {{
    try {{
      await navigator.clipboard.writeText(text);
      btn.textContent = 'Copied ✓';
    }} catch (e) {{
      const r = document.createRange();
      r.selectNodeContents(document.getElementById('text'));
      const sel = window.getSelection();
      sel.removeAllRanges(); sel.addRange(r);
      btn.textContent = document.execCommand('copy') ? 'Copied ✓' : 'Press Ctrl+C';
    }}
    setTimeout(() => btn.textContent = 'Copy', 1600);
  }};
</script>
</body>
</html>"#
    )
}

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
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

/// Resolve a filesystem path into a [`Payload`], packing folders on the fly.
pub fn payload_from_path(path: &Path) -> Result<Payload> {
    let metadata = fs::metadata(path)
        .map_err(|e| Error::msg(format!("cannot read {}: {e}", path.display())))?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "payload".into());
    if metadata.is_dir() {
        let archive = temp_archive_path(path)?;
        pack_dir(path, &archive)?;
        Ok(Payload::Folder {
            archive,
            name: format!("{name}.tar.gz"),
        })
    } else {
        Ok(Payload::File {
            path: path.to_path_buf(),
            name,
        })
    }
}

/// Wrap an in-memory text body as a text payload.
pub fn payload_from_text(body: String) -> Payload {
    Payload::Text {
        body,
        name: "clipboard.txt".to_string(),
    }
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

    #[test]
    fn html_escape_neutralises_tags() {
        assert_eq!(html_escape("<b>&\"'"), "&lt;b&gt;&amp;&quot;&#39;");
    }

    #[test]
    fn text_page_contains_copy_button() {
        let page = text_page("hello <world>");
        assert!(page.contains("Copy"));
        assert!(page.contains("hello &lt;world&gt;"));
    }
}
