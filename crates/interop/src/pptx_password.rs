//! PowerPoint с паролем, как «Требовать пароль для открытия» при экспорте в Keynote:
//! готовый .pptx шифруется стандартным способом Office (MS-OFFCRYPTO, «Agile»:
//! AES-256, SHA-512, 100 000 повторов хэша). Файл становится составным
//! документом с потоками `EncryptionInfo` и `EncryptedPackage`; PowerPoint,
//! Keynote и LibreOffice спрашивают пароль при открытии.
use std::io::{Cursor, Write};

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes::Aes256;
use sha2::{Digest, Sha512};

use crate::InteropError;

const SPIN_COUNT: u32 = 100_000;
const SEGMENT: usize = 4096;
const BLOCK_VERIFIER_INPUT: [u8; 8] = [0xfe, 0xa7, 0xd2, 0x76, 0x3b, 0x4b, 0x9e, 0x79];
const BLOCK_VERIFIER_VALUE: [u8; 8] = [0xd7, 0xaa, 0x0f, 0x6d, 0x30, 0x61, 0x34, 0x4e];
const BLOCK_KEY_VALUE: [u8; 8] = [0x14, 0x6e, 0x0b, 0xe7, 0xab, 0xac, 0xd0, 0xd6];
const BLOCK_HMAC_KEY: [u8; 8] = [0x5f, 0xb2, 0xad, 0x01, 0x0c, 0xb9, 0xe1, 0xf6];
const BLOCK_HMAC_VALUE: [u8; 8] = [0xa0, 0x67, 0x7f, 0x02, 0xb2, 0x2c, 0x84, 0x33];

pub fn protect_pptx(pptx: &[u8], password: &str) -> Result<Vec<u8>, InteropError> {
    if password.is_empty() {
        return Err(InteropError::Write("пустой пароль для PowerPoint".into()));
    }
    let random = |n: usize| -> Result<Vec<u8>, InteropError> {
        let mut v = vec![0u8; n];
        getrandom::fill(&mut v).map_err(|e| InteropError::Write(format!("случайные данные: {e}")))?;
        Ok(v)
    };
    let key_salt = random(16)?;
    let password_salt = random(16)?;
    let mut secret = random(32)?;
    let verifier = random(16)?;
    let hmac_key = random(64)?;

    let package = encrypt_package(pptx, &secret, &key_salt);
    let hmac = hmac_sha512(&hmac_key, &package);
    let encrypted_hmac_key = cbc(&secret, &iv(&key_salt, &BLOCK_HMAC_KEY), &hmac_key);
    let encrypted_hmac_value = cbc(&secret, &iv(&key_salt, &BLOCK_HMAC_VALUE), &hmac);

    let base = password_hash(password, &password_salt);
    let key_for = |block: &[u8; 8]| -> Vec<u8> { Sha512::new().chain_update(&base).chain_update(block).finalize()[..32].to_vec() };
    let verifier_input = cbc(&key_for(&BLOCK_VERIFIER_INPUT), &password_salt, &verifier);
    let verifier_value = cbc(&key_for(&BLOCK_VERIFIER_VALUE), &password_salt, &Sha512::digest(&verifier));
    let key_value = cbc(&key_for(&BLOCK_KEY_VALUE), &password_salt, &secret);
    secret.fill(0);

    let b = base64_of;
    let xml = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            "<encryption xmlns=\"http://schemas.microsoft.com/office/2006/encryption\" ",
            "xmlns:p=\"http://schemas.microsoft.com/office/2006/keyEncryptor/password\" ",
            "xmlns:c=\"http://schemas.microsoft.com/office/2006/keyEncryptor/certificate\">",
            "<keyData saltSize=\"16\" blockSize=\"16\" keyBits=\"256\" hashSize=\"64\" cipherAlgorithm=\"AES\" ",
            "cipherChaining=\"ChainingModeCBC\" hashAlgorithm=\"SHA512\" saltValue=\"{}\"/>",
            "<dataIntegrity encryptedHmacKey=\"{}\" encryptedHmacValue=\"{}\"/>",
            "<keyEncryptors><keyEncryptor uri=\"http://schemas.microsoft.com/office/2006/keyEncryptor/password\">",
            "<p:encryptedKey spinCount=\"{}\" saltSize=\"16\" blockSize=\"16\" keyBits=\"256\" hashSize=\"64\" ",
            "cipherAlgorithm=\"AES\" cipherChaining=\"ChainingModeCBC\" hashAlgorithm=\"SHA512\" saltValue=\"{}\" ",
            "encryptedVerifierHashInput=\"{}\" encryptedVerifierHashValue=\"{}\" encryptedKeyValue=\"{}\"/>",
            "</keyEncryptor></keyEncryptors></encryption>"
        ),
        b(&key_salt),
        b(&encrypted_hmac_key),
        b(&encrypted_hmac_value),
        SPIN_COUNT,
        b(&password_salt),
        b(&verifier_input),
        b(&verifier_value),
        b(&key_value),
    );
    let mut info = vec![4, 0, 4, 0, 0x40, 0, 0, 0];
    info.extend_from_slice(xml.as_bytes());
    compound_file(&info, &package).map_err(|e| InteropError::Write(format!("запись PowerPoint с паролем: {e}")))
}

