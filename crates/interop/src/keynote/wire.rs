#![allow(dead_code)]
//! Лёгкий декодер бинарного формата Protobuf (wire format) без внешнего `protoc`.
//!
//! Поддерживает все типы полей Protobuf (varint, 64-bit, length-delimited, 32-bit),
//! packed-массивы, расширения proto2 (обычные номера полей на проводе) и
//! слияние diff-патчей `TSP.MessageInfo`.

/// Значение одного поля Protobuf на проводе.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WireValue {
    Varint(u64),
    Fixed64(u64),
    Bytes(Vec<u8>),
    Fixed32(u32),
}

/// Разобранное сообщение Protobuf: сохраняет порядок и все повторения полей.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ProtoMsg {
    pub fields: Vec<(u32, WireValue)>,
}

/// Максимум полей в одном сообщении Protobuf (защита от патологических потоков).
const MAX_PROTO_FIELDS: usize = 200_000;

/// Прочитать один varint (строго до 64 бит, максимум 10 байт). Возвращает `(значение, прочитано_байт)`.
pub(crate) fn decode_varint(buf: &[u8]) -> Option<(u64, usize)> {
    let mut val = 0u64;
    let mut shift = 0u32;
    for (i, &b) in buf.iter().enumerate() {
        if i >= 10 {
            return None;
        }
        // 10-й байт несёт только бит 63 (0 или 1) и не может иметь бит продолжения.
        if i == 9 && b > 1 {
            return None;
        }
        val |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some((val, i + 1));
        }
        shift += 7;
    }
    None
}

impl ProtoMsg {
    /// Разобрать байты сообщения Protobuf.
    pub fn parse(mut buf: &[u8]) -> Option<Self> {
        let mut fields = Vec::new();
        while !buf.is_empty() {
            if fields.len() >= MAX_PROTO_FIELDS {
                return None;
            }
            let (tag, n) = decode_varint(buf)?;
            buf = &buf[n..];
            let field_num = (tag >> 3) as u32;
            let wire_type = (tag & 0x07) as u32;
            if field_num == 0 {
                return None;
            }
            let val = match wire_type {
                0 => {
                    let (v, m) = decode_varint(buf)?;
                    buf = &buf[m..];
                    WireValue::Varint(v)
                }
                1 => {
                    if buf.len() < 8 {
                        return None;
                    }
                    let v = u64::from_le_bytes(buf[..8].try_into().ok()?);
                    buf = &buf[8..];
                    WireValue::Fixed64(v)
                }
                2 => {
                    let (len, m) = decode_varint(buf)?;
                    buf = &buf[m..];
                    let len = usize::try_from(len).ok()?;
                    if buf.len() < len {
                        return None;
                    }
                    let bytes = buf[..len].to_vec();
                    buf = &buf[len..];
                    WireValue::Bytes(bytes)
                }
                5 => {
                    if buf.len() < 4 {
                        return None;
                    }
                    let v = u32::from_le_bytes(buf[..4].try_into().ok()?);
                    buf = &buf[4..];
                    WireValue::Fixed32(v)
                }
                // Устаревшие start/end group (3/4) в iWork не используются.
                _ => return None,
            };
            fields.push((field_num, val));
        }
        Some(Self { fields })
    }

    pub fn has(&self, field: u32) -> bool {
        self.fields.iter().any(|(f, _)| *f == field)
    }

    /// Последнее значение varint для поля (по правилам Protobuf «last wins»).
    pub fn u64(&self, field: u32) -> Option<u64> {
        self.fields.iter().rev().find_map(|(f, v)| match v {
            WireValue::Varint(n) if *f == field => Some(*n),
            _ => None,
        })
    }

    pub fn u32(&self, field: u32) -> Option<u32> {
        self.u64(field).map(|v| v as u32)
    }

    pub fn i32(&self, field: u32) -> Option<i32> {
        self.u64(field).map(|v| v as i32)
    }

    /// Знаковое varint в кодировке ZigZag (`sint32`).
    pub fn sint32(&self, field: u32) -> Option<i32> {
        let u = self.u32(field)?;
        Some(((u >> 1) as i32) ^ -((u & 1) as i32))
    }

