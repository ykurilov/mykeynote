#![allow(dead_code)]
//! Идентификаторы типов сообщений `TSPRegistry` (Keynote 6–14.5) и общие типы.
//!
//! Значения сверены по открытым проектам `obriensp/iWorkFileFormat` и
//! `psobot/keynote-parser` (см. `docs/THIRD_PARTY_LICENSES.md`).

use mk_model::Size;

use super::wire::ProtoMsg;

// --- KN (Keynote) ---
pub(crate) const KN_DOCUMENT: u32 = 1;
pub(crate) const KN_SHOW: u32 = 2;
pub(crate) const KN_UI_STATE: u32 = 3;
pub(crate) const KN_SLIDE_NODE: u32 = 4;
pub(crate) const KN_SLIDE: u32 = 5;
pub(crate) const KN_TEMPLATE_SLIDE: u32 = 6;
pub(crate) const KN_PLACEHOLDER_OLD: u32 = 7;
pub(crate) const KN_BUILD: u32 = 8;
pub(crate) const KN_SLIDE_STYLE: u32 = 9;
pub(crate) const KN_THEME: u32 = 10;
pub(crate) const KN_PLACEHOLDER: u32 = 12;
pub(crate) const KN_NOTE: u32 = 15;
pub(crate) const KN_RECORDING: u32 = 16;
pub(crate) const KN_SOUNDTRACK: u32 = 21;
pub(crate) const KN_BUILD_CHUNK: u32 = 153;
pub(crate) const KN_LIVE_VIDEO_SOURCE: u32 = 184;
pub(crate) const KN_LIVE_VIDEO_SOURCE_COLLECTION: u32 = 185;

// --- TSK (Common / Annotations) ---
pub(crate) const TSK_ANNOTATION_AUTHOR: u32 = 212;
pub(crate) const TSK_CUSTOM_FORMAT_LIST: u32 = 222;

// --- TSP (Persistence) ---
pub(crate) const TSP_PACKAGE_METADATA: u32 = 11006;

// --- TSWP (Text / Word Processing) ---
pub(crate) const TSWP_STORAGE: u32 = 2001;
pub(crate) const TSWP_STORAGE_ALT: u32 = 2005;
pub(crate) const TSWP_SHAPE_INFO: u32 = 2011;
pub(crate) const TSWP_COMMENT_INFO: u32 = 2014;
pub(crate) const TSWP_EQUATION_INFO: u32 = 2015;
pub(crate) const TSWP_CHAR_STYLE: u32 = 2021;
pub(crate) const TSWP_PARA_STYLE: u32 = 2022;
pub(crate) const TSWP_LIST_STYLE: u32 = 2023;
pub(crate) const TSWP_SHAPE_STYLE: u32 = 2025;

// --- TSD (Drawables) ---
pub(crate) const TSD_CAPTION_OR_TITLE: u32 = 633;
pub(crate) const TSD_CAPTION_POSITION: u32 = 634;
pub(crate) const TSD_SHAPE: u32 = 3004;
pub(crate) const TSD_IMAGE: u32 = 3005;
pub(crate) const TSD_MASK: u32 = 3006;
pub(crate) const TSD_MOVIE: u32 = 3007;
pub(crate) const TSD_GROUP: u32 = 3008;
pub(crate) const TSD_CONNECTION_LINE: u32 = 3009;
pub(crate) const TSD_SHAPE_STYLE: u32 = 3015;
pub(crate) const TSD_MEDIA_STYLE: u32 = 3016;
pub(crate) const TSD_COMMENT_STORAGE: u32 = 3056;
pub(crate) const TSD_FREEHAND_DRAWING: u32 = 3090;
pub(crate) const TSD_EMPTY_CAPTION: u32 = 3097;

// --- TSCH (Charts) ---
pub(crate) const TSCH_CHART_DRAWABLE: u32 = 5021;
pub(crate) const TSCH_CHART_STYLE: u32 = 5022;
pub(crate) const TSCH_CHART_NON_STYLE: u32 = 5023;
pub(crate) const TSCH_LEGEND_STYLE: u32 = 5024;
pub(crate) const TSCH_LEGEND_NON_STYLE: u32 = 5025;
pub(crate) const TSCH_AXIS_STYLE: u32 = 5026;
pub(crate) const TSCH_AXIS_NON_STYLE: u32 = 5027;
pub(crate) const TSCH_SERIES_STYLE: u32 = 5028;
pub(crate) const TSCH_SERIES_NON_STYLE: u32 = 5029;
pub(crate) const TSCH_REFERENCE_LINE_STYLE: u32 = 5030;
pub(crate) const TSCH_REFERENCE_LINE_NON_STYLE: u32 = 5031;

// --- TST (Tables) ---
pub(crate) const TST_TABLE_INFO: u32 = 6000;
pub(crate) const TST_TABLE_MODEL: u32 = 6001;
pub(crate) const TST_TILE: u32 = 6002;
pub(crate) const TST_TABLE_STYLE: u32 = 6003;
pub(crate) const TST_CELL_STYLE: u32 = 6004;
pub(crate) const TST_TABLE_DATA_LIST: u32 = 6005;
pub(crate) const TST_HEADER_STORAGE_BUCKET: u32 = 6006;
pub(crate) const TST_MERGE_REGION_MAP: u32 = 6011;
pub(crate) const TST_RICH_TEXT_PAYLOAD: u32 = 6218;
pub(crate) const TST_TABLE_DATA_LIST_SEGMENT: u32 = 6289;

/// Пределы размера слайда (совпадают с `app/src/editor/logic/slideSize.ts`).
pub(crate) const MIN_SLIDE_SIDE: f64 = 100.0;
pub(crate) const MAX_SLIDE_SIDE: f64 = 10_000.0;

/// Размер `TSP.Size { width = 1 (float), height = 2 (float) }` с потолком сторон.
pub(crate) fn parse_size(msg: &ProtoMsg) -> Option<Size> {
    let mut w = msg.f32(1)? as f64;
    let mut h = msg.f32(2)? as f64;
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let max_side = w.max(h);
    if max_side > MAX_SLIDE_SIDE {
        let scale = MAX_SLIDE_SIDE / max_side;
        w *= scale;
        h *= scale;
    }
    if w < 1.0 || h < 1.0 {
        return None;
    }
    Some(Size::new(w.clamp(MIN_SLIDE_SIDE, MAX_SLIDE_SIDE), h.clamp(MIN_SLIDE_SIDE, MAX_SLIDE_SIDE)))
}
