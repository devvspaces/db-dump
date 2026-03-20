use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use anyhow::{Context, Result};
use base64::{engine::general_purpose, Engine as _};
use rand::RngCore;

const NONCE_SIZE: usize = 12; // 96 bits for GCM

/// Encrypts a password using AES-256-GCM
/// Returns base64-encoded string: nonce||ciphertext
pub fn encrypt_password(plaintext: &str, key: &[u8; 32]) -> Result<String> {
    let cipher = Aes256Gcm::new(key.into());

    // Generate random nonce
    let mut nonce_bytes = [0u8; NONCE_SIZE];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    // Encrypt
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| anyhow::anyhow!("Encryption failed: {:?}", e))?;

    // Combine nonce + ciphertext
    let mut combined = nonce_bytes.to_vec();
    combined.extend_from_slice(&ciphertext);

    // Base64 encode
    Ok(general_purpose::STANDARD.encode(combined))
}

/// Decrypts a password using AES-256-GCM
/// Expects base64-encoded string: nonce||ciphertext
pub fn decrypt_password(encrypted: &str, key: &[u8; 32]) -> Result<String> {
    let cipher = Aes256Gcm::new(key.into());

    // Base64 decode
    let combined = general_purpose::STANDARD
        .decode(encrypted)
        .context("Failed to decode base64")?;

    if combined.len() < NONCE_SIZE {
        anyhow::bail!("Invalid encrypted data: too short");
    }

    // Split nonce and ciphertext
    let (nonce_bytes, ciphertext) = combined.split_at(NONCE_SIZE);
    let nonce = Nonce::from_slice(nonce_bytes);

    // Decrypt
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| anyhow::anyhow!("Decryption failed: {:?}", e))?;

    String::from_utf8(plaintext).context("Invalid UTF-8 in decrypted data")
}

/// Generates a new 256-bit encryption key
pub fn generate_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let key = generate_key();
        let password = "my_super_secret_password";

        let encrypted = encrypt_password(password, &key).unwrap();
        let decrypted = decrypt_password(&encrypted, &key).unwrap();

        assert_eq!(password, decrypted);
    }

    #[test]
    fn test_different_nonces() {
        let key = generate_key();
        let password = "test_password";

        let encrypted1 = encrypt_password(password, &key).unwrap();
        let encrypted2 = encrypt_password(password, &key).unwrap();

        // Same plaintext should produce different ciphertexts due to random nonces
        assert_ne!(encrypted1, encrypted2);

        // But both should decrypt to the same value
        assert_eq!(
            decrypt_password(&encrypted1, &key).unwrap(),
            decrypt_password(&encrypted2, &key).unwrap()
        );
    }
}
