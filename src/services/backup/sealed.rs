//! A backup behind a password. The key is made from the password with many rounds, so guessing
//! is slow, and a changed or cut file is not opened at all.

use std::num::NonZeroU32;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const FORMAT: &str = "aureo-sealed";
const VERSION: u32 = 1;
const SALT: usize = 16;
const ROUNDS: u32 = 600_000;
/// A file may ask for so many at most, or it could keep the phone busy for hours.
const MOST_ROUNDS: u32 = 5_000_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SealError {
    #[error("the password is wrong or the file is damaged")]
    Closed,
    #[error("the backup could not be locked")]
    Failed,
}

#[derive(Serialize, Deserialize)]
struct Sealed {
    format: String,
    version: u32,
    rounds: u32,
    salt: String,
    nonce: String,
    body: String,
}

fn key(password: &str, salt: &[u8], rounds: u32) -> Option<LessSafeKey> {
    let mut bytes = [0u8; 32];
    let rounds = NonZeroU32::new(rounds)?;
    let how = pbkdf2::PBKDF2_HMAC_SHA256;
    pbkdf2::derive(how, rounds, salt, password.as_bytes(), &mut bytes);
    Some(LessSafeKey::new(
        UnboundKey::new(&CHACHA20_POLY1305, &bytes).ok()?,
    ))
}

/// Whether `text` is such a file.
pub fn is_sealed(text: &str) -> bool {
    serde_json::from_str::<Sealed>(text).is_ok_and(|s| s.format == FORMAT)
}

pub fn seal(text: &str, password: &str) -> Result<String, SealError> {
    seal_with(text, password, ROUNDS)
}

fn seal_with(text: &str, password: &str, rounds: u32) -> Result<String, SealError> {
    let chance = SystemRandom::new();
    let (mut salt, mut nonce) = ([0u8; SALT], [0u8; NONCE_LEN]);
    chance.fill(&mut salt).map_err(|_| SealError::Failed)?;
    chance.fill(&mut nonce).map_err(|_| SealError::Failed)?;
    let key = key(password, &salt, rounds).ok_or(SealError::Failed)?;
    let mut body = text.as_bytes().to_vec();
    let once = Nonce::assume_unique_for_key(nonce);
    key.seal_in_place_append_tag(once, Aad::from(FORMAT), &mut body)
        .map_err(|_| SealError::Failed)?;
    let sealed = Sealed {
        format: FORMAT.into(),
        version: VERSION,
        rounds,
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce),
        body: STANDARD.encode(body),
    };
    serde_json::to_string(&sealed).map_err(|_| SealError::Failed)
}

pub fn open(text: &str, password: &str) -> Result<String, SealError> {
    let s: Sealed = serde_json::from_str(text).map_err(|_| SealError::Closed)?;
    if s.format != FORMAT || s.version > VERSION || s.rounds > MOST_ROUNDS {
        return Err(SealError::Closed);
    }
    let read = |t: &str| STANDARD.decode(t).map_err(|_| SealError::Closed);
    let (salt, nonce, mut body) = (read(&s.salt)?, read(&s.nonce)?, read(&s.body)?);
    let nonce = Nonce::try_assume_unique_for_key(&nonce).map_err(|_| SealError::Closed)?;
    let key = key(password, &salt, s.rounds).ok_or(SealError::Closed)?;
    let plain = key
        .open_in_place(nonce, Aad::from(FORMAT), &mut body)
        .map_err(|_| SealError::Closed)?;
    String::from_utf8(plain.to_vec()).map_err(|_| SealError::Closed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_opens_it() {
        let s = seal_with("{\"a\":\"नमस्ते\"}", "correct horse", 10).expect("sealed");
        assert!(is_sealed(&s) && !s.contains("नमस्ते"));
        assert_eq!(open(&s, "correct horse").as_deref(), Ok("{\"a\":\"नमस्ते\"}"));
        assert_eq!(open(&s, "wrong"), Err(SealError::Closed));
        let other = seal_with("{\"a\":\"नमस्ते\"}", "correct horse", 10).expect("sealed");
        assert_ne!(s, other, "each file has a salt of its own");
        let mut v: serde_json::Value = serde_json::from_str(&s).expect("json");
        v["body"] = "AAAA".into();
        assert_eq!(
            open(&v.to_string(), "correct horse"),
            Err(SealError::Closed)
        );
        assert!(!is_sealed("{\"format\":\"aureo-backup\"}"));
    }
}
