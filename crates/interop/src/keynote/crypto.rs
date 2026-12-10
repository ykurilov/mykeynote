//! Расшифровка защищённых паролем документов Apple Keynote (`.key`, iWork ’13+).
//!
//! Устройство формата (сверено по `obriensp/iWorkFileFormat` и живому файлу Keynote 14.5):
//! * Подсказка пароля лежит в файле `*.iwph` (обычно `Metadata/Properties.plist` или `.iwph` в ZIP/пакете).
//! * Проверяющий заголовок лежит в `*.iwpv2` (104 байта, little-endian):
//!   `version: u16 (2)`, `format: u16 (1)`, `iterations: u32`, `salt: [u8; 16]`,
//!   `iv: [u8; 16]`, `data: [u8; 64]`.
//! * Ключ AES-128: `PBKDF2-HMAC-SHA1(password_utf8, salt, iterations, 16)`.
//! * Проверка пароля: `AES-128-CBC(key, iv, без набивки)` расшифровывает `data[64]`;
//!   пароль верен, если `SHA256(decrypted[0..32]) == decrypted[32..64]`.
//! * Зашифрованные файлы (`Index.zip`, `Index/*.iwa`, `Data/*`):
//!   `iv[16] || AES-128-CBC-PKCS7(key, iv, random_prefix[16] || plaintext) || mac[20]`.
//!   Первые 16 байт расшифрованного потока — случайная затравка и отбрасываются.
//!   **Ограничение**: хвостовой 20-байтный MAC потока при чтении не проверяется —
//!   подлинность пароля подтверждается по `SHA-256` внутри `.iwpv2`, а целостность
//!   содержимого проверяется набивкой PKCS#7 и разбором Snappy / ZIP / Protobuf.

#[cfg(any(test, feature = "test-support"))]
use aes::cipher::BlockCipherEncrypt;
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use aes::Aes128;
use pbkdf2::pbkdf2_hmac;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::InteropError;

/// Размер структуры `IWPasswordVerifierData` (`.iwpv2`).
pub(crate) const VERIFIER_LEN: usize = 104;

/// Защита от DoS завышенным числом итераций PBKDF2 в злонамеренном файле.
const MAX_PBKDF2_ITERATIONS: u32 = 2_000_000;

/// Максимальная длина подсказки пароля из чужого `.key` (в символах).
const MAX_HINT_CHARS: usize = 100;

/// Разобранный заголовок `.iwpv2` (iWork ’13+).
#[derive(Clone, Debug)]
pub(crate) struct PasswordVerifier {
    pub iterations: u32,
    pub salt: [u8; 16],
    pub iv: [u8; 16],
    pub data: [u8; 64],
}

impl PasswordVerifier {
    pub fn parse(bytes: &[u8]) -> Result<Self, InteropError> {
        if bytes.len() != VERIFIER_LEN {
            return Err(InteropError::BadFile(format!(
                "неверный размер заголовка пароля Keynote: {} байт (ожидалось {VERIFIER_LEN})",
                bytes.len()
            )));
        }
        let version = u16::from_le_bytes([bytes[0], bytes[1]]);
        let format = u16::from_le_bytes([bytes[2], bytes[3]]);
        let iterations = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if version != 2 || format != 1 {
            return Err(InteropError::BadFile(format!(
                "неподдерживаемая версия шифрования Keynote (version={version}, format={format})"
            )));
        }
        if iterations == 0 || iterations > MAX_PBKDF2_ITERATIONS {
            return Err(InteropError::BadFile(format!(
                "некорректное число итераций ключа Keynote: {iterations}"
            )));
        }
        let mut salt = [0u8; 16];
        let mut iv = [0u8; 16];
        let mut data = [0u8; 64];
        salt.copy_from_slice(&bytes[8..24]);
        iv.copy_from_slice(&bytes[24..40]);
        data.copy_from_slice(&bytes[40..104]);
        Ok(Self { iterations, salt, iv, data })
    }

