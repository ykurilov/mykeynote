//! Инструмент `snapshot`: слайд в PNG той же отрисовкой, что в окне.
use base64::Engine;
use serde_json::Value;

use mk_core::{DocId, Workspace};
use mk_render::{rasterize_png, slide_scene, FontLibrary, SceneOptions};

use crate::output::{AResult, AgentError, Content, ToolCall, ToolOutput};
use crate::values::Fields;

const DEFAULT_WIDTH: u32 = 960;
/// Сколько картинок за раз возвращать прямо в ответе (дальше — только в файлы).
const MAX_INLINE: usize = 6;
/// Ширина листа со всеми слайдами по умолчанию, в пикселях.
const SHEET_WIDTH: u32 = 1600;
/// Промежуток между слайдами на листе и поля.
const SHEET_GAP: u32 = 16;
/// Слайдов на одном листе: при ширине 1600 это 4 столбца по 5 рядов,
/// плитка ~380 точек — текст слайда ещё читается.
const SHEET_MAX_SLIDES: usize = 20;
/// Больше листа не собираем: ~400 МБ памяти на точки.
const SHEET_MAX_PIXELS: u64 = 100_000_000;
/// Больше — только в файл: в ответе такая картинка тяжела для модели.
const SHEET_MAX_INLINE_PIXELS: u64 = 16_000_000;