    pub fn bool(&self, field: u32) -> Option<bool> {
        self.u64(field).map(|v| v != 0)
    }

    pub fn f32(&self, field: u32) -> Option<f32> {
        self.fields.iter().rev().find_map(|(f, v)| match v {
            WireValue::Fixed32(bits) if *f == field => Some(f32::from_bits(*bits)),
            _ => None,
        })
    }

    pub fn f64(&self, field: u32) -> Option<f64> {
        self.fields.iter().rev().find_map(|(f, v)| match v {
            WireValue::Fixed64(bits) if *f == field => Some(f64::from_bits(*bits)),
            _ => None,
        })
    }

    pub fn bytes(&self, field: u32) -> Option<&[u8]> {
        self.fields.iter().rev().find_map(|(f, v)| match v {
            WireValue::Bytes(b) if *f == field => Some(b.as_slice()),
            _ => None,
        })
    }

    pub fn str(&self, field: u32) -> Option<&str> {
        self.bytes(field).and_then(|b| std::str::from_utf8(b).ok())
    }

    pub fn msg(&self, field: u32) -> Option<ProtoMsg> {
        // По правилам Protobuf повторения одного вложенного сообщения сливаются.
        let mut merged = Vec::new();
        let mut found = false;
        for (f, v) in &self.fields {
            if *f == field {
                if let WireValue::Bytes(b) = v {
                    if let Some(sub) = ProtoMsg::parse(b) {
                        merged.extend(sub.fields);
                        found = true;
                    }
                }
            }
        }
        found.then_some(ProtoMsg { fields: merged })
    }

    /// Все строковые значения повторяющегося поля.
    pub fn repeated_str(&self, field: u32) -> Vec<&str> {
        self.fields
            .iter()
            .filter_map(|(f, v)| match v {
                WireValue::Bytes(b) if *f == field => std::str::from_utf8(b).ok(),
                _ => None,
            })
            .collect()
    }

    /// Все вложенные сообщения повторяющегося поля.
    pub fn repeated_msg(&self, field: u32) -> Vec<ProtoMsg> {
        self.fields
            .iter()
            .filter_map(|(f, v)| match v {
                WireValue::Bytes(b) if *f == field => ProtoMsg::parse(b),
                _ => None,
            })
            .collect()
    }

    /// Все uint32 повторяющегося поля (и packed, и обычные).
    pub fn repeated_u32(&self, field: u32) -> Vec<u32> {
        let mut out = Vec::new();
        for (f, v) in &self.fields {
            if *f != field {
                continue;
            }
            match v {
                WireValue::Varint(n) => out.push(*n as u32),
                WireValue::Bytes(b) => {
                    let mut slice = b.as_slice();
                    while !slice.is_empty() {
                        let Some((n, consumed)) = decode_varint(slice) else { break };
                        out.push(n as u32);
                        slice = &slice[consumed..];
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Ссылка `TSP.Reference { identifier = 1 }` в указанном поле.
    pub fn ref_id(&self, field: u32) -> Option<u64> {
        self.msg(field)?.u64(1)
    }

    /// Повторяющиеся ссылки `TSP.Reference` в указанном поле.
    pub fn repeated_ref_ids(&self, field: u32) -> Vec<u64> {
        self.repeated_msg(field).into_iter().filter_map(|m| m.u64(1)).collect()
    }

    /// Ссылка на бинарные данные `TSP.DataReference { identifier = 1 }`.
    pub fn data_ref_id(&self, field: u32) -> Option<u64> {
        self.msg(field)?.u64(1)
    }

    /// Применить diff-патч `TSP.MessageInfo` к полю первого уровня (если Keynote
    /// дописал дельту новой версии поверх базового сообщения).
    pub fn apply_diff(&mut self, diff_path: &[u32], patch_bytes: &[u8], remove_paths: &[Vec<u32>]) {
        for rm in remove_paths {
            if let [field] = rm.as_slice() {
                self.fields.retain(|(f, _)| f != field);
            }
        }
        if let [field] = diff_path {
            self.fields.push((*field, WireValue::Bytes(patch_bytes.to_vec())));
        }
    }
}