    /// Вывести 16-байтный ключ AES-128 (с автоматическим затиранием при сбросе)
    /// и проверить его по `SHA-256` внутри `data[64]`.
    pub fn derive_and_verify(&self, password: &str) -> Option<Zeroizing<[u8; 16]>> {
        if password.is_empty() {
            return None;
        }
        let key = pbkdf2_hmac_sha1_16(password.as_bytes(), &self.salt, self.iterations);
        let decrypted = Zeroizing::new(aes128_cbc_decrypt_raw(&key, &self.iv, &self.data)?);
        let digest = Sha256::digest(&decrypted[..32]);
        if constant_time_eq(&digest, &decrypted[32..64]) {
            Some(key)
        } else {
            None
        }
    }

    /// Стабильный идентификатор записи в связке ключей macOS по 16-байтной соли `.iwpv2`.
    pub fn keychain_id(&self) -> String {
        let mut out = String::with_capacity(4 + 32);
        out.push_str("key-");
        for b in self.salt {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "{b:02x}");
        }
        out
    }
}

/// Расшифровать поток iWork (`Index.zip`, `*.iwa`, `Data/*`) ключом AES-128.
///
/// Формат v2 (`NSData+IWCrypto.m`): `iv[16] || ciphertext (кратно 16, PKCS#7) || mac[20]`.
/// Первые 16 байт расшифрованного текста — случайный префикс, отбрасывается.
/// Хвостовой 20-байтный MAC не проверяется (целостность проверяется PKCS#7 и парсерами).
pub(crate) fn decrypt_iwork_stream(bytes: &[u8], key: &[u8; 16]) -> Result<Vec<u8>, InteropError> {
    if bytes.len() < 16 + 16 + 20 {
        return Err(InteropError::BadFile("зашифрованный поток Keynote слишком короткий".into()));
    }
    let iv: [u8; 16] = bytes[..16].try_into().unwrap();
    let ciphertext = &bytes[16..bytes.len() - 20];
    if ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
        return Err(InteropError::BadFile(
            "повреждённый зашифрованный поток Keynote (длина не кратна 16)".into(),
        ));
    }
    let mut plain = aes128_cbc_decrypt_raw(key, &iv, ciphertext)
        .ok_or_else(|| InteropError::BadFile("не удалось расшифровать поток Keynote".into()))?;
    let pad = *plain.last().unwrap() as usize;
    if pad == 0 || pad > 16 || pad > plain.len() || !plain[plain.len() - pad..].iter().all(|&b| b as usize == pad) {
        return Err(InteropError::BadFile("повреждённая набивка PKCS#7 в зашифрованном потоке Keynote".into()));
    }
    plain.truncate(plain.len() - pad);
    if plain.len() < 16 {
        return Err(InteropError::BadFile("обрезанный расшифрованный поток Keynote".into()));
    }
    Ok(plain.split_off(16))
}

/// Прочитать и нормализовать подсказку пароля из сырых байтов `.iwph`:
/// убирает управляющие символы/переносы строк и обрезает до `MAX_HINT_CHARS` (100 символов).
pub(crate) fn parse_hint(bytes: &[u8]) -> Option<String> {
    let raw = std::str::from_utf8(bytes).ok()?.trim_end_matches('\0');
    let mut clean = String::with_capacity(raw.len().min(MAX_HINT_CHARS * 4));
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space {
                clean.push(' ');
                prev_space = true;
            }
        } else {
            clean.push(ch);
            prev_space = false;
        }
    }
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.chars();
    let taken: String = chars.by_ref().take(MAX_HINT_CHARS).collect();
    if chars.next().is_some() {
        Some(format!("{taken}…"))
    } else {
        Some(taken)
    }
}

