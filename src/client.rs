//! Local-network helpers: IP detection, URL building, and an HTTP client used
//! by `lanbeam get` to download a payload with progress and SHA-256 checks.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::time::Duration;

use colored::Colorize;

use crate::crypto;
use crate::error::{Error, Result};

/// Best-effort detection of the machine's primary IPv4 address.
///
/// A UDP `connect` only installs a route; no packets are sent, so this works
/// without internet access as long as a default route exists.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    const PROBES: [&str; 3] = ["8.8.8.8:80", "10.255.255.255:1", "1.1.1.1:80"];
    for probe in PROBES {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(probe).is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    if let IpAddr::V4(ip) = addr.ip() {
                        if !ip.is_loopback() {
                            return Some(ip);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Build the download URL encoded in the QR code: `/dl/<token>/<file>`.
pub fn download_url(port: u16, token: &str, file_name: &str) -> String {
    let host = local_ipv4()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    format!("http://{host}:{port}/dl/{token}/{}", url_encode(file_name))
}

/// Percent-encode a filename for safe inclusion in a URL path.
fn url_encode(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A live HTTP response whose body is still streaming from the socket.
pub struct HttpResponse {
    pub status: u16,
    pub content_length: Option<u64>,
    stream: TcpStream,
}

impl HttpResponse {
    /// Read the remaining body into memory (for small text payloads).
    pub fn read_to_string(mut self) -> Result<String> {
        let mut body = Vec::new();
        self.stream.read_to_end(&mut body)?;
        String::from_utf8(body).map_err(|_| Error::msg("response body was not valid UTF-8"))
    }

    /// Stream the body into `path`, drawing a progress bar on stderr.
    pub fn download_to(mut self, path: &Path) -> Result<u64> {
        let mut file = File::create(path)?;
        let total = self.content_length;
        let mut written: u64 = 0;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = self.stream.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            written += read as u64;
            draw_progress(written, total);
        }
        file.flush()?;
        draw_progress(written, total);
        eprintln!();
        Ok(written)
    }
}

/// Send a GET request and return the parsed response head.
pub fn http_get(host: &str, port: u16, path: &str) -> Result<HttpResponse> {
    let mut stream = connect(host, port)?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: lanbeam\r\nConnection: close\r\nAccept: */*\r\n\r\n"
    );
    stream.write_all(request.as_bytes())?;
    stream.flush()?;
    read_response_head(stream)
}

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    let mut addrs = (host, port)
        .to_socket_addrs()
        .map_err(|_| Error::msg(format!("could not resolve {host}:{port}")))?;
    let addr = addrs
        .next()
        .ok_or_else(|| Error::msg(format!("no address found for {host}:{port}")))?;
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(15))?;
    stream.set_read_timeout(Some(Duration::from_secs(120)))?;
    Ok(stream)
}

fn read_response_head(stream: TcpStream) -> Result<HttpResponse> {
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader.read_line(&mut status_line)?;
    let status = parse_status(&status_line)
        .ok_or_else(|| Error::msg("malformed HTTP status line from server"))?;

    let mut content_length = None;
    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            content_length = value.trim().parse::<u64>().ok();
        }
    }

    Ok(HttpResponse {
        status,
        content_length,
        stream: reader.into_inner(),
    })
}

fn parse_status(line: &str) -> Option<u16> {
    let mut parts = line.split_whitespace();
    let _version = parts.next()?;
    parts.next()?.parse::<u16>().ok()
}

/// Download a payload to `dest` and verify it against `expected_sha256`.
pub fn download_verified(url: &str, dest: &Path, expected_sha256: &str) -> Result<()> {
    let (host, port, path) = split_url(url)?;
    let response = http_get(&host, port, &path)?;
    if response.status != 200 {
        return Err(Error::msg(format!(
            "server responded with HTTP {}",
            response.status
        )));
    }
    response.download_to(dest)?;

    let file = File::open(dest)?;
    let actual = crypto::sha256_reader(BufReader::new(file))?;
    if actual != expected_sha256.trim().to_ascii_lowercase() {
        let _ = std::fs::remove_file(dest);
        return Err(Error::msg(format!(
            "checksum mismatch: expected {expected_sha256}, got {actual}"
        )));
    }
    Ok(())
}

/// Fetch a full text payload into memory.
pub fn fetch_text(url: &str) -> Result<String> {
    let (host, port, path) = split_url(url)?;
    let response = http_get(&host, port, &path)?;
    if response.status != 200 {
        return Err(Error::msg(format!(
            "server responded with HTTP {}",
            response.status
        )));
    }
    response.read_to_string()
}

/// Minimal `http://host[:port]/path` splitter.
pub fn split_url(url: &str) -> Result<(String, u16, String)> {
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| Error::msg(format!("unsupported URL: {url}")))?;
    let (authority, path) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    match authority.rsplit_once(':') {
        Some((host, port)) => {
            let port = port
                .parse::<u16>()
                .map_err(|_| Error::msg(format!("invalid port in {url}")))?;
            Ok((host.to_string(), port, path.to_string()))
        }
        None => Ok((authority.to_string(), 80, path.to_string())),
    }
}

fn draw_progress(done: u64, total: Option<u64>) {
    const WIDTH: u64 = 32;
    let (filled, percent, label) = match total {
        Some(total) if total > 0 => {
            let ratio = done.min(total) as f64 / total as f64;
            (
                (ratio * WIDTH as f64) as u64,
                format!("{:>3.0}%", ratio * 100.0),
                format!("{}/{}", human_bytes(done), human_bytes(total)),
            )
        }
        _ => (0, "  ?".to_string(), human_bytes(done)),
    };
    let bar: String = "█".repeat(filled as usize) + &"░".repeat((WIDTH - filled) as usize);
    eprint!("\r{} {} {}", bar.cyan(), percent.green(), label);
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_url_contains_port_token_and_name() {
        let url = download_url(8080, "abc123", "report.pdf");
        assert!(url.starts_with("http://"));
        assert!(url.contains(":8080"));
        assert!(url.ends_with("/dl/abc123/report.pdf"));
    }

    #[test]
    fn url_encoding_escapes_spaces() {
        assert_eq!(url_encode("my file.txt"), "my%20file.txt");
    }

    #[test]
    fn split_url_with_port() {
        let (host, port, path) = split_url("http://192.168.1.5:8080/dl?token=x").expect("valid");
        assert_eq!(host, "192.168.1.5");
        assert_eq!(port, 8080);
        assert_eq!(path, "/dl?token=x");
    }

    #[test]
    fn split_url_defaults_port() {
        let (host, port, path) = split_url("http://example.lan").expect("valid");
        assert_eq!(host, "example.lan");
        assert_eq!(port, 80);
        assert_eq!(path, "/");
    }

    #[test]
    fn split_url_rejects_other_schemes() {
        assert!(split_url("https://example.lan").is_err());
    }

    #[test]
    fn parse_status_line() {
        assert_eq!(parse_status("HTTP/1.1 200 OK\r\n"), Some(200));
        assert_eq!(parse_status("HTTP/1.1 404 Not Found\r\n"), Some(404));
        assert_eq!(parse_status("garbage"), None);
    }
}
