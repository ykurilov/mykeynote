//! Распаковка файлов `.iwa` (iWork Archive): кадровый Snappy Apple + поток `ArchiveInfo`.
//!
//! Устройство `.iwa` (по `obriensp/iWorkFileFormat` и `psobot/keynote-parser`):
//! 1. Последовательность кадров `[0x00, len_lo, len_mid, len_hi]` (24-битная длина
//!    сжатого блока в little-endian, без CRC32C) + сырые байты Snappy.
//! 2. Склеенный распакованный поток — последовательность объектов:
//!    `varint(len_archive_info) + TSP.ArchiveInfo + payloads[0..N]`.

use crate::InteropError;

use super::wire::{decode_varint, ProtoMsg};

/// Максимум кадров Snappy в одном `.iwa`.
const MAX_IWA_CHUNKS: usize = 65_536;
/// Максимум объектов в одном `.iwa`.
const MAX_IWA_OBJECTS_PER_FILE: usize = 500_000;
/// Максимальный размер одного распакованного кадра Snappy (64 МБ — в реальных файлах Apple 64 КБ).
const MAX_SNAPPY_CHUNK_UNCOMPRESSED: usize = 64 * 1024 * 1024;

/// Разобранный объект из `.iwa` с уникальным идентификатором в документе.
#[derive(Clone, Debug)]
pub(crate) struct ArchivedObject {
    pub id: u64,
    pub msg_type: u32,
    pub msg: ProtoMsg,
}

/// Похожи ли байты на зашифрованный поток iWork (пароль на документе).
pub(crate) fn looks_encrypted(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    bytes.starts_with(b"IWDC") || bytes.starts_with(b"IWAC") || bytes[0] != 0x00
}

/// Распаковать кадровый поток Apple Snappy (`.iwa`) с жёстким лимитом на накопленный размер.
/// Перед каждой распаковкой проверяется `snap::raw::decompress_len`, чтобы Snappy-бомба
/// не выделила гигабайты памяти.
pub(crate) fn decompress_iwa_limited(
    mut data: &[u8],
    remaining_budget: &mut u64,
) -> Result<Vec<u8>, InteropError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    if data[0] != 0x00 {
        if looks_encrypted(data) {
            return Err(InteropError::PasswordRequired { hint: None });
        }
        return Err(InteropError::BadFile(format!(
            "неожиданный заголовок кадра IWA: 0x{:02x}",
            data[0]
        )));
    }

    let mut out = Vec::new();
    let mut decoder = snap::raw::Decoder::new();
    let mut chunks = 0usize;

    while !data.is_empty() {
        chunks += 1;
        if chunks > MAX_IWA_CHUNKS {
            return Err(InteropError::BadFile("в файле IWA слишком много кадров Snappy".into()));
        }
        if data.len() < 4 {
            return Err(InteropError::BadFile("обрезанный заголовок кадра IWA".into()));
        }
        if data[0] != 0x00 {
            return Err(InteropError::BadFile(format!(
                "повреждённый кадр IWA: тип 0x{:02x}",
                data[0]
            )));
        }
        let len = (data[1] as usize) | ((data[2] as usize) << 8) | ((data[3] as usize) << 16);
        data = &data[4..];
        if data.len() < len {
            return Err(InteropError::BadFile("обрезанные данные кадра IWA".into()));
        }
        let chunk = &data[..len];
        data = &data[len..];

        // Проверяем заявленную длину Snappy ДО выделения памяти.
        match snap::raw::decompress_len(chunk) {
            Ok(declared) => {
                if declared > MAX_SNAPPY_CHUNK_UNCOMPRESSED || (declared as u64) > *remaining_budget
                {
                    return Err(InteropError::BadFile(
                        "распакованный поток IWA слишком большой".into(),
                    ));
                }
                match decoder.decompress_vec(chunk) {
                    Ok(plain) => {
                        if (plain.len() as u64) > *remaining_budget {
                            return Err(InteropError::BadFile(
                                "распакованный поток IWA слишком большой".into(),
                            ));
                        }
                        *remaining_budget -= plain.len() as u64;
                        out.extend_from_slice(&plain);
                    }
                    Err(_) => {
                        // В редких файлах Apple кадр может быть записан без сжатия Snappy.
                        if (chunk.len() as u64) > *remaining_budget {
                            return Err(InteropError::BadFile(
                                "распакованный поток IWA слишком большой".into(),
                            ));
                        }
                        *remaining_budget -= chunk.len() as u64;
                        out.extend_from_slice(chunk);
                    }
                }
            }
            Err(_) => {
                // Поток не похож на Snappy — проверяем лимит и пробуем как несжатый кадр.
                if (chunk.len() as u64) > *remaining_budget {
                    return Err(InteropError::BadFile(
                        "распакованный поток IWA слишком большой".into(),
                    ));
                }
                *remaining_budget -= chunk.len() as u64;
                out.extend_from_slice(chunk);
            }
        }
    }
    Ok(out)
}

