//! Каталог окна «Фигура» для агента: тот же файл, что у окна приложения
//! (app/src/editor/data/shapeLibrary.json, собирает tools/shape-library/build.py).
use std::sync::LazyLock;

use mk_model::ShapeGeometry;
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct Category {
    pub id: String,
    pub name: String,
}

pub(crate) struct LibraryShape {
    pub name: String,
    pub category: String,
    pub geometry: ShapeGeometry,
    /// Пропорции рисунка: ширина и высота.
    pub aspect: Option<[f64; 2]>,
    pub keywords: Vec<String>,
}

/// Фигура в файле: свой рисунок или ссылка `icon` на общий контур из `paths`.
#[derive(Deserialize)]
struct StoredShape {
    name: String,
    category: String,
    #[serde(default)]
    geometry: Option<ShapeGeometry>,
    #[serde(default)]
    icon: Option<String>,
    /// Пропорции рисунка: ширина и высота.
    #[serde(default)]
    pub aspect: Option<[f64; 2]>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Deserialize)]
struct StoredLibrary {
    categories: Vec<Category>,
    shapes: Vec<StoredShape>,
    /// Общие контуры значков: путь в долях рамки, ширина и высота.
    #[serde(default)]
    paths: std::collections::HashMap<String, (String, f64, f64)>,
}

struct Library {
    categories: Vec<Category>,
    shapes: Vec<LibraryShape>,
}

static LIBRARY: LazyLock<Library> = LazyLock::new(|| {
    let stored: StoredLibrary =
        serde_json::from_str(include_str!("../../../app/src/editor/data/shapeLibrary.json")).expect("shapeLibrary.json");
    let shapes = stored
        .shapes
        .into_iter()
        .map(|s| {
            let (geometry, aspect) = match (&s.icon, s.geometry) {
                (Some(icon), _) => {
                    let (d, w, h) = stored.paths.get(icon).cloned().expect("контур значка");
                    (ShapeGeometry::path(d), Some([w, h]))
                }
                (None, Some(g)) => (g, s.aspect),
                (None, None) => panic!("у фигуры «{}» нет рисунка", s.name),
            };
            LibraryShape { name: s.name, category: s.category, geometry, aspect, keywords: s.keywords }
        })
        .collect();
    Library { categories: stored.categories, shapes }
});

pub(crate) fn categories() -> &'static [Category] {
    &LIBRARY.categories
}

pub(crate) fn shapes() -> &'static [LibraryShape] {
    &LIBRARY.shapes
}

/// Без регистра, «ё» как «е», неразрывный пробел как обычный — как в окне.
pub(crate) fn normalize(s: &str) -> String {
    s.to_lowercase().replace('ё', "е").replace('\u{a0}', " ").trim().to_string()
}

/// Раздел по названию («Геометрия») или id («geometry»).
pub(crate) fn category(name: &str) -> Option<&'static Category> {
    let n = normalize(name);
    categories().iter().find(|c| normalize(&c.name) == n || c.id == n)
}

/// Фигура по названию; `category` — если одинаковые названия есть в разных разделах.
pub(crate) fn find(name: &str, category: Option<&str>) -> Option<&'static LibraryShape> {
    let n = normalize(name);
    shapes().iter().find(|s| normalize(&s.name) == n && category.is_none_or(|c| s.category == c))
}

/// Сравнение подписей как в окне: без регистра, числа по значению («Стрелка 2» раньше «Стрелка 10»).
pub(crate) fn compare_captions(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(s: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in normalize(s).chars() {
            match out.last_mut() {
                Some(last) if last.chars().next().is_some_and(|f| f.is_ascii_digit()) == c.is_ascii_digit() => last.push(c),
                _ => out.push(c.to_string()),
            }
        }
        out
    }
    let (x, y) = (chunks(a), chunks(b));
    for (p, q) in x.iter().zip(&y) {
        let both = p.starts_with(|c: char| c.is_ascii_digit()) && q.starts_with(|c: char| c.is_ascii_digit());
        let c = if both { p.parse::<u64>().unwrap_or(0).cmp(&q.parse::<u64>().unwrap_or(0)) } else { p.cmp(q) };
        if c.is_ne() {
            return c;
        }
    }
    x.len().cmp(&y.len())
}

/// Найденная фигура и подпись под ней, как в окне Keynote.
pub(crate) struct Found {
    pub(crate) shape: &'static LibraryShape,
    pub(crate) caption: String,
}

/// Поиск окна, как у Keynote: слово названия или слово поиска начинается с запроса, «Основные» тоже;
/// подпись — название или самое короткое подошедшее слово поиска; одна и та же фигура из двух разделов —
/// один раз; по алфавиту подписей.
pub(crate) fn search(query: &str) -> Vec<Found> {
    let q = normalize(query);
    if q.is_empty() {
        return Vec::new();
    }
    let starts = |text: &str| {
        let t = normalize(text);
        t.starts_with(&q) || t.split(|c: char| c.is_whitespace() || c == '-').any(|w| w.starts_with(&q))
    };
    let mut found: Vec<Found> = Vec::new();
    for s in shapes() {
        let word = if starts(&s.name) {
            s.name.clone()
        } else {
            match s.keywords.iter().filter(|k| starts(k)).min_by_key(|k| k.chars().count()) {
                Some(k) => {
                    let mut c = k.chars();
                    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
                }
                None => continue,
            }
        };
        if found.iter().any(|f| f.shape.name == s.name && f.shape.geometry == s.geometry) {
            continue;
        }
        found.push(Found { shape: s, caption: word });
    }
    found.sort_by(|a, b| compare_captions(&a.caption, &b.caption));
    found
}
