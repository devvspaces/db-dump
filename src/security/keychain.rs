use anyhow::{Context, Result};
use base64::{engine::general_purpose, Engine as _};
use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

const SERVICE_NAME: &str = "pg-backup-manager";
const ACCOUNT_NAME: &str = "encryption-key";

/// Retrieves the encryption key from macOS Keychain
/// If not found, generates a new key and stores it
pub fn get_encryption_key() -> Result<[u8; 32]> {
    match get_generic_password(SERVICE_NAME, ACCOUNT_NAME) {
        Ok(key_data) => {
            // Key exists, decode and return
            if key_data.len() == 32 {
                let mut key = [0u8; 32];
                key.copy_from_slice(&key_data);
                Ok(key)
            } else {
                anyhow::bail!("Invalid key size in keychain: expected 32 bytes, got {}", key_data.len())
            }
        }
        Err(_) => {
            // Key doesn't exist, generate and store a new one
            let key = super::encryption::generate_key();
            store_encryption_key(&key)?;
            Ok(key)
        }
    }
}

/// Stores the encryption key in macOS Keychain
pub fn store_encryption_key(key: &[u8; 32]) -> Result<()> {
    set_generic_password(SERVICE_NAME, ACCOUNT_NAME, key)
        .context("Failed to store encryption key in Keychain")?;
    Ok(())
}

/// Deletes the encryption key from macOS Keychain
/// WARNING: This will make all encrypted passwords unrecoverable
#[allow(dead_code)]
pub fn delete_encryption_key() -> Result<()> {
    delete_generic_password(SERVICE_NAME, ACCOUNT_NAME)
        .context("Failed to delete encryption key from Keychain")?;
    Ok(())
}

/// Gets the encryption key as base64 string (for debugging/export)
#[allow(dead_code)]
pub fn export_key() -> Result<String> {
    let key = get_encryption_key()?;
    Ok(general_purpose::STANDARD.encode(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_persistence() {
        // Get or create key
        let key1 = get_encryption_key().unwrap();

        // Get key again - should be the same
        let key2 = get_encryption_key().unwrap();

        assert_eq!(key1, key2);
    }
}