/// Разобрать один `.iwa`-файл в список объектов документа с учётом общего лимита распаковки.
pub(crate) fn parse_iwa_limited(
    bytes: &[u8],
    remaining_budget: &mut u64,
) -> Result<Vec<ArchivedObject>, InteropError> {
    let raw = decompress_iwa_limited(bytes, remaining_budget)?;
    let mut cursor = raw.as_slice();
    let mut objects = Vec::new();

    while !cursor.is_empty() {
        if objects.len() >= MAX_IWA_OBJECTS_PER_FILE {
            return Err(InteropError::BadFile("в файле IWA слишком много объектов".into()));
        }
        let Some((header_len, n)) = decode_varint(cursor) else {
            return Err(InteropError::BadFile("не удалось прочитать длину ArchiveInfo".into()));
        };
        cursor = &cursor[n..];
        let header_len = usize::try_from(header_len)
            .map_err(|_| InteropError::BadFile("слишком большой ArchiveInfo".into()))?;
        if cursor.len() < header_len {
            return Err(InteropError::BadFile("обрезанный заголовок ArchiveInfo".into()));
        }
        let header_bytes = &cursor[..header_len];
        cursor = &cursor[header_len..];

        let archive_info = ProtoMsg::parse(header_bytes)
            .ok_or_else(|| InteropError::BadFile("повреждённый protobuf в ArchiveInfo".into()))?;

        let id = archive_info.u64(1).unwrap_or(0);
        let msg_infos = archive_info.repeated_msg(2);

        // Сначала считываем все полезные нагрузки, чтобы не сбить смещение потока.
        let mut parsed_entries: Vec<(u32, Option<u32>, Vec<u32>, Vec<Vec<u32>>, &[u8])> =
            Vec::with_capacity(msg_infos.len().min(64));
        for mi in &msg_infos {
            let msg_type = mi.u32(1).unwrap_or(0);
            let len = mi.u32(3).unwrap_or(0) as usize;
            if cursor.len() < len {
                return Err(InteropError::BadFile(
                    "обрезанная полезная нагрузка объекта IWA".into(),
                ));
            }
            let payload = &cursor[..len];
            cursor = &cursor[len..];
            // Заплатка с `diff_read_version` (11) — упрощённая запись для старых версий Keynote
            // (например, «Наплыв» вместо эффекта галереи, без `buildChunks` у слайда): Keynote 14.5
            // её не накладывает и показывает основную запись. Такие заплатки пропускаем.
            let base_idx = if mi.has(11) { None } else { mi.u32(7) };
            let diff_path = mi.msg(9).map(|fp| fp.repeated_u32(1)).unwrap_or_default();
            let remove_paths =
                mi.repeated_msg(10).into_iter().map(|fp| fp.repeated_u32(1)).collect();
            parsed_entries.push((msg_type, base_idx, diff_path, remove_paths, payload));
        }

        if parsed_entries.is_empty() {
            continue;
        }

        // Базовое сообщение объекта (индекс 0) + возможные diff-патчи к нему.
        let (primary_type, _, _, _, primary_payload) = parsed_entries[0];
        let Some(mut primary_msg) = ProtoMsg::parse(primary_payload) else {
            continue;
        };

        for (_, base_idx, diff_path, remove_paths, payload) in parsed_entries.iter().skip(1) {
            if *base_idx == Some(0) && !diff_path.is_empty() {
                primary_msg.apply_diff(diff_path, payload, remove_paths);
            }
        }

        objects.push(ArchivedObject { id, msg_type: primary_type, msg: primary_msg });
    }

    Ok(objects)
}
