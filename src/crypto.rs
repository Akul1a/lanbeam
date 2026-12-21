//! Token generation.
//!
//! The download URL carries a random URL-safe token, so only a device that
//! scanned the QR code (or received the link) can fetch the payload.

use rand::Rng;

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
}
