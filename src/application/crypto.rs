//! Passphrase encryption for locked notes — `age` (scrypt + XChaCha20-Poly1305).
//!
//! Locked files keep the `.md` extension and look like:
//! ```text
//! CLI-NOTES-LOCKED:v1
//! <base64 age ciphertext>
//! ```

use std::io::{Read, Write};

use crate::domain::{is_locked_content, LOCK_MARKER};
use base64::Engine;

/// Errors are plain strings — the CLI prints them as usage errors.
pub type CryptResult<T> = Result<T, String>;

fn b64() -> base64::engine::general_purpose::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

/// Encrypt `plain` with `passphrase` → locked-file bytes (marker + base64).
pub fn lock_bytes(plain: &[u8], passphrase: &str) -> CryptResult<Vec<u8>> {
    let encryptor =
        age::Encryptor::with_user_passphrase(passphrase.to_string().into());
    let mut encrypted = vec![];
    let mut w = encryptor
        .wrap_output(&mut encrypted)
        .map_err(|e| format!("encrypt failed: {e}"))?;
    w.write_all(plain)
        .map_err(|e| format!("encrypt failed: {e}"))?;
    w.finish()
        .map_err(|e| format!("encrypt failed: {e}"))?;

    let body = b64().encode(&encrypted);
    Ok(format!("{LOCK_MARKER}\n{body}\n").into_bytes())
}

/// Decrypt locked-file `data` (marker + base64 payload) with `passphrase`.
pub fn unlock_bytes(data: &[u8], passphrase: &str) -> CryptResult<Vec<u8>> {
    let text = String::from_utf8(data.to_vec()).map_err(|_| "not utf-8".to_string())?;
    if !is_locked_content(&text) {
        return Err("note is not locked".into());
    }
    let body = text
        .lines()
        .skip(1)
        .collect::<Vec<_>>()
        .join("");
    let encrypted = b64()
        .decode(body.trim())
        .map_err(|_| "corrupt locked note (bad base64)".to_string())?;

    let decryptor = age::Decryptor::new(&encrypted[..])
        .map_err(|_| "corrupt locked note".to_string())?;
    let age::Decryptor::Passphrase(d) = decryptor else {
        return Err("locked note uses an unknown key type".into());
    };
    let secret: age::secrecy::SecretString = passphrase.to_string().into();
    let mut reader = d
        .decrypt(&secret, None)
        .map_err(|_| "wrong passphrase or corrupt note".to_string())?;
    let mut plain = vec![];
    reader
        .read_to_end(&mut plain)
        .map_err(|e| format!("decrypt failed: {e}"))?;
    Ok(plain)
}
