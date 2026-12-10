//! Разбор форматированного текста `TSWP.StorageArchive` (абзацы, куски со стилями
//! символов, выравнивание, интервалы, маркеры и нумерованные списки).

use mk_model::{
    AutoFit, CharStyle, Paragraph, ParagraphStyle, TextBody, TextContent, TextRole, TextRun,
};

use super::import::Importer;
use super::style::{resolve_drop_cap_lines, ResolvedListStyle, ResolvedParaStyle, ShapeTextProps};
use super::types::{TSWP_STORAGE, TSWP_STORAGE_ALT};
use super::wire::ProtoMsg;

/// Пределы одного текстового блока (защита от патологических/битых StorageArchive).
const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;
const MAX_PARAGRAPHS: usize = 10_000;
const MAX_ATTR_ENTRIES: usize = 100_000;

/// Запись `ObjectAttributeTable`: индекс символа (UTF-16) → ссылка на объект стиля (или `None`).
struct AttrEntry {
    utf16_pos: usize,
    ref_id: Option<u64>,
}

/// Запись `ParaDataAttributeTable`: индекс символа (UTF-16) → `(first, second)`.
struct ParaDataEntry {
    utf16_pos: usize,
    first: u32,
}

fn read_obj_attr_table(storage: &ProtoMsg, field: u32) -> Vec<AttrEntry> {
    let Some(tbl) = storage.msg(field) else { return Vec::new() };
    let mut out: Vec<AttrEntry> = tbl
        .repeated_msg(1)
        .into_iter()
        .take(MAX_ATTR_ENTRIES)
        .map(|e| AttrEntry {
            utf16_pos: e.u32(1).unwrap_or(0) as usize,
            ref_id: e.ref_id(2),
        })
        .collect();
    out.sort_by_key(|e| e.utf16_pos);
    out
}

fn read_para_data_table(storage: &ProtoMsg, field: u32) -> Vec<ParaDataEntry> {
    let Some(tbl) = storage.msg(field) else { return Vec::new() };
    let mut out: Vec<ParaDataEntry> = tbl
        .repeated_msg(1)
        .into_iter()
        .take(MAX_ATTR_ENTRIES)
        .map(|e| ParaDataEntry {
            utf16_pos: e.u32(1).unwrap_or(0) as usize,
            first: e.u32(2).unwrap_or(0),
        })
        .collect();
    out.sort_by_key(|e| e.utf16_pos);
    out
}

/// Найти последнее непустое значение `ref_id` на позиции `<= pos` (для стилей абзацев/списков).
fn active_sticky_ref(entries: &[AttrEntry], pos: usize) -> Option<u64> {
    let mut last = None;
    for e in entries {
        if e.utf16_pos > pos {
            break;
        }
        if let Some(id) = e.ref_id {
            last = Some(id);
        }
    }
    last
}

/// Найти активный стиль символов на позиции `pos`: запись с `ref_id = None` сбрасывает перекрытие.
fn active_char_ref(entries: &[AttrEntry], pos: usize) -> Option<u64> {
    let mut last = None;
    for e in entries {
        if e.utf16_pos > pos {
            break;
        }
        last = e.ref_id;
    }
    last
}

fn active_para_data(entries: &[ParaDataEntry], pos: usize) -> Option<u32> {
    let mut last = None;
    for e in entries {
        if e.utf16_pos > pos {
            break;
        }
        last = Some(e.first);
    }
    last
}

