//! Token generation, PIN parsing, and SHA-256 hashing.
//!
//! The download URL carries a random URL-safe token, so only a device that
//! scanned the QR code (or was paired via the PIN) can fetch the payload.

use std::fmt::Write as _;
use std::io::Read;

use rand::Rng;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// URL-safe alphabet for tokens (alphanumeric, no escaping needed).
const TOKEN_CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Generate a random alphanumeric token of the given length.
pub fn generate_token(len: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| {
            let index = rng.gen_range(0..TOKEN_CHARSET.len());
            TOKEN_CHARSET[index] as char
        })
        .collect()
}

/// Lowercase hex SHA-256 of an in-memory buffer.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_encode(&hasher.finalize())
}

/// Streaming SHA-256 over any reader (used for large files and archives).
pub fn sha256_reader<R: Read>(mut reader: R) -> Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Parse a user-provided 4-digit PIN, returning an error on malformed input.
pub fn parse_pin(code: &str) -> Result<u16> {
    let trimmed = code.trim();
    if trimmed.len() != 4 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::msg("PIN must be exactly 4 digits (0000-9999)"));
    }
    trimmed
        .parse::<u16>()
        .map_err(|_| Error::msg("PIN must be exactly 4 digits (0000-9999)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_has_requested_length_and_charset() {
        let token = generate_token(24);
        assert_eq!(token.len(), 24);
        assert!(token.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn tokens_are_not_identical() {
        assert_ne!(generate_token(32), generate_token(32));
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_reader_matches_buffer_version() {
        let data = b"lanbeam streaming hash";
        let from_reader = sha256_reader(&data[..]).expect("hashing should succeed");
        assert_eq!(from_reader, sha256_hex(data));
    }

    #[test]
    fn pin_parsing_validates_input() {
        assert_eq!(parse_pin("0421").expect("valid pin"), 421);
        assert!(parse_pin("999").is_err());
        assert!(parse_pin("12a4").is_err());
    }
}
