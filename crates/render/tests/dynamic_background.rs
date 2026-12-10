use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, dynamic_backgrounds, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn doc_with_background(fill: Fill) -> Document {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    slide.background = Some(fill);
    Document { presentation: p, media: MediaLibrary::default() }
}

fn scene(doc: &Document) -> Scene {
    slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default())
}

fn svg(doc: &Document) -> String {
    scene_to_svg(&scene(doc), &doc.media, fonts(), &SvgOptions::default())
}

fn png(doc: &Document) -> image::RgbaImage {
    let bytes = rasterize_png(&scene(doc), &doc.media, fonts(), 480).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

fn preset(i: usize) -> Fill {
    dynamic_backgrounds()[i].fill.clone()
}

fn with_speed(mut fill: Fill, v: f64) -> Fill {
    if let Fill::Dynamic { speed, .. } = &mut fill {
        *speed = v;
    }
    fill
}

fn drifts(nodes: &[Node], out: &mut Vec<Drift>) {
    for n in nodes {
        if let Node::Group(g) = n {
            out.extend(g.drift);
            drifts(&g.children, out);
        }
    }
}

fn preset_drifts(fill: &Fill) -> Vec<Drift> {
    let mut out = Vec::new();
    drifts(&fill_scene(fill, 1920.0, 1080.0).nodes, &mut out);
    out
}

fn rgb(p: [u8; 4]) -> (i32, i32, i32) {
    (p[0] as i32, p[1] as i32, p[2] as i32)
}

fn near(a: (i32, i32, i32), b: u32, tol: i32) -> bool {
    let b = ((b >> 16) as i32, ((b >> 8) & 0xff) as i32, (b & 0xff) as i32);
    (a.0 - b.0).abs() <= tol && (a.1 - b.1).abs() <= tol && (a.2 - b.2).abs() <= tol
}

#[test]
fn moving_background_animates_in_svg_by_our_own_css() {
    let s = svg(&doc_with_background(preset(0)));
    assert!(s.contains("@keyframes"), "в SVG есть своя анимация");
    assert!(s.contains("mk-motion"), "движущаяся часть помечена для паузы на холсте");
}

#[test]
fn zero_speed_stands_still() {
    let s = svg(&doc_with_background(with_speed(preset(0), 0.0)));
    assert!(!s.contains("@keyframes"));
}

#[test]
fn faster_speed_gives_shorter_cycle() {
    let cycle = |speed: f64| -> f64 {
        let s = svg(&doc_with_background(with_speed(preset(0), speed)));
        let i = s.find("linear infinite").expect("анимация");
        let head = s[..i].trim_end();
        let start = head.rfind(' ').unwrap();
        head[start..].trim().trim_end_matches('s').parse().unwrap()
    };
    assert!(cycle(80.0) < cycle(20.0));
}

#[test]
fn blur_first_frame_fills_slide_with_preset_colors() {
    let img = png(&doc_with_background(preset(0)));
    let colors = [(0x6f, 0xf0, 0xfc), (0x75, 0xfb, 0xc9), (0xe2, 0xf6, 0x5b), (0xf4, 0xbf, 0x47), (0xeb, 0x3d, 0xda), (0xb4, 0x2e, 0xf6)];
    for (x, y) in [(5, 5), (240, 135), (474, 264)] {
        let p = img.get_pixel(x, y).0;
        assert_eq!(p[3], 255);
        assert!(!(p[0] > 245 && p[1] > 245 && p[2] > 245), "не белый фон темы в ({x},{y}): {p:?}");
        // Цвет — смесь цветов образца: сумма каналов не темнее самого тёмного из них.
        let min = colors.iter().map(|(r, g, b)| r + g + b).min().unwrap() as u32;
        assert!(p[0] as u32 + p[1] as u32 + p[2] as u32 + 60 >= min, "({x},{y}): {p:?}");
    }
}

#[test]
fn mountains_have_sky_on_top_and_mountains_below() {
    // «Черный движущийся фон с синими горами»: вверху почти чёрное небо, внизу синие горы.
    let img = png(&doc_with_background(preset(1)));
    let top = img.get_pixel(240, 10).0;
    let bottom = img.get_pixel(240, 262).0;
    assert!(top[0] < 40 && top[1] < 40 && top[2] < 60, "небо {top:?}");
    assert!(bottom[2] > top[2] + 20, "горы синее неба: {bottom:?} vs {top:?}");
}

/// Образец в инспекторе: сцена из одной заливки того же вида, что и фон слайда.
#[test]
fn fill_scene_draws_the_same_motion_as_the_slide() {
    let fill = preset(0);
    let picture = fill_scene(&fill, 1920.0, 1080.0);
    assert_eq!((picture.size.width, picture.size.height), (1920.0, 1080.0));
    let out = scene_to_svg(&picture, &MediaLibrary::default(), fonts(), &SvgOptions::default());
    assert!(out.contains("@keyframes"), "образец движется так же, как фон");
    assert!(out.contains("mk-motion"));
}

/// Все 18 образцов: первый кадр закрывает слайд без белого фона темы, и все движутся.
#[test]
fn every_preset_fills_the_slide_and_moves() {
    for (i, p) in dynamic_backgrounds().iter().enumerate() {
        let img = png(&doc_with_background(p.fill.clone()));
        for (x, y) in [(3, 3), (240, 135), (476, 266)] {
            let px = img.get_pixel(x, y).0;
            assert_eq!(px[3], 255, "{} ({x},{y})", p.id);
        }
        assert!(!preset_drifts(&p.fill).is_empty(), "{} #{i} движется", p.id);
    }
}

/// Волны: вверху — цвет фона, волны — ниже.
#[test]
fn waves_sit_on_background_color() {
    let all = dynamic_backgrounds();
    let img = png(&doc_with_background(all[6].fill.clone()));
    assert!(near(rgb(img.get_pixel(240, 6).0), 0x2f3f49, 10), "верх: {:?}", img.get_pixel(240, 6).0);
    let low: Vec<_> = (0..480).step_by(8).map(|x| rgb(img.get_pixel(x, 250).0)).collect();
    assert!(low.iter().any(|c| !near(*c, 0x2f3f49, 12)), "внизу видны волны");
}

/// Амплитуда меняет волны: высокие волны заходят выше.
#[test]
fn wave_amplitude_changes_the_picture() {
    let base = dynamic_backgrounds()[6].fill.clone();
    let mut tall = base.clone();
    if let Fill::Dynamic { amplitude, .. } = &mut tall {
        *amplitude = Some(10.0);
    }
    assert_ne!(svg(&doc_with_background(base)), svg(&doc_with_background(tall)));
}

/// Капли: на кадре видно несколько разных цветов образца.
#[test]
fn drops_show_several_preset_colors() {
    let fill = dynamic_backgrounds()[10].fill.clone();
    let img = png(&doc_with_background(fill));
    let palette = [0x4b7c4c, 0x82fc4f, 0x78c29d, 0x649856, 0x75b66b];
    let mut seen = std::collections::BTreeSet::new();
    for y in (0..270).step_by(6) {
        for x in (0..480).step_by(6) {
            let c = rgb(img.get_pixel(x, y).0);
            if let Some(i) = palette.iter().position(|h| near(c, *h, 14)) {
                seen.insert(i);
            }
        }
    }
    assert!(seen.len() >= 3, "цвета капель: {seen:?}");
}

/// Переливы: плавный перелив цветов образца, без белого.
#[test]
fn flow_blends_preset_colors() {
    let img = png(&doc_with_background(dynamic_backgrounds()[7].fill.clone()));
    for (x, y) in [(20, 20), (240, 135), (460, 250)] {
        let (r, g, b) = rgb(img.get_pixel(x, y).0);
        assert!(b > 200 && r < 140, "голубой перелив в ({x},{y}): {:?}", (r, g, b));
    }
}

/// «Движение» гор: знак задаёт направление; 0 — стоят.
#[test]
fn mountain_motion_sign_sets_direction() {
    let base = dynamic_backgrounds()[12].fill.clone();
    let with_motion = |v: f64| {
        let mut f = base.clone();
        if let Fill::Dynamic { motion, .. } = &mut f {
            *motion = Some(v);
        }
        preset_drifts(&f)
    };
    assert!(with_motion(-100.0).iter().all(|d| d.dx < 0.0));
    assert!(with_motion(100.0).iter().all(|d| d.dx > 0.0));
    assert!(with_motion(0.0).is_empty());
}

/// Высота гор: выше горы — меньше неба в верхней половине.
#[test]
fn mountain_height_raises_peaks() {
    let base = dynamic_backgrounds()[12].fill.clone();
    let sky_rows = |h: f64| {
        let mut f = base.clone();
        if let Fill::Dynamic { height, .. } = &mut f {
            *height = Some(h);
        }
        let img = png(&doc_with_background(f));
        let sky = rgb(img.get_pixel(2, 2).0);
        (0..270).filter(|y| (0..480).step_by(10).all(|x| { let c = rgb(img.get_pixel(x, *y).0); (c.0 - sky.0).abs() + (c.1 - sky.1).abs() + (c.2 - sky.2).abs() < 30 })).count()
    };
    assert!(sky_rows(9.0) < sky_rows(1.0), "{} vs {}", sky_rows(9.0), sky_rows(1.0));
}

fn waves_light() -> image::RgbaImage {
    let theme = mk_themes::theme_by_id("waves-light").unwrap();
    png(&doc_with_background(theme.background.clone()))
}

fn off_background(c: (i32, i32, i32)) -> i32 {
    (c.0 - 0xf3).abs().max((c.1 - 0xfd).abs()).max((c.2 - 0xfe).abs())
}

/// «Волны, светлая» как у Keynote 14.5: верхние две пятых — чистый фон,
/// ниже — тёплые розово-персиковые волны.
#[test]
fn light_waves_theme_sits_low_and_warm() {
    let img = waves_light();
    for x in (0..480).step_by(8) {
        let c = rgb(img.get_pixel(x, 108).0);
        assert!(off_background(c) <= 8, "на 40 % высоты ещё фон: x={x} {c:?}");
    }
    let low: Vec<_> = (0..480).step_by(8).map(|x| rgb(img.get_pixel(x, 200).0)).collect();
    assert!(low.iter().filter(|c| off_background(**c) > 12).count() > low.len() / 2, "на 75 % высоты — волны");
    let (mut warm, mut n) = (0, 0);
    for y in (150..230).step_by(4) {
        for x in (0..480).step_by(8) {
            let c = rgb(img.get_pixel(x, y).0);
            if off_background(c) > 12 {
                warm += c.0 - c.2;
                n += 1;
            }
        }
    }
    assert!(n > 0 && warm > 0, "волны тёплые: красного больше синего ({warm} на {n})");
}

/// Край волны мягкий: от фона к волне цвет меняется постепенно, а не скачком.
#[test]
fn wave_edges_are_soft() {
    let img = waves_light();
    let mut soft = 0;
    for x in (20..460).step_by(40) {
        let top = rgb(img.get_pixel(x, 0).0);
        let off = |c: (i32, i32, i32)| (c.0 - top.0).abs().max((c.1 - top.1).abs()).max((c.2 - top.2).abs());
        let devs: Vec<i32> = (0..270).map(|y| off(rgb(img.get_pixel(x, y).0))).collect();
        let Some(y0) = devs.iter().position(|d| *d > 2) else { continue };
        let full = devs[(y0 + 12).min(269)];
        if devs[y0] < full && devs[(y0 + 2).min(269)] < full {
            soft += 1;
        }
    }
    assert!(soft >= 8, "мягких краёв из 11: {soft}");
}
