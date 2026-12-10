//! Где отрисовка ставит строки текста — для проверки поля ввода редактора.
//!
//! Читает случаи из `app/src/editor/logic/textGeometry/cases.json` и пишет рядом
//! `render-lines.json`: базовую линию и левый край каждой строки, маркеры
//! списков, масштаб автоуменьшения и строки абзацев, которые поле ввода
//! получает от ядра (`paragraph_line_boxes`; в браузерном тесте ядра нет). Браузерный тест редактора
//! (`TextEditor.geometry.browser.test.tsx`) раскладывает те же случаи полем
//! ввода и сравнивает: текст при входе в ввод не должен сдвигаться.
//!
//! Два набора: `render-lines.json` — только встроенный Inter, одинаков на любой
//! машине; `render-lines.system.json` — как в приложении, с системными
//! шрифтами (Helvetica Neue), пишется только на macOS.
//!
//! Устаревший образец не должен остаться незамеченным: если случаи в файле не
//! совпадают с `cases.json` или тема — с `default_theme()`, тест файл
//! перепишет и упадёт с просьбой закоммитить его; на Linux так же проверяется
//! `render-lines.system.json`, но переписать его можно только на macOS.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Case {
    name: String,
    width: f64,
    height: f64,
    content: TextContent,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    paragraph: u32,
    baseline: f32,
    x: f32,
    text: String,
    /// Каждая буква строки и левый край её глифа, «буква@x» через пробел: поле ввода не
    /// должно сдвигать буквы.
    glyphs: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Marker {
    paragraph: u32,
    baseline: f32,
    x: f32,
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaseLines {
    name: String,
    fit_scale: f64,
    lines: Vec<Line>,
    markers: Vec<Marker>,
    line_boxes: Vec<LineBoxAnswer>,
    /// Слайд этого случая, как его рисует окно приложения (буквы — контурами с меткой утолщения):
    /// браузерный тест сравнивает толщину букв ядра и поля ввода. Только у случаев из `SVG_CASES`.
    #[serde(skip_serializing_if = "Option::is_none")]
    svg: Option<String>,
}

/// Случаи, для которых в образец пишется SVG слайда: крупный жирный заголовок, обычный текст и плашка.
const SVG_CASES: [usize; 3] = [0, 2, 34];

/// Ответ ядра полю ввода на запрос строк абзаца.
#[derive(Serialize)]
struct LineBoxAnswer {
    query: LineBoxQuery,
    boxes: ParagraphLineBoxes,
}

#[derive(Serialize)]
struct Output {
    theme: Theme,
    cases: Vec<CaseLines>,
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/src/editor/logic/textGeometry")
}

fn glyph_runs(nodes: &[Node], out: &mut Vec<GlyphRun>) {
    for n in nodes {
        match n {
            Node::Group(g) => glyph_runs(&g.children, out),
            Node::Glyphs(r) => out.push(r.clone()),
            _ => {}
        }
    }
}

fn paragraph_groups(nodes: &[Node], out: &mut Vec<(u32, Vec<Node>)>) {
    for n in nodes {
        if let Node::Group(g) = n {
            match g.paragraph {
                Some(p) => out.push((p, g.children.clone())),
                None => paragraph_groups(&g.children, out),
            }
        }
    }
}

/// Чем образец `file` отстал от `cases.json` и `default_theme()`; `None` — он свежий.
fn stale_reason(file: &str) -> Option<String> {
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(dir().join("cases.json")).unwrap()).unwrap();
    let Ok(text) = std::fs::read_to_string(dir().join(file)) else { return Some(format!("{file}: файла нет")) };
    let Ok(sample) = serde_json::from_str::<serde_json::Value>(&text) else { return Some(format!("{file}: файл не читается")) };
    let names: Vec<&str> = sample["cases"].as_array().map(|a| a.iter().filter_map(|c| c["name"].as_str()).collect()).unwrap_or_default();
    let expected_names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    if names != expected_names {
        return Some(format!("{file}: случаи в файле не совпадают с cases.json"));
    }
    let expected_theme: serde_json::Value = serde_json::from_str(&serde_json::to_string(&default_theme()).unwrap()).unwrap();
    if sample["theme"] != expected_theme {
        return Some(format!("{file}: тема в файле не совпадает с default_theme()"));
    }
    None
}

const RERUN: &str = "перезапусти cargo test -p mk-render --test editor_geometry (на macOS для render-lines.system.json) и закоммить файлы";

/// Переписать файл и, если прежний отстал, упасть: пусть устаревший образец не пройдёт молча.
fn write_and_require_fresh(fonts: &FontLibrary, file: &str) {
    let stale = stale_reason(file);
    write_render_lines(fonts, file);
    if let Some(reason) = stale {
        panic!("{reason}. Файл обновлён сейчас — {RERUN}");
    }
}

/// Встроенный Inter, как в тесте поля ввода с подставленным встроенным шрифтом.
#[test]
fn write_render_lines_for_editor_geometry_test() {
    write_and_require_fresh(&FontLibrary::bundled_only(), "render-lines.json");
}

/// Как в приложении: встроенные и системные шрифты; шрифт темы по умолчанию —
/// системная Helvetica Neue. Только macOS: на других системах её нет.
#[cfg(target_os = "macos")]
#[test]
fn write_system_font_render_lines_for_editor_geometry_test() {
    write_and_require_fresh(&FontLibrary::with_system_fonts(), "render-lines.system.json");
}

/// На других системах системный набор не пересчитать, но устаревание видно и там.
#[cfg(not(target_os = "macos"))]
#[test]
fn system_font_render_lines_are_not_stale() {
    if let Some(reason) = stale_reason("render-lines.system.json") {
        panic!("{reason}. {RERUN}");
    }
}

