use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use cosmic_text::{fontdb, CacheKey, CacheKeyFlags, FontSystem, SwashCache};
use parking_lot::Mutex;

use mk_model::FALLBACK_FONT_FAMILY;
use serde::Serialize;
use ts_rs::TS;

/// Начертание шрифта, реально доступное в системе («Regular», «Medium», «Bold Italic»...).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FontFace {
    /// Насыщенность 100..900.
    pub weight: u16,
    pub italic: bool,
    /// Название для списка: «Regular», «Semibold Italic».
    pub name: String,
}

fn weight_name(weight: u16) -> &'static str {
    match weight {
        0..=150 => "Thin",
        151..=250 => "Extra Light",
        251..=350 => "Light",
        351..=450 => "Regular",
        451..=550 => "Medium",
        551..=650 => "Semibold",
        651..=750 => "Bold",
        751..=850 => "Extra Bold",
        _ => "Black",
    }
}

const BUNDLED: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/Inter/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Inter/Inter-Bold.ttf"),
    include_bytes!("../../../assets/fonts/Inter/Inter-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Inter/Inter-BoldItalic.ttf"),
];

pub(crate) struct FontState {
    pub system: FontSystem,
    pub swash: SwashCache,
    data: HashMap<fontdb::ID, (Arc<[u8]>, u32, String)>,
    families: BTreeSet<String>,
    /// Контуры глифов в SVG-синтаксисе (y вниз, начало — точка на базовой линии).
    outlines: HashMap<CacheKey, Arc<str>>,
    /// Подъём, спуск и зазор строки начертаний.
    line_metrics: HashMap<fontdb::ID, crate::FontLineMetrics>,
    /// Насыщенность, которой реально набирается (семейство, насыщенность, курсив).
    weights: HashMap<String, HashMap<(u16, bool), u16>>,
}

/// Шрифты для вёрстки и отрисовки. Встроенный шрифт Inter есть всегда и
/// подставляется вместо отсутствующих. Дорого создавать — держите один на
/// приложение и делите между потоками.
pub struct FontLibrary {
    pub(crate) state: Mutex<FontState>,
}

impl FontLibrary {
    /// Только встроенные шрифты: одинаковый результат на любой машине (тесты).
    pub fn bundled_only() -> Self {
        Self::build(false)
    }

    /// Встроенные и системные шрифты (приложение).
    pub fn with_system_fonts() -> Self {
        Self::build(true)
    }

    fn build(system_fonts: bool) -> Self {
        let mut db = fontdb::Database::new();
        if system_fonts {
            db.load_system_fonts();
        }
        for data in BUNDLED {
            db.load_font_data(data.to_vec());
        }
        db.set_sans_serif_family(FALLBACK_FONT_FAMILY);
        let families = db.faces().flat_map(|f| f.families.iter().map(|(name, _)| name.clone())).collect();
        let system = FontSystem::new_with_locale_and_db("ru-RU".into(), db);
        Self {
            state: Mutex::new(FontState { system, swash: SwashCache::new(), data: HashMap::new(), families, outlines: HashMap::new(), line_metrics: HashMap::new(), weights: HashMap::new() }),
        }
    }

    /// Общая библиотека со встроенными и системными шрифтами — для мест, которым библиотеку
    /// не передают (экспорт PPTX). Создаётся при первом обращении.
    pub fn shared() -> &'static FontLibrary {
        static SHARED: std::sync::OnceLock<FontLibrary> = std::sync::OnceLock::new();
        SHARED.get_or_init(FontLibrary::with_system_fonts)
    }

    /// Доступные семейства шрифтов (для выбора шрифта в инспекторе).
    pub fn families(&self) -> Vec<String> {
        self.state.lock().families.iter().cloned().collect()
    }

    pub fn has_family(&self, family: &str) -> bool {
        self.state.lock().has_family(family)
    }

    /// Начертания семейства по возрастанию насыщенности; прямые раньше курсивных.
    pub fn faces(&self, family: &str) -> Vec<FontFace> {
        let st = self.state.lock();
        let mut faces: Vec<FontFace> = st
            .system
            .db()
            .faces()
            .filter(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family)))
            .map(|f| {
                let weight = f.weight.0;
                let italic = !matches!(f.style, fontdb::Style::Normal);
                let base = weight_name(weight);
                let name = match (italic, weight) {
                    (true, 351..=450) => "Italic".to_string(),
                    (true, _) => format!("{base} Italic"),
                    _ => base.to_string(),
                };
                FontFace { weight, italic, name }
            })
            .collect();
        faces.sort_by_key(|f| (f.italic, f.weight));
        faces.dedup();
        faces
    }
}