pub(crate) fn snapshot(ws: &Workspace, fonts: &FontLibrary, doc: &DocId, f: &Fields, call: &ToolCall) -> AResult<ToolOutput> {
    let width = f.uint("width")?.unwrap_or(DEFAULT_WIDTH);
    if !(64..=3840).contains(&width) {
        return Err(AgentError::new("width must be 64..3840"));
    }
    // Подсказки пустых заполнителей («Заголовок слайда») — как на холсте редактора.
    let options = SceneOptions { prompts: f.bool("prompts")?.unwrap_or(false), ..Default::default() };
    let document = ws.snapshot(doc)?;
    let p = &document.presentation;
    let n = p.slides.len();
    let pick = |v: &Value| -> AResult<usize> {
        let i = match v {
            Value::Number(num) => num.as_u64().map(|i| i as usize),
            Value::String(s) => s.parse().ok().or_else(|| p.slide_index(&s.as_str().into()).map(|i| i + 1)),
            _ => None,
        };
        i.filter(|i| (1..=n).contains(i)).ok_or_else(|| AgentError::new(format!("slide {v} not found: the presentation has {n} slides (1..{n})")))
    };
    // Конец не задан (ничего не выбрано, from без to, "10-") — лист берёт
    // первые SHEET_MAX_SLIDES и подсказывает следующий диапазон.
    let has_bounds = f.get("from").is_some() || f.get("to").is_some();
    if f.get("slide").is_some() && f.get("slides").is_some() {
        return Err(AgentError::new("pass either slide or slides, not both"));
    }
    if has_bounds && (f.get("slide").is_some() || f.get("slides").is_some()) {
        return Err(AgentError::new("from/to is a range on its own: pass either from/to or slide/slides, not both"));
    }
    let (numbers, open_end): (Vec<usize>, bool) = match (f.get("slide"), f.get("slides")) {
        (Some(v), _) => (vec![pick(v)?], false),
        (None, Some(Value::String(s))) => {
            match parse_range(s) {
                Some((from, to)) => (slide_range(from, to, n)?, to.is_none()),
                // Одна строка-id слайда.
                None => (vec![pick(&Value::String(s.clone())).map_err(|_| AgentError::new(format!("slides \"{s}\": a range is \"10-24\" (or \"10-\" up to the end); a list is [1, 3, \"id\"]")))?], false),
            }
        }
        (None, Some(v @ Value::Number(_))) => (vec![pick(v)?], false),
        (None, Some(_)) => (f.array("slides")?.into_iter().flatten().map(pick).collect::<AResult<_>>()?, false),
        (None, None) => {
            let (from, to) = (f.uint("from")?.map(|v| v as usize), f.uint("to")?.map(|v| v as usize));
            (slide_range(from.unwrap_or(1), to, n)?, to.is_none())
        }
    };
    if numbers.is_empty() {
        return Err(AgentError::new("no slides to render"));
    }
    let path = f.str("path")?.map(|p| call.resolve(p));
    if f.bool("contactSheet")?.unwrap_or(false) {
        let columns = match f.uint("columns")? {
            Some(c) if (1..=12).contains(&c) => c,
            Some(_) => return Err(AgentError::new("columns must be 1..12")),
            None => default_columns(numbers.len()),
        };
        let width = f.uint("width")?.unwrap_or(SHEET_WIDTH);
        if !(64..=3840).contains(&width) {
            return Err(AgentError::new("width must be 64..3840"));
        }
        if let Some(path) = &path {
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
                return Err(AgentError::new(format!("contact sheet is one PNG image: path must end with .png, got {}", path.display())));
            }
        }
        let mut numbers = numbers;
        let mut next = None;
        if numbers.len() > SHEET_MAX_SLIDES {
            if !open_end {
                return Err(AgentError::new(format!(
                    "a contact sheet holds up to {SHEET_MAX_SLIDES} slides, asked {}: ask a range, e.g. slides:\"{}-{}\" (the presentation has {n})",
                    numbers.len(),
                    numbers[0],
                    (numbers[0] + SHEET_MAX_SLIDES - 1).min(n)
                )));
            }
            numbers.truncate(SHEET_MAX_SLIDES);
            let after = numbers[SHEET_MAX_SLIDES - 1] + 1;
            next = Some(format!("slides:\"{after}-{}\"", (after + SHEET_MAX_SLIDES - 1).min(n)));
        }
        let aspect = p.slide_size.height / p.slide_size.width.max(1.0);
        let tiles: Vec<Tile> = numbers.iter().map(|&i| Tile { number: i, skipped: p.slides[i - 1].skipped }).collect();
        let sheet = contact_sheet(&tiles, columns, width, aspect, path.is_some(), |i, w| {
            let scene = slide_scene(p, &p.slides[i - 1], fonts, &options);
            rasterize_png(&scene, &document.media, fonts, w).map_err(|e| AgentError::new(format!("cannot render slide {i}: {e}")))
        })?;
        let list = |only_skipped: bool| tiles.iter().filter(|t| t.skipped || !only_skipped).map(|t| t.number.to_string()).collect::<Vec<_>>().join(", ");
        let skipped = list(true);
        let shown = match (numbers.first(), numbers.last()) {
            (Some(a), Some(b)) if numbers.windows(2).all(|w| w[1] == w[0] + 1) && a != b => format!("{a}-{b}"),
            _ => list(false),
        };
        let mut label = format!("contact sheet: slides {shown} of {n}");
        if !skipped.is_empty() {
            label.push_str(&format!("; skipped (pale, red line): {skipped}"));
        }
        if let Some(next) = next {
            label.push_str(&format!("; up to {SHEET_MAX_SLIDES} slides per sheet, next: {next}"));
        }
        return match path {
            None => Ok(ToolOutput {
                content: vec![Content::Text { text: label }, Content::Image { data: base64::engine::general_purpose::STANDARD.encode(sheet), mime_type: "image/png".into() }],
                is_error: false,
            }),
            Some(path) => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| AgentError::new(format!("cannot create {}: {e}", parent.display())))?;
                }
                std::fs::write(&path, sheet).map_err(|e| AgentError::new(format!("cannot write {}: {e}", path.display())))?;
                Ok(ToolOutput::text_only(format!("{label}; wrote {}", path.display())))
            }
        };
    }
    if path.is_none() && numbers.len() > MAX_INLINE {
        return Err(AgentError::new(format!("{} slides is too many images for one reply (max {MAX_INLINE}): pass slides:[…] or path to write files", numbers.len())));
    }
    let render = |i: usize| -> AResult<Vec<u8>> {
        let scene = slide_scene(p, &p.slides[i - 1], fonts, &options);
        rasterize_png(&scene, &document.media, fonts, width).map_err(|e| AgentError::new(format!("cannot render slide {i}: {e}")))
    };

    let Some(path) = path else {
        let mut content = Vec::new();
        for i in numbers {
            content.push(Content::Text { text: format!("slide {i}") });
            content.push(Content::Image { data: base64::engine::general_purpose::STANDARD.encode(render(i)?), mime_type: "image/png".into() });
        }
        return Ok(ToolOutput { content, is_error: false });
    };

    let single_file = numbers.len() == 1 && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let mut written = Vec::new();
    if single_file {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AgentError::new(format!("cannot create {}: {e}", parent.display())))?;
        }
        std::fs::write(&path, render(numbers[0])?).map_err(|e| AgentError::new(format!("cannot write {}: {e}", path.display())))?;
        written.push(path.display().to_string());
    } else {
        std::fs::create_dir_all(&path).map_err(|e| AgentError::new(format!("cannot create folder {}: {e}", path.display())))?;
        for i in numbers {
            let file = path.join(format!("slide-{i}.png"));
            std::fs::write(&file, render(i)?).map_err(|e| AgentError::new(format!("cannot write {}: {e}", file.display())))?;
            written.push(file.display().to_string());
        }
    }
    Ok(ToolOutput::text_only(format!("wrote {}", written.join(", "))))
}

/// "10-24", "10–24", "10-" (до конца), "10".
pub(crate) fn parse_range(s: &str) -> Option<(usize, Option<usize>)> {
    let s = s.trim();
    match s.split_once(['-', '–']) {
        Some((a, b)) => Some((a.trim().parse().ok()?, if b.trim().is_empty() { None } else { Some(b.trim().parse().ok()?) })),
        None => s.parse().ok().map(|a| (a, Some(a))),
    }
}

