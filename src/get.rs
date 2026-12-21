//! `lanbeam get <PIN>`: find a sender on the LAN and download its payload.

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use colored::Colorize;

use crate::crypto;
use crate::discovery::{Announcement, Listener};
use crate::error::{Error, Result};

/// Discover a sender by PIN, then download and verify its payload.
pub fn run(code: &str, timeout_secs: u64) -> Result<()> {
    let pin = crypto::parse_pin(code)?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));

    println!(
        "{} searching the LAN for PIN {}…",
        "◌".cyan(),
        format!("{pin:04}").bright_yellow().bold()
    );
    let listener = Listener::bind()?;
    let (announcement, source) = listener.wait_for(pin, deadline)?;
    let host = source.ip();
    println!(
        "{} found sender at {} — {} ({})",
        "✓".bright_green(),
        host,
        announcement.file_name.cyan(),
        announcement.kind
    );

    let url = build_url(host, &announcement);

    if announcement.kind == "text" {
        let text = crate::client::fetch_text(&url)?;
        let actual = crypto::sha256_hex(text.as_bytes());
        if actual != announcement.checksum.to_ascii_lowercase() {
            return Err(Error::msg("checksum mismatch on received text"));
        }
        println!("{}", "── received text ──".dimmed());
        println!("{text}");
        return Ok(());
    }

    let dest = unique_path(Path::new(&announcement.file_name));
    println!(
        "{} downloading to {} …",
        "↓".cyan(),
        dest.display().to_string().green()
    );
    crate::client::download_verified(&url, &dest, &announcement.checksum)?;
    println!(
        "{} saved {} — SHA-256 verified",
        "✓".bright_green(),
        dest.display().to_string().cyan()
    );
    Ok(())
}

/// Never clobber an existing file: `name.ext` -> `name.1.ext` -> `name.2.ext`.
fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "download".into());
    let ext = path.extension().map(|s| s.to_string_lossy().into_owned());
    let mut counter = 1u32;
    loop {
        let candidate = match &ext {
            Some(ext) => parent.join(format!("{stem}.{counter}.{ext}")),
            None => parent.join(format!("{stem}.{counter}")),
        };
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

fn build_url(host: IpAddr, announcement: &Announcement) -> String {
    format!(
        "http://{host}:{}/raw/{}/{}",
        announcement.http_port,
        announcement.token,
        percent_encode(&announcement.file_name)
    )
}

fn percent_encode(name: &str) -> String {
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
    use std::net::Ipv4Addr;

    #[test]
    fn builds_download_url() {
        let announcement = Announcement {
            pin: 1234,
            http_port: 8080,
            kind: "file".into(),
            file_name: "my file.txt".into(),
            token: "tok".into(),
            checksum: String::new(),
        };
        let url = build_url(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5)), &announcement);
        assert_eq!(url, "http://10.0.0.5:8080/raw/tok/my%20file.txt");
    }

    #[test]
    fn unique_path_avoids_clobbering() {
        let dir =
            std::env::temp_dir().join(format!("lanbeam-unique-{}", crypto::generate_token(6)));
        std::fs::create_dir_all(&dir).expect("dir");
        let original = dir.join("report.txt");
        std::fs::write(&original, b"x").expect("write");
        let unique = unique_path(&original);
        assert_eq!(
            unique.file_name().map(|s| s.to_string_lossy().into_owned()),
            Some("report.1.txt".to_string())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