/// Хэш пароля: SHA-512 соли и пароля (UTF-16LE), затем 100 000 повторов с номером.
fn password_hash(password: &str, salt: &[u8]) -> Vec<u8> {
    let utf16: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut h = Sha512::new().chain_update(salt).chain_update(&utf16).finalize().to_vec();
    for i in 0..SPIN_COUNT {
        h = Sha512::new().chain_update(i.to_le_bytes()).chain_update(&h).finalize().to_vec();
    }
    h
}

/// Вектор инициализации: первые 16 байт SHA-512 соли и метки.
fn iv(salt: &[u8], block: &[u8]) -> Vec<u8> {
    Sha512::new().chain_update(salt).chain_update(block).finalize()[..16].to_vec()
}

/// Поток `EncryptedPackage`: длина исходного файла и куски по 4096 байт,
/// каждый со своим вектором (соль ключа и номер куска).
fn encrypt_package(pptx: &[u8], secret: &[u8], key_salt: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pptx.len() + 32);
    out.extend_from_slice(&(pptx.len() as u64).to_le_bytes());
    for (i, chunk) in pptx.chunks(SEGMENT).enumerate() {
        out.extend(cbc(secret, &iv(key_salt, &(i as u32).to_le_bytes()), chunk));
    }
    out
}

/// AES-256-CBC; хвост добивается нулями до 16 байт.
fn cbc(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new_from_slice(key).expect("ключ 32 байта");
    let mut prev = [0u8; 16];
    prev.copy_from_slice(&iv[..16]);
    let mut out = Vec::with_capacity(data.len().div_ceil(16) * 16);
    for chunk in data.chunks(16) {
        let mut block = aes::Block::default();
        block[..chunk.len()].copy_from_slice(chunk);
        for (b, p) in block.iter_mut().zip(prev) {
            *b ^= p;
        }
        cipher.encrypt_block(&mut block);
        prev.copy_from_slice(&block);
        out.extend_from_slice(&block);
    }
    out
}

fn hmac_sha512(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 128];
    k[..key.len()].copy_from_slice(key);
    let pad = |x: u8| k.iter().map(|b| b ^ x).collect::<Vec<u8>>();
    let inner = Sha512::new().chain_update(pad(0x36)).chain_update(data).finalize();
    Sha512::new().chain_update(pad(0x5c)).chain_update(inner).finalize().to_vec()
}

fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Строка с длиной в байтах впереди (UTF-16LE), выровненная до 4 байт.
fn lp_p4(s: &str) -> Vec<u8> {
    let utf16: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut v = (utf16.len() as u32).to_le_bytes().to_vec();
    v.extend(&utf16);
    while v.len() % 4 != 0 {
        v.push(0);
    }
    v
}

