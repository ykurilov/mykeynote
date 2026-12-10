//! Пароль на файл: содержимое .mykey шифруется целиком.
//!
//! ```text
//! mimetype         application/x-mykeynote (первым, без сжатия)
//! encryption.json  схема, параметры Argon2id, соль, nonce, проверка ключа, подсказка
//! payload.bin      XChaCha20-Poly1305(обычный .mykey целиком), AAD = байты encryption.json
//! ```
//!
//! Ключ — 64 байта Argon2id из пароля и соли: первые 32 шифруют, по вторым 32
//! считается `keyCheck`. Так неверный пароль отличается от порчи файла.
//! Подсказка лежит открыто (её показывают до ввода пароля), но подделать её
//! нельзя: заголовок входит в AAD.
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::FormatError;

pub(crate) const HEADER_ENTRY: &str = "encryption.json";
pub(crate) const PAYLOAD_ENTRY: &str = "payload.bin";
const HEADER_FORMAT: &str = "mykeynote-encrypted";
const SCHEME: u32 = 1;
const CIPHER: &str = "xchacha20poly1305";
const KDF: &str = "argon2id";

/// Параметры Argon2id для новых файлов (≈0,3 с на M1).
const MEMORY_KIB: u32 = 64 * 1024;
const ITERATIONS: u32 = 3;
const PARALLELISM: u32 = 1;
/// Предел для чужих файлов: не дать заголовку съесть всю память.
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_ITERATIONS: u32 = 64;

/// Пароль документа. Живёт только в памяти: в файл пишется соль и проверка ключа.
#[derive(Clone)]
pub struct Protection {
    password: Zeroizing<String>,
    /// Подсказка к паролю, видна до ввода пароля.
    pub hint: Option<String>,
    /// Имя записи в связке ключей. Не меняется при смене пароля.
    pub keychain_id: String,
}

impl Protection {
    pub fn new(password: &str, hint: Option<String>) -> Result<Self, FormatError> {
        Self::build(password, hint, nanoid::nanoid!(16))
    }

    /// Новый пароль и подсказка для того же документа.
    pub fn with_password(&self, password: &str, hint: Option<String>) -> Result<Self, FormatError> {
        Self::build(password, hint, self.keychain_id.clone())
    }

    fn build(password: &str, hint: Option<String>, keychain_id: String) -> Result<Self, FormatError> {
        if password.is_empty() {
            return Err(FormatError::EmptyPassword);
        }
        let hint = hint.map(|h| h.trim().to_string()).filter(|h| !h.is_empty());
        Ok(Self { password: Zeroizing::new(password.to_string()), hint, keychain_id })
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn matches(&self, password: &str) -> bool {
        self.password.as_bytes() == password.as_bytes()
    }
}

impl std::fmt::Debug for Protection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Protection").field("password", &"***").field("hint", &self.hint).field("keychain_id", &self.keychain_id).finish()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Header {
    format: String,
    scheme: u32,
    generator: String,
    kdf: KdfParams,
    cipher: String,
    nonce: String,
    key_check: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub keychain_id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KdfParams {
    algorithm: String,
    version: u32,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    salt: String,
}

/// Зашифровать готовый обычный .mykey. Возвращает (заголовок, шифротекст).
pub(crate) fn seal(plain: &[u8], protection: &Protection) -> Result<(Vec<u8>, Vec<u8>), FormatError> {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let kdf = KdfParams { algorithm: KDF.into(), version: 0x13, memory_kib: MEMORY_KIB, iterations: ITERATIONS, parallelism: PARALLELISM, salt: B64.encode(salt) };
    let keys = derive(protection.password(), &salt, &kdf)?;
    let header = Header {
        format: HEADER_FORMAT.into(),
        scheme: SCHEME,
        generator: format!("MyKeynote {}", env!("CARGO_PKG_VERSION")),
        kdf,
        cipher: CIPHER.into(),
        nonce: B64.encode(nonce),
        key_check: B64.encode(key_check(&keys)),
        hint: protection.hint.clone(),
        keychain_id: protection.keychain_id.clone(),
    };
    let header_bytes = serde_json::to_vec_pretty(&header)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&keys[..32]).expect("ключ 32 байта");
    let sealed = cipher
        .encrypt(&nonce, Payload { msg: plain, aad: &header_bytes })
        .map_err(|_| FormatError::Corrupted("не удалось зашифровать".into()))?;
    Ok((header_bytes, sealed))
}

pub(crate) fn parse_header(bytes: &[u8]) -> Result<Header, FormatError> {
    let header: Header = serde_json::from_slice(bytes).map_err(|e| FormatError::Corrupted(format!("заголовок шифрования: {e}")))?;
    if header.format != HEADER_FORMAT {
        return Err(FormatError::NotAPresentation(format!("формат {}", header.format)));
    }
    if header.scheme > SCHEME {
        return Err(FormatError::NewerVersion { found: header.scheme, supported: SCHEME });
    }
    if header.cipher != CIPHER || header.kdf.algorithm != KDF || header.kdf.version != 0x13 {
        return Err(FormatError::Corrupted("неизвестный способ шифрования".into()));
    }
    Ok(header)
}

/// Расшифровать: (обычный .mykey, защита с введённым паролем).
pub(crate) fn open(header_bytes: &[u8], sealed: &[u8], password: &str) -> Result<(Zeroizing<Vec<u8>>, Protection), FormatError> {
    let header = parse_header(header_bytes)?;
    let k = &header.kdf;
    if k.memory_kib > MAX_MEMORY_KIB || k.iterations > MAX_ITERATIONS || k.parallelism == 0 || k.parallelism > 16 {
        return Err(FormatError::Corrupted("недопустимые параметры ключа".into()));
    }
    let salt = B64.decode(&k.salt).map_err(|_| FormatError::Corrupted("соль".into()))?;
    let nonce = B64.decode(&header.nonce).map_err(|_| FormatError::Corrupted("nonce".into()))?;
    let check = B64.decode(&header.key_check).map_err(|_| FormatError::Corrupted("проверка ключа".into()))?;
    if nonce.len() != 24 {
        return Err(FormatError::Corrupted("nonce".into()));
    }
    let keys = derive(password, &salt, k)?;
    if key_check(&keys).as_slice() != check.as_slice() {
        return Err(FormatError::WrongPassword { hint: header.hint });
    }
    let cipher = XChaCha20Poly1305::new_from_slice(&keys[..32]).expect("ключ 32 байта");
    let plain = cipher
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: sealed, aad: header_bytes })
        .map_err(|_| FormatError::Corrupted("содержимое повреждено или подменено".into()))?;
    let protection = Protection::build(password, header.hint, header.keychain_id)?;
    Ok((Zeroizing::new(plain), protection))
}

fn derive(password: &str, salt: &[u8], k: &KdfParams) -> Result<Zeroizing<[u8; 64]>, FormatError> {
    let params = Params::new(k.memory_kib, k.iterations, k.parallelism, Some(64)).map_err(|e| FormatError::Corrupted(format!("параметры ключа: {e}")))?;
    let mut out = Zeroizing::new([0u8; 64]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| FormatError::Corrupted(format!("ключ: {e}")))?;
    Ok(out)
}

fn key_check(keys: &[u8; 64]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"mykeynote key check v1");
    h.update(&keys[32..]);
    h.finalize().into()
}
