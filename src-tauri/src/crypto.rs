use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, Result};
use argon2::Argon2;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rand::RngCore;

const MAGIC_HEADER: &[u8; 4] = b"HCB1";

pub fn generate_salt_b64() -> String {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    B64.encode(salt)
}

pub fn generate_recovery_key() -> String {
    let mut key = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut key);
    let hex_str = hex::encode(key).to_uppercase();
    hex_str
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("-")
}

pub fn derive_key(passphrase: &str, salt_b64: &str) -> Result<[u8; 32]> {
    let salt = B64
        .decode(salt_b64)
        .map_err(|e| anyhow!("invalid salt base64: {}", e))?;
    let mut output_key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), &salt, &mut output_key)
        .map_err(|e| anyhow!("argon2 key derivation failed: {}", e))?;
    Ok(output_key)
}

pub fn encrypt_bytes(plaintext: &[u8], key: &[u8; 32]) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| anyhow!("cipher init: {}", e))?;
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| anyhow!("aes-gcm encrypt failed: {}", e))?;

    let mut out = Vec::with_capacity(4 + 12 + ciphertext.len());
    out.extend_from_slice(MAGIC_HEADER);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt_bytes(data: &[u8], key: &[u8; 32]) -> Result<Vec<u8>> {
    if data.len() < 16 || &data[..4] != MAGIC_HEADER {
        return Err(anyhow!("invalid encrypted blob header"));
    }
    let nonce = Nonce::from_slice(&data[4..16]);
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| anyhow!("cipher init: {}", e))?;
    let plaintext = cipher
        .decrypt(nonce, &data[16..])
        .map_err(|_| anyhow!("解密失败：恢复口令错误或数据块已损坏"))?;
    Ok(plaintext)
}

pub fn is_encrypted_blob(data: &[u8]) -> bool {
    data.len() >= 16 && &data[..4] == MAGIC_HEADER
}