fn nearest_weight(db: &fontdb::Database, family: &str, weight: u16, italic: bool) -> u16 {
    let faces: Vec<&fontdb::FaceInfo> = db.faces().filter(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family))).collect();
    let Some(first) = faces.first() else { return weight };
    if faces.iter().any(|f| f.weight.0 == weight || variable_axis_covers(db, f.id, weight)) {
        return weight;
    }
    let name = first.families.iter().find(|(n, _)| n.eq_ignore_ascii_case(family)).map(|(n, _)| n.as_str()).unwrap_or(family);
    let style = if italic { fontdb::Style::Italic } else { fontdb::Style::Normal };
    let query = fontdb::Query { families: &[fontdb::Family::Name(name)], weight: fontdb::Weight(weight), stretch: fontdb::Stretch::Normal, style };
    db.query(&query).and_then(|id| db.face(id)).map_or(weight, |f| f.weight.0)
}

fn variable_axis_covers(db: &fontdb::Database, id: fontdb::ID, weight: u16) -> bool {
    use cosmic_text::skrifa::{FontRef, MetadataProvider, Tag};
    db.with_face_data(id, |data, index| {
        let axis = FontRef::from_index(data, index).ok()?.axes().get_by_tag(Tag::new(b"wght"))?;
        let w = weight as f32;
        Some(w >= axis.min_value() && w <= axis.max_value())
    })
    .flatten()
    .unwrap_or(false)
}

impl FontState {
    pub fn has_family(&self, family: &str) -> bool {
        self.families.iter().any(|f| f.eq_ignore_ascii_case(family))
    }

    /// Имя семейства, которое точно есть.
    pub fn resolve_family<'a>(&self, family: &'a str) -> &'a str {
        if self.has_family(family) {
            family
        } else {
            FALLBACK_FONT_FAMILY
        }
    }

    /// Насыщенность, которой наберётся `family`. Нет такого начертания (и переменной оси,
    /// которая его покрывает) — ближайшее начертание этого же шрифта по правилу CSS, как в
    /// редакторе: 500 → 400, 600 → 700. Без этого cosmic-text берёт только точное
    /// совпадение и уходит в чужой запасной шрифт.
    pub fn available_weight(&mut self, family: &str, weight: u16, italic: bool) -> u16 {
        if let Some(w) = self.weights.get(family).and_then(|m| m.get(&(weight, italic))) {
            return *w;
        }
        let w = nearest_weight(self.system.db(), family, weight, italic);
        self.weights.entry(family.to_string()).or_default().insert((weight, italic), w);
        w
    }

    /// Данные файла шрифта, номер начертания и имя семейства.
    pub fn face_data(&mut self, id: fontdb::ID) -> Option<(Arc<[u8]>, u32, String)> {
        if let Some(d) = self.data.get(&id) {
            return Some(d.clone());
        }
        let db = self.system.db();
        let face = db.face(id)?;
        let family = face.families.first().map(|(n, _)| n.clone()).unwrap_or_default();
        let index = face.index;
        let data: Arc<[u8]> = db.with_face_data(id, |bytes, _| Arc::from(bytes))?;
        self.data.insert(id, (data.clone(), index, family.clone()));
        Some((data, index, family))
    }

    /// Высота прописных начертания `id` в долях кегля (для оптической середины текста); без неё — 0,7.
    pub fn cap_height(&mut self, id: fontdb::ID, weight: fontdb::Weight) -> f32 {
        let m = self.system.get_font(id, weight).and_then(|f| {
            let m = f.metrics();
            m.cap_height.map(|c| c / m.units_per_em.max(1) as f32)
        });
        m.filter(|c| c.is_finite() && *c > 0.1 && *c < 1.5).unwrap_or(0.7)
    }

    /// Подъём, спуск и зазор строки начертания `id` в долях кегля.
    pub fn line_metrics(&mut self, id: fontdb::ID, weight: fontdb::Weight) -> crate::FontLineMetrics {
        if let Some(m) = self.line_metrics.get(&id) {
            return *m;
        }
        let m = self.system.get_font(id, weight).map(|f| {
            let m = f.metrics();
            let em = m.units_per_em.max(1) as f32;
            crate::FontLineMetrics { ascent: m.ascent / em, descent: -m.descent / em, gap: m.leading / em }
        });
        let m = m.unwrap_or(crate::FontLineMetrics::FALLBACK).usable();
        self.line_metrics.insert(id, m);
        m
    }

    /// Контур глифа размера `size` в SVG-синтаксисе, относительно точки на базовой линии.
    pub fn glyph_outline(&mut self, font: fontdb::ID, glyph: u16, size: f32, weight: fontdb::Weight, synthetic_italic: bool) -> Arc<str> {
        let mut flags = CacheKeyFlags::DISABLE_HINTING;
        if synthetic_italic {
            flags |= CacheKeyFlags::FAKE_ITALIC;
        }
        let (key, _, _) = CacheKey::new(font, glyph, size, (0.0, 0.0), weight, flags);
        if let Some(d) = self.outlines.get(&key) {
            return d.clone();
        }
        let d: Arc<str> = match self.swash.get_outline_commands(&mut self.system, key) {
            Some(cmds) => outline_to_svg(cmds).into(),
            None => "".into(),
        };
        self.outlines.insert(key, d.clone());
        d
    }
}