/// Разобрать `TSWP.StorageArchive` по id в `TextContent` с кэшем стилей и общим лимитом текста.
pub(crate) fn read_text_content(
    imp: &mut Importer<'_>,
    storage_id: u64,
    role: TextRole,
    text_props: &ShapeTextProps,
) -> Option<TextContent> {
    let archive = imp.archive;
    let storage_obj = archive.get(storage_id)?;
    if storage_obj.msg_type != TSWP_STORAGE && storage_obj.msg_type != TSWP_STORAGE_ALT {
        return None;
    }
    let storage = &storage_obj.msg;
    let parts = storage.repeated_str(3);
    let raw_len: usize = parts
        .iter()
        .fold(0usize, |acc, s| acc.saturating_add(s.len()))
        .min(MAX_TEXT_BYTES);
    if !imp.claim_storage(storage_id, raw_len) {
        return None;
    }

    let mut raw = parts.join("");
    if raw.len() > MAX_TEXT_BYTES {
        let mut end = MAX_TEXT_BYTES;
        while end > 0 && !raw.is_char_boundary(end) {
            end -= 1;
        }
        raw.truncate(end);
    }

    let para_styles = read_obj_attr_table(storage, 5);
    let para_data = read_para_data_table(storage, 6);
    let list_styles = read_obj_attr_table(storage, 7);
    let char_styles = read_obj_attr_table(storage, 8);
    let para_starts = read_para_data_table(storage, 14);
    let drop_caps = read_obj_attr_table(storage, 28);

    // Строим карту: смещение UTF-16 → байтовое смещение в `raw`.
    let utf16_to_byte = build_utf16_map(&raw);
    let total_utf16 = utf16_to_byte.len().saturating_sub(1);

    // Границы абзацев по `\n` или `\r` (при завершающем `\n` пустой хвост не становится лишним абзацем).
    let mut para_ranges = split_paragraph_ranges(&raw);
    if para_ranges.len() > MAX_PARAGRAPHS {
        para_ranges.truncate(MAX_PARAGRAPHS);
    }

    let mut paragraphs = Vec::with_capacity(para_ranges.len().max(1));
    for (p_start_u16, p_end_u16) in para_ranges {
        let resolved_para: ResolvedParaStyle = active_sticky_ref(&para_styles, p_start_u16)
            .map(|id| imp.para_style(id))
            .unwrap_or_default();

        let mut p_style: ParagraphStyle = resolved_para.para_style.clone();
        let base_char: CharStyle = resolved_para.char_style.clone();

        // Уровень списка (в Keynote хранится в младших битах `table_para_data.first`).
        let raw_data = active_para_data(&para_data, p_start_u16).unwrap_or(0);
        let level = ((raw_data & 0xff) as u8).min(8);

        // Стиль списка: приоритет у `table_list_style`, иначе из `ParagraphStyle.list_style`.
        // Всегда ставим явный `Bullet::None`, если маркера нет — иначе роль `Body` унаследует «•» из темы.
        let list_id = active_sticky_ref(&list_styles, p_start_u16).or(resolved_para.list_style_id);
        let mut applied_bullet = None;
        let mut pending_text_indent_em: Option<f64> = None;
        if let Some(ls_id) = list_id {
            let ls: ResolvedListStyle = imp.list_style(ls_id);
            let start_ov = active_para_data(&para_starts, p_start_u16).filter(|&v| v > 0);
            if let Some(bullet) =
                ls.bullet_for_level(level as usize, start_ov, |did| imp.media_from_data_id(did))
            {
                applied_bullet = Some(bullet);
                if let Some(c) = ls.font_color {
                    p_style.bullet_color = Some(c);
                }
                if let Some(&ind) = ls.indents.get(level as usize) {
                    if ind.is_finite() && ind >= 0.0 {
                        p_style.bullet_indent = Some(ind as f64);
                    }
                }
                // В Keynote `TSWP.ListStyleArchive.text_indents` (поле 12) хранится в долях кегля
                // (em: например 0.75, 1.053, 1.35), а не в пунктах — переводим в пункты после
                // разбора ранов абзаца по фактическому кеглю первого рана. Явный ноль (`0.0`)
                // тоже переносим как `Some(0.0)`, чтобы абзац не наследовал ненулевой отступ стиля.
                if let Some(&ti) = ls.text_indents.get(level as usize) {
                    if ti.is_finite() && ti >= 0.0 {
                        pending_text_indent_em = Some(ti as f64);
                    }
                }
                if let Some(&sc) = ls.scales.get(level as usize) {
                    if sc.is_finite() && sc > 0.05 && (sc - 1.0).abs() > 1e-3 {
                        p_style.bullet_size = Some((sc as f64).clamp(0.1, 5.0));
                    }
                }
                if let Some(&off) = ls.baseline_offsets.get(level as usize) {
                    if off.is_finite() && off.abs() > 1e-3 {
                        p_style.bullet_shift = Some(off as f64);
                    }
                }
            }
        }
        p_style.bullet = Some(applied_bullet.unwrap_or(mk_model::Bullet::None));
        if let Some(dc_id) = active_char_ref(&drop_caps, p_start_u16) {
            if let Some(lines) = resolve_drop_cap_lines(imp.archive, dc_id) {
                p_style.drop_cap_lines = Some(lines);
            }
        }

        // Разбиваем абзац на куски по границам `table_char_style`.
        let mut cuts = vec![p_start_u16, p_end_u16];
        for ce in &char_styles {
            if ce.utf16_pos > p_start_u16 && ce.utf16_pos < p_end_u16 {
                cuts.push(ce.utf16_pos);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();

        let mut runs = Vec::new();
        for win in cuts.windows(2) {
            let (s_u16, e_u16) = (win[0].min(total_utf16), win[1].min(total_utf16));
            let s_byte = utf16_to_byte[s_u16];
            let e_byte = utf16_to_byte[e_u16];
            if s_byte > e_byte || e_byte > raw.len() {
                continue;
            }
            let seg = clean_run_text(&raw[s_byte..e_byte]);
            if seg.is_empty() && cuts.len() > 2 {
                continue;
            }
            let over = active_char_ref(&char_styles, s_u16)
                .map(|id| imp.char_style(id))
                .unwrap_or_default();
            let mut run_style = base_char.merged(&over);
            normalize_resolved_char_style(&mut run_style);
            runs.push(TextRun { text: seg, style: run_style, char_style_name: None });
        }
        if runs.is_empty() {
            let mut clean_base = base_char.clone();
            normalize_resolved_char_style(&mut clean_base);
            runs.push(TextRun { text: String::new(), style: clean_base, char_style_name: None });
        }
        if let Some(ti_em) = pending_text_indent_em {
            let font_size = runs
                .first()
                .and_then(|r| r.style.font_size)
                .or(base_char.font_size)
                .unwrap_or(24.0);
            p_style.text_indent = Some((ti_em * font_size).min(500.0));
        }

        paragraphs.push(Paragraph { runs, style: p_style, level });
    }

    if paragraphs.is_empty() {
        paragraphs.push(Paragraph::default());
    }

    let mut content = TextContent::new(role, "");
    content.body = TextBody { paragraphs };
    if let Some(va) = text_props.valign {
        content.vertical_align = va;
    }
    if let Some(ins) = text_props.insets {
        content.insets = ins;
    }
    if text_props.shrink_to_fit == Some(true) {
        content.autofit = AutoFit::ShrinkText;
    }
    if let Some(cols) = text_props.columns {
        content.columns = cols;
    }
    if let Some(gap) = text_props.column_gap {
        content.column_gap = gap;
    }
    Some(content)
}

/// Убрать выключенные/дефолтные заглушки после слияния цепочки стилей,
/// чтобы не засорять каждый ран выключенными `outline`/`text_shadow`/`script`/`ligatures`.
fn normalize_resolved_char_style(cs: &mut CharStyle) {
    if cs.outline.as_ref().is_some_and(|o| !o.on) {
        cs.outline = None;
    }
    if cs.text_shadow.as_ref().is_some_and(|t| !t.on) {
        cs.text_shadow = None;
    }
    if cs.script == Some(mk_model::TextScript::None) {
        cs.script = None;
    }
    if cs.ligatures == Some(mk_model::Ligatures::Default) {
        cs.ligatures = None;
    }
    if cs.highlight.is_some_and(|c| c.a == 0) {
        cs.highlight = None;
    }
}

/// Убрать служебные символы вложений (`U+FFFC`) и привести мягкий перенос `U+2028` к `\n`.
fn clean_run_text(s: &str) -> String {
    s.replace('\u{2028}', "\n")
        .replace('\u{2029}', "\n")
        .replace('\u{fffc}', "")
}

/// Построить таблицу соответствия `utf16_index -> utf8_byte_index` (длина `total_utf16 + 1`).
fn build_utf16_map(s: &str) -> Vec<usize> {
    let mut map = Vec::with_capacity(s.len() + 1);
    for (byte_idx, ch) in s.char_indices() {
        let units = ch.len_utf16();
        for _ in 0..units {
            map.push(byte_idx);
        }
    }
    map.push(s.len());
    map
}

/// Разбить текст на абзацы `(start_utf16, end_utf16)` без включаемого разделителя `\n`/`\r`.
fn split_paragraph_ranges(s: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut u16_pos = 0usize;
    let mut para_start = 0usize;
    let mut chars = s.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\r' || ch == '\n' {
            ranges.push((para_start, u16_pos));
            u16_pos += 1;
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
                u16_pos += 1;
            }
            para_start = u16_pos;
        } else {
            u16_pos += ch.len_utf16();
        }
    }
    // Если текст пустой или не заканчивается переводом строки — последний абзац.
    if ranges.is_empty() || para_start < u16_pos {
        ranges.push((para_start, u16_pos));
    }
    ranges
}
