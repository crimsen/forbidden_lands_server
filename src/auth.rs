//! Secret-Erzeugung und -Hashing.
//!
//! Bewusst kein langsames Passwort-Hashing: Das Secret ist ein 244-Bit-Zufallswert
//! und nicht erratbar, daher genügt SHA-256 als Lookup-Schlüssel.

use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Erzeugt ein neues, zufälliges Secret (64 Hex-Zeichen).
pub fn new_secret() -> String {
    let a = Uuid::new_v4().simple().to_string();
    let b = Uuid::new_v4().simple().to_string();
    format!("{a}{b}")
}

/// SHA-256-Hash eines Secrets als Hex-String (64 Zeichen).
pub fn hash_secret(secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(secret.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_is_long_unique_and_hex() {
        let first = new_secret();
        let second = new_secret();
        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn hash_is_stable_and_distinguishes_inputs() {
        let hash = hash_secret("geheim");
        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hash_secret("geheim"));
        assert_ne!(hash, hash_secret("anderes"));
    }
}
