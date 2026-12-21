//! Local-network helpers for building a scannable URL.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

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
}