fn aes128_cbc_decrypt_raw(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let cipher = Aes128::new(key.into());
    let mut out = Vec::with_capacity(data.len());
    let mut prev = *iv;
    for chunk in data.chunks_exact(16) {
        let mut block = [0u8; 16];
        block.copy_from_slice(chunk);
        let mut ga = block.into();
        cipher.decrypt_block(&mut ga);
        let dec: [u8; 16] = ga.into();
        for i in 0..16 {
            out.push(dec[i] ^ prev[i]);
        }
        prev.copy_from_slice(chunk);
    }
    Some(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// PBKDF2-HMAC-SHA1 (RFC 2898), первые 16 байт для ключа AES-128 (RustCrypto `pbkdf2` + `sha1`).
pub(crate) fn pbkdf2_hmac_sha1_16(password: &[u8], salt: &[u8], iterations: u32) -> Zeroizing<[u8; 16]> {
    let mut out = Zeroizing::new([0u8; 16]);
    pbkdf2_hmac::<Sha1>(password, salt, iterations, &mut *out);
    out
}

#[cfg(any(test, feature = "test-support"))]
fn aes128_cbc_encrypt_raw(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Vec<u8> {
    assert!(data.len() % 16 == 0);
    let cipher = Aes128::new(key.into());
    let mut out = Vec::with_capacity(data.len());
    let mut prev = *iv;
    for chunk in data.chunks_exact(16) {
        let mut block = [0u8; 16];
        for i in 0..16 {
            block[i] = chunk[i] ^ prev[i];
        }
        let mut ga = block.into();
        cipher.encrypt_block(&mut ga);
        let enc: [u8; 16] = ga.into();
        out.extend_from_slice(&enc);
        prev = enc;
    }
    out
}

/// Зашифровать поток iWork в формате v2 (только для тестов).
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn encrypt_iwork_stream_for_test(plain: &[u8], key: &[u8; 16], iv: &[u8; 16], prefix: &[u8; 16]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(16 + plain.len() + 16);
    buf.extend_from_slice(prefix);
    buf.extend_from_slice(plain);
    let pad = 16 - (buf.len() % 16);
    buf.resize(buf.len() + pad, pad as u8);
    let ct = aes128_cbc_encrypt_raw(key, iv, &buf);
    let mut out = Vec::with_capacity(16 + ct.len() + 20);
    out.extend_from_slice(iv);
    out.extend_from_slice(&ct);
    out.extend_from_slice(&[0u8; 20]);
    out
}

/// Собрать валидный `.iwpv2` (104 байта) для тестов.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn build_verifier_for_test(
    password: &str,
    iterations: u32,
    salt: &[u8; 16],
    iv: &[u8; 16],
    seed: &[u8; 32],
) -> Vec<u8> {
    let key = pbkdf2_hmac_sha1_16(password.as_bytes(), salt, iterations);
    let digest = Sha256::digest(seed);
    let mut plain = [0u8; 64];
    plain[..32].copy_from_slice(seed);
    plain[32..64].copy_from_slice(&digest);
    let enc = aes128_cbc_encrypt_raw(&key, iv, &plain);
    let mut out = Vec::with_capacity(VERIFIER_LEN);
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&iterations.to_le_bytes());
    out.extend_from_slice(salt);
    out.extend_from_slice(iv);
    out.extend_from_slice(&enc);
    out
}

/// Зашифровать все `.iwa`, `Index.zip` и `Data/*` внутри обычного `.key` ZIP в формат Keynote 14.5
/// (`.iwpv2` + `.iwph`) для интеграционных тестов `mk-interop` и `mk-agent`.
#[cfg(any(test, feature = "test-support"))]
pub fn encrypt_keynote_zip_for_test(
    plain_key_zip: &[u8],
    password: &str,
    hint: Option<&str>,
    iv_first_byte: u8,
) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipArchive, ZipWriter};

    let salt = [0x11u8; 16];
    let v_iv = [0x22u8; 16];
    let seed = [0x33u8; 32];
    let iters = 1000u32;
    let verifier = build_verifier_for_test(password, iters, &salt, &v_iv, &seed);
    let key = pbkdf2_hmac_sha1_16(password.as_bytes(), &salt, iters);
    let mut stream_iv = [0x44u8; 16];
    stream_iv[0] = iv_first_byte;
    let prefix = [0x55u8; 16];

    let mut zin = ZipArchive::new(Cursor::new(plain_key_zip)).expect("valid plain zip");
    let mut out = Cursor::new(Vec::new());
    {
        let mut zout = ZipWriter::new(&mut out);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for i in 0..zin.len() {
            let mut e = zin.by_index(i).unwrap();
            if e.is_dir() {
                continue;
            }
            let name = e.name().unwrap().into_owned();
            let mut data = Vec::new();
            e.read_to_end(&mut data).unwrap();
            let lower = name.to_ascii_lowercase();
            let written = if lower.ends_with(".iwa") || lower == "index.zip" || lower.starts_with("data/") {
                encrypt_iwork_stream_for_test(&data, &key, &stream_iv, &prefix)
            } else {
                data
            };
            zout.start_file(&name, opts).unwrap();
            zout.write_all(&written).unwrap();
        }
        zout.start_file(".iwpv2", opts).unwrap();
        zout.write_all(&verifier).unwrap();
        if let Some(h) = hint {
            zout.start_file(".iwph", opts).unwrap();
            zout.write_all(h.as_bytes()).unwrap();
        }
        zout.finish().unwrap();
    }
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_sha1_matches_rfc6070_vectors() {
        // RFC 6070: P="password", S="salt", c=1 → 0c60c80f961f0e71f3a9b524af601206...
        let k1 = pbkdf2_hmac_sha1_16(b"password", b"salt", 1);
        assert_eq!(*k1, [0x0c, 0x60, 0xc8, 0x0f, 0x96, 0x1f, 0x0e, 0x71, 0xf3, 0xa9, 0xb5, 0x24, 0xaf, 0x60, 0x12, 0x06]);
        // RFC 6070: P="password", S="salt", c=4096 → 4b007901b765489abead49d926f721d0...
        let k4096 = pbkdf2_hmac_sha1_16(b"password", b"salt", 4096);
        assert_eq!(*k4096, [0x4b, 0x00, 0x79, 0x01, 0xb7, 0x65, 0x48, 0x9a, 0xbe, 0xad, 0x49, 0xd9, 0x26, 0xf7, 0x21, 0xd0]);
    }

    #[test]
    fn verifier_and_stream_roundtrip() {
        let salt = [0x11u8; 16];
        let iv = [0x22u8; 16];
        let seed = [0x33u8; 32];
        let v_bytes = build_verifier_for_test("test123", 1000, &salt, &iv, &seed);
        let verifier = PasswordVerifier::parse(&v_bytes).unwrap();
        assert!(verifier.derive_and_verify("wrong").is_none());
        let key = verifier.derive_and_verify("test123").expect("верный пароль должен пройти проверку");

        let payload = b"PK\x03\x04hello keynote encrypted stream!";
        let ct = encrypt_iwork_stream_for_test(payload, &key, &[0x44u8; 16], &[0x55u8; 16]);
        let pt = decrypt_iwork_stream(&ct, &key).unwrap();
        assert_eq!(pt, payload);
    }

    #[test]
    fn parse_hint_sanitizes_and_truncates() {
        assert_eq!(parse_hint(b"  \n\t\0"), None);
        assert_eq!(parse_hint("строка 1\nстрока\t2\0".as_bytes()).as_deref(), Some("строка 1 строка 2"));
        let long_500 = (0..50).map(|i| format!("фрагмент{i:02}\r\n")).collect::<String>();
        assert!(long_500.chars().count() >= 500);
        let parsed = parse_hint(long_500.as_bytes()).unwrap();
        assert_eq!(parsed.chars().count(), MAX_HINT_CHARS + 1);
        assert!(parsed.ends_with('…'));
        assert!(!parsed.contains('\n') && !parsed.contains('\r'));
    }
}