fn u32s(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Составной документ Office: зашифрованный пакет, сведения о шифровании и
/// описание «пространства данных», без которого PowerPoint не узнаёт файл.
fn compound_file(info: &[u8], package: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new()))?;
    let version = {
        let mut v = lp_p4("Microsoft.Container.DataSpaces");
        // Версии читателя, обновителя и писателя — 1.0 (major, minor по 2 байта).
        for _ in 0..3 {
            v.extend([1, 0, 0, 0]);
        }
        v
    };
    let map = {
        let mut entry = u32s(&[1, 0]);
        entry.extend(lp_p4("EncryptedPackage"));
        entry.extend(lp_p4("StrongEncryptionDataSpace"));
        let mut v = u32s(&[8, 1, (entry.len() + 4) as u32]);
        v.extend(entry);
        v
    };
    let data_space = [u32s(&[8, 1]), lp_p4("StrongEncryptionTransform")].concat();
    let primary = {
        let id = lp_p4("{FF9A3F03-56EF-4613-BDD5-5A41C1D07246}");
        let mut v = u32s(&[(8 + id.len()) as u32, 1]);
        v.extend(id);
        v.extend(lp_p4("Microsoft.Container.EncryptionTransform"));
        for _ in 0..3 {
            v.extend([1, 0, 0, 0]);
        }
        // EncryptionTransformInfo: пустое имя, размер блока, режим, запас.
        v.extend(u32s(&[0, 0, 0, 4]));
        v
    };
    cf.create_storage_all("/\u{6}DataSpaces/DataSpaceInfo")?;
    cf.create_storage_all("/\u{6}DataSpaces/TransformInfo/StrongEncryptionTransform")?;
    for (path, bytes) in [
        ("/\u{6}DataSpaces/Version", &version[..]),
        ("/\u{6}DataSpaces/DataSpaceMap", &map[..]),
        ("/\u{6}DataSpaces/DataSpaceInfo/StrongEncryptionDataSpace", &data_space[..]),
        ("/\u{6}DataSpaces/TransformInfo/StrongEncryptionTransform/\u{6}Primary", &primary[..]),
        ("/EncryptionInfo", info),
        ("/EncryptedPackage", package),
    ] {
        cf.create_stream(path)?.write_all(bytes)?;
    }
    cf.flush()?;
    Ok(cf.into_inner().into_inner())
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use aes::cipher::BlockCipherDecrypt;

    use super::*;

    fn stream(file: &[u8], path: &str) -> Vec<u8> {
        let mut cf = cfb::CompoundFile::open(Cursor::new(file)).unwrap();
        let mut out = Vec::new();
        cf.open_stream(path).unwrap().read_to_end(&mut out).unwrap();
        out
    }

    fn attr(xml: &str, tag: &str, name: &str) -> Vec<u8> {
        use base64::Engine;
        let from = xml.find(tag).unwrap();
        let key = format!(" {name}=\"");
        let start = from + xml[from..].find(&key).unwrap() + key.len();
        let end = start + xml[start..].find('"').unwrap();
        base64::engine::general_purpose::STANDARD.decode(&xml[start..end]).unwrap()
    }

    fn uncbc(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
        let cipher = Aes256::new_from_slice(key).unwrap();
        let mut prev = [0u8; 16];
        prev.copy_from_slice(&iv[..16]);
        let mut out = Vec::new();
        for chunk in data.chunks(16) {
            let mut block = aes::Block::default();
            block.copy_from_slice(chunk);
            cipher.decrypt_block(&mut block);
            for (b, p) in block.iter_mut().zip(prev) {
                *b ^= p;
            }
            prev.copy_from_slice(chunk);
            out.extend_from_slice(&block);
        }
        out
    }

    /// Расшифровка по шагам MS-OFFCRYPTO: пароль → ключ → пакет; проверка пароля и целостности.
    fn open(file: &[u8], password: &str) -> Option<Vec<u8>> {
        let info = stream(file, "/EncryptionInfo");
        assert_eq!(&info[..8], &[4, 0, 4, 0, 0x40, 0, 0, 0]);
        let xml = std::str::from_utf8(&info[8..]).unwrap();
        let salt = attr(xml, "<p:encryptedKey", "saltValue");
        let base = password_hash(password, &salt);
        let key_for = |block: &[u8; 8]| Sha512::new().chain_update(&base).chain_update(block).finalize()[..32].to_vec();
        let verifier = &uncbc(&key_for(&BLOCK_VERIFIER_INPUT), &salt, &attr(xml, "<p:encryptedKey", "encryptedVerifierHashInput"))[..16];
        let expected = uncbc(&key_for(&BLOCK_VERIFIER_VALUE), &salt, &attr(xml, "<p:encryptedKey", "encryptedVerifierHashValue"));
        if Sha512::digest(verifier)[..] != expected[..64] {
            return None;
        }
        let secret = &uncbc(&key_for(&BLOCK_KEY_VALUE), &salt, &attr(xml, "<p:encryptedKey", "encryptedKeyValue"))[..32];
        let key_salt = attr(xml, "<keyData", "saltValue");
        let package = stream(file, "/EncryptedPackage");
        let hmac_key = &uncbc(secret, &iv(&key_salt, &BLOCK_HMAC_KEY), &attr(xml, "<dataIntegrity", "encryptedHmacKey"))[..64];
        let hmac = &uncbc(secret, &iv(&key_salt, &BLOCK_HMAC_VALUE), &attr(xml, "<dataIntegrity", "encryptedHmacValue"))[..64];
        assert_eq!(hmac_sha512(hmac_key, &package), hmac, "целостность пакета");
        let size = u64::from_le_bytes(package[..8].try_into().unwrap()) as usize;
        let mut plain = Vec::new();
        for (i, chunk) in package[8..].chunks(SEGMENT).enumerate() {
            plain.extend(uncbc(secret, &iv(&key_salt, &(i as u32).to_le_bytes()), chunk));
        }
        plain.truncate(size);
        Some(plain)
    }

    #[test]
    fn powerpoint_с_паролем_открывается_только_им() {
        // Настоящий zip больше одного куска 4096 байт — проверяет и куски, и хвост.
        let pptx = {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            zip.start_file("a.bin", stored).unwrap();
            zip.write_all(&(0..10_000u32).map(|i| (i * 7 % 251) as u8).collect::<Vec<u8>>()).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let file = protect_pptx(&pptx, "пароль 1").unwrap();
        assert_eq!(&file[..8], &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1], "составной документ Office");
        assert_eq!(open(&file, "пароль 1").as_deref(), Some(&pptx[..]));
        assert_eq!(open(&file, "пароль 2"), None);
        // Образец для проверки сторонней программой (msoffcrypto-tool, PowerPoint).
        if let Ok(path) = std::env::var("MK_PPTX_PASSWORD_SAMPLE") {
            std::fs::write(path, &file).unwrap();
        }
        let map = stream(&file, "/\u{6}DataSpaces/DataSpaceMap");
        assert_eq!(&map[..8], &[8, 0, 0, 0, 1, 0, 0, 0]);
    }

    #[test]
    fn пустой_пароль_не_ставится() {
        assert!(protect_pptx(b"pk", "").is_err());
    }
}
