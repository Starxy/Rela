use crate::protocol::{AppError, Result, STORAGE, UNREADABLE};
use keyring::{Entry, Error};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use std::{fs, os::unix::fs::OpenOptionsExt};
use zeroize::Zeroizing;

const VAULT: AppError = AppError::new(
    "keyring_unavailable",
    "无法访问系统密钥库，请先登录桌面并解锁密钥库。",
);
const HEADER: &[u8] = b"Rela-key-v1\0";

fn key(create: bool) -> Result<LessSafeKey> {
    let entry = Entry::new("com.starxy.rela", "credential-wrapping-key").map_err(|_| VAULT)?;
    // Serialize first-use key creation across running instances and installations.
    let dir = dirs::data_local_dir()
        .ok_or(STORAGE)?
        .join("com.starxy.rela");
    fs::create_dir_all(&dir).map_err(|_| STORAGE)?;
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("keyring.lock"))
        .map_err(|_| STORAGE)?;
    lock.lock().map_err(|_| STORAGE)?;
    let existing = match entry.get_secret() {
        Ok(bytes) => Some(Zeroizing::new(bytes)),
        Err(Error::NoEntry) => None,
        Err(_) => return Err(VAULT),
    };
    let bytes = match existing {
        Some(bytes) if bytes.len() == 32 => bytes,
        _ if create => {
            let mut fresh = Zeroizing::new(vec![0; 32]);
            SystemRandom::new().fill(&mut fresh).map_err(|_| VAULT)?;
            entry.set_secret(&fresh).map_err(|_| VAULT)?;
            fresh
        }
        _ => return Err(UNREADABLE),
    };
    Ok(LessSafeKey::new(
        UnboundKey::new(&AES_256_GCM, &bytes).map_err(|_| VAULT)?,
    ))
}

pub fn protect(plain: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0; 12];
    SystemRandom::new().fill(&mut nonce).map_err(|_| VAULT)?;
    let mut cipher = Zeroizing::new(plain.to_vec());
    key(true)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(HEADER),
            &mut *cipher,
        )
        .map_err(|_| VAULT)?;
    Ok([HEADER, &nonce, &cipher].concat())
}

pub fn unprotect(blob: &[u8]) -> Result<Vec<u8>> {
    let data = blob.strip_prefix(HEADER).ok_or(UNREADABLE)?;
    let (nonce, cipher) = data.split_at_checked(12).ok_or(UNREADABLE)?;
    let mut buffer = Zeroizing::new(cipher.to_vec());
    let plain = key(false)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| UNREADABLE)?,
            Aad::from(HEADER),
            &mut buffer,
        )
        .map_err(|_| UNREADABLE)?;
    Ok(plain.to_vec())
}
