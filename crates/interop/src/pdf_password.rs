//! PDF с паролем, как «Требовать пароль для открытия» при экспорте в Keynote:
//! готовый PDF шифруется стандартным способом PDF 2.0 (AES-256, ревизия 6).
//! Пароль на открытие и пароль владельца одинаковые — тот же пароль снимает
//! все ограничения.
use std::collections::BTreeMap;
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{EncryptionState, EncryptionVersion, Permissions};

use crate::InteropError;

pub fn protect_pdf(pdf: &[u8], password: &str) -> Result<Vec<u8>, InteropError> {
    if password.is_empty() {
        return Err(InteropError::Write("пустой пароль для PDF".into()));
    }
    let fail = |e: lopdf::Error| InteropError::Write(format!("шифрование PDF: {e}"));
    let mut doc = lopdf::Document::load_mem(pdf).map_err(fail)?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| InteropError::Write(format!("случайный ключ: {e}")))?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(fail)?;
    key.fill(0);
    doc.encrypt(&state).map_err(fail)?;
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| InteropError::Write(format!("запись PDF: {e}")))?;
    Ok(out)
}