/// Слайды с `from` по `to` (без `to` — до конца), номера с 1.
pub(crate) fn slide_range(from: usize, to: Option<usize>, n: usize) -> AResult<Vec<usize>> {
    let to_n = to.unwrap_or(n);
    if to_n < from && to.is_some() {
        return Err(AgentError::new(format!("range {from}-{to_n} is backwards: write \"{to_n}-{from}\"")));
    }
    if from < 1 || from > n || to_n < from || to_n > n {
        return Err(AgentError::new(format!("slides {from}-{} are outside the presentation: it has {n} slides (1..{n})", to.map_or(String::new(), |t| t.to_string()))));
    }
    Ok((from..=to_n).collect())
}

fn default_columns(n: usize) -> u32 {
    match n {
        0..=1 => 1,
        2..=4 => 2,
        5..=9 => 3,
        10..=20 => 4,
        17..=36 => 6,
        _ => 8,
    }
}

struct Tile {
    number: usize,
    skipped: bool,
}

/// Сетка уменьшенных слайдов на сером листе, номер слайда — в левом верхнем
/// углу. Каждая плитка кладётся на лист сразу после рендера. Пропущенный при
/// показе слайд — бледный, с красной чертой по номеру.
fn contact_sheet(tiles: &[Tile], columns: u32, width: u32, aspect: f64, to_file: bool, render: impl Fn(usize, u32) -> AResult<Vec<u8>>) -> AResult<Vec<u8>> {
    let columns = columns.min(tiles.len() as u32).max(1);
    let gap = SHEET_GAP.min(width / (columns * 8)).max(2);
    let tile_w = ((width - gap * (columns + 1)) / columns).max(16);
    let tile_h = ((tile_w as f64 * aspect).round() as u32).max(1);
    let rows = (tiles.len() as u32).div_ceil(columns);
    let height = gap as u64 + rows as u64 * (tile_h + gap) as u64;
    let pixels = width as u64 * height;
    if pixels > SHEET_MAX_PIXELS {
        return Err(AgentError::new(format!(
            "contact sheet would be {width}x{height} px (over 100 megapixels): pass fewer slides, more columns or a smaller width"
        )));
    }
    if !to_file && pixels > SHEET_MAX_INLINE_PIXELS {
        return Err(AgentError::new(format!(
            "contact sheet would be {width}x{height} px (over 16 megapixels for a reply): pass path (.png) to write it, or fewer slides, more columns or a smaller width"
        )));
    }
    let mut sheet = image::RgbaImage::from_pixel(width, height as u32, image::Rgba([200, 200, 200, 255]));
    let dot = (tile_w / 160).clamp(1, 4);
    for (k, tile) in tiles.iter().enumerate() {
        let png = render(tile.number, tile_w)?;
        let mut img = image::load_from_memory(&png).map_err(|e| AgentError::new(format!("cannot read slide {}: {e}", tile.number)))?.to_rgba8();
        drop(png);
        if tile.skipped {
            for px in img.pixels_mut() {
                for c in &mut px.0[..3] {
                    *c = ((*c as u16 + 2 * 255) / 3) as u8;
                }
            }
        }
        let (col, row) = (k as u32 % columns, k as u32 / columns);
        let (x, y) = (gap + col * (tile_w + gap), gap + row * (tile_h + gap));
        image::imageops::overlay(&mut sheet, &img, x as i64, y as i64);
        let (plaque_w, plaque_h) = draw_number(&mut sheet, x, y, tile.number, dot);
        if tile.skipped {
            let line = dot.max(2);
            for py in y + (plaque_h - line) / 2..y + (plaque_h + line) / 2 {
                for px in x..x + plaque_w {
                    if px < sheet.width() && py < sheet.height() {
                        sheet.put_pixel(px, py, image::Rgba([220, 0, 0, 255]));
                    }
                }
            }
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    sheet.write_to(&mut out, image::ImageFormat::Png).map_err(|e| AgentError::new(format!("cannot encode contact sheet: {e}")))?;
    Ok(out.into_inner())
}

/// Цифры 3×5 точек, по строкам сверху вниз (старший бит — левая точка).
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// Номер слайда чёрным на белой плашке в углу (x, y); `dot` — размер точки.
/// Возвращает размер плашки.
fn draw_number(img: &mut image::RgbaImage, x: u32, y: u32, number: usize, dot: u32) -> (u32, u32) {
    let text = number.to_string();
    let pad = dot * 2;
    let (w, h) = (pad * 2 + text.len() as u32 * 4 * dot - dot, pad * 2 + 5 * dot);
    let mut put = |px: u32, py: u32, c: [u8; 4]| {
        if px < img.width() && py < img.height() {
            img.put_pixel(px, py, image::Rgba(c));
        }
    };
    for py in 0..h {
        for px in 0..w {
            put(x + px, y + py, [255, 255, 255, 230]);
        }
    }
    for (k, ch) in text.bytes().enumerate() {
        let glyph = DIGITS[(ch - b'0') as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3u32 {
                if bits & (4 >> col) != 0 {
                    let (gx, gy) = (x + pad + (k as u32 * 4 + col) * dot, y + pad + row as u32 * dot);
                    for d in 0..dot * dot {
                        put(gx + d % dot, gy + d / dot, [0, 0, 0, 255]);
                    }
                }
            }
        }
    }
    (w, h)
}