impl FontState {
    /// Контур глифа как путь сцены в точке (x, y) на базовой линии (контур текста кистью).
    #[allow(clippy::too_many_arguments)]
    pub fn glyph_path(&mut self, font: fontdb::ID, glyph: u16, size: f32, weight: fontdb::Weight, synthetic_italic: bool, x: f32, y: f32) -> crate::scene::PathData {
        use crate::scene::{PathData, PathEl};
        use cosmic_text::Command as C;
        let mut flags = CacheKeyFlags::DISABLE_HINTING;
        if synthetic_italic {
            flags |= CacheKeyFlags::FAKE_ITALIC;
        }
        let (key, _, _) = CacheKey::new(font, glyph, size, (0.0, 0.0), weight, flags);
        let Some(cmds) = self.swash.get_outline_commands(&mut self.system, key) else { return PathData(Vec::new()) };
        PathData(
            cmds.iter()
                .map(|c| match *c {
                    C::MoveTo(p) => PathEl::MoveTo(x + p.x, y - p.y),
                    C::LineTo(p) => PathEl::LineTo(x + p.x, y - p.y),
                    C::QuadTo(a, p) => PathEl::QuadTo(x + a.x, y - a.y, x + p.x, y - p.y),
                    C::CurveTo(a, b, p) => PathEl::CubicTo(x + a.x, y - a.y, x + b.x, y - b.y, x + p.x, y - p.y),
                    C::Close => PathEl::Close,
                })
                .collect(),
        )
    }
}

/// Контур swash (y вверх) → SVG path (y вниз).
fn outline_to_svg(cmds: &[cosmic_text::Command]) -> String {
    use cosmic_text::Command as C;
    use std::fmt::Write;
    let mut s = String::new();
    for c in cmds {
        let _ = match *c {
            C::MoveTo(p) => write!(s, "M{} {}", n(p.x), n(-p.y)),
            C::LineTo(p) => write!(s, "L{} {}", n(p.x), n(-p.y)),
            C::QuadTo(c1, p) => write!(s, "Q{} {} {} {}", n(c1.x), n(-c1.y), n(p.x), n(-p.y)),
            C::CurveTo(c1, c2, p) => write!(s, "C{} {} {} {} {} {}", n(c1.x), n(-c1.y), n(c2.x), n(-c2.y), n(p.x), n(-p.y)),
            C::Close => write!(s, "Z"),
        };
    }
    s
}

/// Число с двумя знаками без лишних нулей.
pub(crate) fn n(v: f32) -> String {
    let r = (v * 100.0).round() / 100.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}