fn write_render_lines(fonts: &FontLibrary, file: &str) {
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(dir().join("cases.json")).unwrap()).unwrap();
    let theme = default_theme();
    let mut out = Vec::new();
    for (index, case) in cases.into_iter().enumerate() {
        let mut p = new_presentation(theme.clone());
        let slide = Arc::make_mut(&mut p.slides[0]);
        slide.layout = layout_ids::BLANK.into();
        slide.objects.clear();
        let frame = Frame { x: 0.0, y: 0.0, width: case.width, height: case.height, rotation: 0.0 };
        slide.objects.push(SlideObject::text(frame, case.content.clone()));
        let scene = slide_scene(&p, &p.slides[0], fonts, &SceneOptions::default());
        let svg = SVG_CASES.contains(&index).then(|| {
            let options = SvgOptions { id_prefix: format!("geo{index}-"), screen_font_smoothing: true, ..Default::default() };
            scene_to_svg(&scene, &MediaLibrary::default(), fonts, &options)
        });
        let ins = &case.content.insets;
        let fit_scale = text_fit_scale(&theme, &case.content, case.width - ins.left - ins.right, case.height - ins.top - ins.bottom, fonts);

        let mut groups = Vec::new();
        paragraph_groups(&scene.nodes, &mut groups);
        let mut lines = Vec::new();
        let mut markers = Vec::new();
        for (paragraph, children) in groups {
            let mut runs = Vec::new();
            glyph_runs(&children, &mut runs);
            let para = &case.content.body.paragraphs[paragraph as usize];
            let cascade = TextStyleCascade::new(&theme, &case.content);
            let has_marker = !matches!(cascade.paragraph(&para.style).bullet, Bullet::None);
            if has_marker && !runs.is_empty() {
                let m = runs.remove(0);
                let g = &m.glyphs[0];
                markers.push(Marker { paragraph, baseline: g.y, x: g.x, text: m.text.clone() });
            }
            // Строки — по колонке и базовой линии (с точностью до сотой точки), в порядке чтения.
            let columns = case.content.columns.max(1) as f32;
            let gap = case.content.column_gap as f32;
            let column_step = (case.width as f32 - ins.left as f32 - ins.right as f32 + gap) / columns;
            let mut by_line: BTreeMap<(i64, i64), (f32, f32, String, Vec<(String, f32)>)> = BTreeMap::new();
            for r in &runs {
                for g in &r.glyphs {
                    let column = (((g.x - ins.left as f32) / column_step).floor().clamp(0.0, columns - 1.0)) as i64;
                    let e = by_line.entry((column, (g.y * 100.0).round() as i64)).or_insert((g.y, f32::MAX, String::new(), Vec::new()));
                    e.1 = e.1.min(g.x);
                    let text = r.text.get(g.text_range.clone()).unwrap_or("");
                    e.2.push_str(text);
                    if !text.trim().is_empty() {
                        e.3.push((text.to_string(), (g.x * 100.0).round() / 100.0));
                    }
                }
            }
            lines.extend(by_line.into_values().map(|(baseline, x, text, glyphs)| {
                let glyphs = glyphs.iter().map(|(ch, x)| format!("{ch}@{x}")).collect::<Vec<_>>().join(" ");
                Line { paragraph, baseline, x, text, glyphs }
            }));
        }
        let cascade = TextStyleCascade::new(&theme, &case.content);
        // Как поле ввода (fieldLineQueries): каждый кусок и шрифт абзаца (в том числе кеглем самого
        // мелкого куска), кегль — с автоподбором и уменьшением индекса, начертание — как в CSS поля.
        let query = |style: &ResolvedCharStyle, size: f64, ps: &ResolvedParagraphStyle| {
            let weight = if style.bold && style.font_weight < 600 { 700 } else { style.font_weight };
            let shown = ((size * fit_scale * style.script.metrics().0) * 100.0).round() / 100.0;
            let value = if ps.line_spacing_rule == LineSpacingRule::Multiple { ps.line_spacing } else { ps.line_spacing * fit_scale };
            let style = CharStyle { font_family: Some(style.font_family.clone()), font_size: Some(shown), font_weight: Some(weight), bold: Some(weight >= 600), italic: Some(style.italic), script: Some(style.script), ..Default::default() };
            LineBoxQuery { style, rule: ps.line_spacing_rule, value }
        };
        let mut line_boxes: Vec<LineBoxAnswer> = Vec::new();
        for para in &case.content.body.paragraphs {
            let ps = cascade.paragraph(&para.style);
            let empty = [TextRun::default()];
            let runs = if para.runs.is_empty() { &empty[..] } else { &para.runs[..] };
            let styles: Vec<ResolvedCharStyle> = runs.iter().map(|r| cascade.text_run_in(&para.style, r)).collect();
            let own = cascade.text_run_in(&para.style, &TextRun::default());
            let smallest = styles.iter().map(|s| s.font_size).fold(f64::INFINITY, f64::min);
            let mut queries: Vec<LineBoxQuery> = styles.iter().map(|s| query(s, s.font_size, &ps)).collect();
            queries.push(query(&own, own.font_size, &ps));
            queries.push(query(&own, smallest, &ps));
            for q in queries {
                if !line_boxes.iter().any(|a| a.query == q) {
                    line_boxes.push(LineBoxAnswer { boxes: paragraph_line_boxes(&q, fonts), query: q });
                }
            }
        }
        out.push(CaseLines { name: case.name, fit_scale, lines, markers, line_boxes, svg });
    }
    let json = serde_json::to_string_pretty(&Output { theme, cases: out }).unwrap();
    std::fs::write(dir().join(file), json + "\n").unwrap();
}
