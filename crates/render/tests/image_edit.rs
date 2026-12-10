//! «Настройки изображения» и «Мгновенная альфа»: пиксели и вывод.
use std::sync::{Arc, OnceLock};

use image::{Rgba, RgbaImage};
use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn png_bytes(img: &RgbaImage) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

fn entry(img: &RgbaImage) -> MediaEntry {
    let mut lib = MediaLibrary::default();
    let id = lib.insert(png_bytes(img), "image/png", Some(img.dimensions()));
    lib.get(&id).unwrap().clone()
}

fn edit(a: ImageAdjustments) -> ImageEdit {
    ImageEdit { adjustments: a, alpha_cuts: vec![] }
}

fn processed(img: &RgbaImage, e: &ImageEdit) -> RgbaImage {
    let p = processed_image(&entry(img), e, None).expect("растровая картинка обрабатывается");
    image::load_from_memory(&p.png).unwrap().to_rgba8()
}

fn solid(rgb: [u8; 3]) -> RgbaImage {
    RgbaImage::from_pixel(8, 8, Rgba([rgb[0], rgb[1], rgb[2], 255]))
}

#[test]
fn key_survives_roundtrip_and_is_url_safe() {
    let e = ImageEdit {
        adjustments: ImageAdjustments { exposure: 0.25, tint: -0.5, black_level: 0.1, white_level: 0.95, ..Default::default() },
        alpha_cuts: vec![AlphaCut { x: 0.5, y: 0.25, tolerance: 0.2, everywhere: true }, AlphaCut { x: 0.0, y: 1.0, tolerance: 0.05, everywhere: false }],
    };
    let key = e.key();
    assert!(key.chars().all(|c| c.is_ascii_digit() || ".,-_".contains(c)), "ключ без спецсимволов URL: {key}");
    assert_eq!(ImageEdit::from_key(&key), Some(e));
    assert_eq!(ImageEdit::from_key("мусор"), None);
}

#[test]
fn only_changed_pictures_get_an_edit() {
    let mut img = ImageObject::new(MediaId::for_bytes(b"x"));
    assert_eq!(ImageEdit::of(&img), None);
    img.adjustments = Some(ImageAdjustments::default());
    assert_eq!(ImageEdit::of(&img), None, "нейтральные регулировки — исходный файл");
    img.adjustments = Some(ImageAdjustments { saturation: -1.0, ..Default::default() });
    assert!(ImageEdit::of(&img).is_some());
}

#[test]
fn saturation_minus_100_makes_grey() {
    let out = processed(&solid([220, 40, 40]), &edit(ImageAdjustments { saturation: -1.0, ..Default::default() }));
    let p = out.get_pixel(3, 3);
    assert!(p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1, "серый: {p:?}");
}

#[test]
fn exposure_brightens_and_darkens() {
    let base = solid([100, 100, 100]);
    let up = processed(&base, &edit(ImageAdjustments { exposure: 0.5, ..Default::default() }));
    let down = processed(&base, &edit(ImageAdjustments { exposure: -0.5, ..Default::default() }));
    assert!(up.get_pixel(0, 0)[0] > 114, "{:?}", up.get_pixel(0, 0));
    assert!(down.get_pixel(0, 0)[0] < 88, "{:?}", down.get_pixel(0, 0));
}

#[test]
fn exposure_matches_keynote_14_measurements() {
    // Живой замер Keynote 14.5 (01.12): входные sRGB-тона фото (тени, средние, серый стол 161/191/202,
    // светлые участки 217/230) при −80 %, −40 %, +47 %, +80 % экспозиции (насыщенность 0 %).
    let cases: &[(f64, &[(u8, u8)])] = &[
        (-0.80, &[(51, 38), (102, 78), (161, 125), (202, 158), (230, 180)]),
        (-0.40, &[(51, 44), (102, 90), (161, 142), (202, 179), (230, 203)]),
        (0.47, &[(51, 61), (102, 119), (161, 187), (191, 221), (202, 234), (217, 250)]),
        (0.80, &[(51, 68), (102, 132), (154, 197), (191, 244), (217, 255)]),
    ];
    for &(exp, pairs) in cases {
        let ed = edit(ImageAdjustments { exposure: exp, ..Default::default() });
        for &(src, expected) in pairs {
            let out = processed(&solid([src, src, src]), &ed).get_pixel(0, 0)[0];
            assert!(
                out.abs_diff(expected) <= 2,
                "exposure={exp}: in={src} -> got {out}, expected {expected} (Keynote 14.5)"
            );
        }
    }
}

#[test]
fn levels_stretch_the_chosen_range() {
    let out = processed(&solid([51, 51, 51]), &edit(ImageAdjustments { black_level: 0.2, ..Default::default() }));
    assert!(out.get_pixel(0, 0)[0] <= 1, "яркость чёрной точки стала чёрной: {:?}", out.get_pixel(0, 0));
    let out = processed(&solid([204, 204, 204]), &edit(ImageAdjustments { white_level: 0.8, ..Default::default() }));
    assert!(out.get_pixel(0, 0)[0] >= 254, "яркость белой точки стала белой: {:?}", out.get_pixel(0, 0));
}

#[test]
fn temperature_and_tint_shift_colors() {
    let grey = solid([128, 128, 128]);
    // В Keynote 14.5 +температура = выше Кельвины (холоднее/синее), −температура = теплее/желтее.
    let cool = processed(&grey, &edit(ImageAdjustments { temperature: 1.0, ..Default::default() }));
    let p = cool.get_pixel(0, 0);
    assert!(p[2] > p[0] + 10, "температура вправо — холоднее (синее), как в Keynote: {p:?}");
    let warm = processed(&grey, &edit(ImageAdjustments { temperature: -1.0, ..Default::default() }));
    let p = warm.get_pixel(0, 0);
    assert!(p[0] > p[2] + 10, "температура влево — теплее (желтее), как в Keynote: {p:?}");
    // В Keynote 14.5 +оттенок = зеленее, −оттенок = пурпурнее.
    let green = processed(&grey, &edit(ImageAdjustments { tint: 1.0, ..Default::default() }));
    let p = green.get_pixel(0, 0);
    assert!(p[1] > p[0] + 15 && p[1] > p[2] + 5, "оттенок вправо — зеленее, как в Keynote: {p:?}");
    let magenta = processed(&grey, &edit(ImageAdjustments { tint: -1.0, ..Default::default() }));
    let p = magenta.get_pixel(0, 0);
    assert!(p[1] + 15 < p[0] && p[1] + 5 < p[2], "оттенок влево — пурпурнее, как в Keynote: {p:?}");
}

#[test]
fn other_sliders_match_keynote_14_measurements() {
    // Живой замер Keynote 14.5 (01.12) по одиночным ползункам на нейтральных и цветных тонах.
    // 1. Контрастность в линейном свете (+53.9 % и −60 %).
    for &(c, pairs) in &[
        (0.53898, &[(155u8, 100u8), (180, 170), (202, 218), (230, 255)][..]),
        (-0.60, &[(25, 146), (77, 153), (127, 165), (180, 184), (202, 194), (230, 208)][..]),
    ] {
        let ed = edit(ImageAdjustments { contrast: c, ..Default::default() });
        for &(src, expected) in pairs {
            let out = processed(&solid([src, src, src]), &ed).get_pixel(0, 0)[0];
            assert!(out.abs_diff(expected) <= 3, "contrast={c}: in={src} -> {out}, expected {expected}");
        }
    }
    // 2. Светлые участки (+57.7 % и +94.0 %): тёмное не трогают, яркое приглушают.
    for &(hl, pairs) in &[
        (0.57695, &[(50u8, 50u8), (155, 147), (180, 165), (202, 181), (230, 205)][..]),
        (0.94020, &[(50, 50), (155, 145), (180, 158), (202, 167), (230, 179)][..]),
    ] {
        let ed = edit(ImageAdjustments { highlights: hl, ..Default::default() });
        for &(src, expected) in pairs {
            let out = processed(&solid([src, src, src]), &ed).get_pixel(0, 0)[0];
            assert!(out.abs_diff(expected) <= 6, "highlights={hl}: in={src} -> {out}, expected {expected}");
        }
    }
    // 3. Тени (+57.7 % и +94.0 %): высветляют тёмные тона без пересвета.
    for &(sh, pairs) in &[
        (0.57695, &[(25u8, 33u8), (50, 58), (77, 86), (102, 112), (127, 135)][..]),
        (0.94020, &[(25, 43), (50, 72), (77, 101), (102, 127), (127, 148)][..]),
    ] {
        let ed = edit(ImageAdjustments { shadows: sh, ..Default::default() });
        for &(src, expected) in pairs {
            let out = processed(&solid([src, src, src]), &ed).get_pixel(0, 0)[0];
            assert!(out.abs_diff(expected) <= 8, "shadows={sh}: in={src} -> {out}, expected {expected}");
        }
    }
    // 4. Температура (+53.9 % / −60 %) и Оттенок (+53.9 % / −60 %) на сером (193, 193, 192).
    let grey = solid([193, 193, 192]);
    let tp = processed(&grey, &edit(ImageAdjustments { temperature: 0.53898, ..Default::default() })).get_pixel(0, 0).0;
    assert!(tp[0].abs_diff(190) <= 3 && tp[1].abs_diff(192) <= 3 && tp[2].abs_diff(200) <= 3, "temp+: {tp:?}");
    let tn = processed(&grey, &edit(ImageAdjustments { temperature: -0.60, ..Default::default() })).get_pixel(0, 0).0;
    assert!(tn[0].abs_diff(200) <= 3 && tn[1].abs_diff(193) <= 3 && tn[2].abs_diff(179) <= 3, "temp-: {tn:?}");
    let np = processed(&grey, &edit(ImageAdjustments { tint: 0.53898, ..Default::default() })).get_pixel(0, 0).0;
    assert!(np[0].abs_diff(174) <= 3 && np[1].abs_diff(200) <= 3 && np[2].abs_diff(185) <= 3, "tint+: {np:?}");
    let nn = processed(&grey, &edit(ImageAdjustments { tint: -0.60, ..Default::default() })).get_pixel(0, 0).0;
    assert!(nn[0].abs_diff(213) <= 3 && nn[1].abs_diff(184) <= 3 && nn[2].abs_diff(201) <= 3, "tint-: {nn:?}");

    // 5. Цветные участки и комбо (сверка с Keynote 14.5 после замечаний R):
    // Тёмная синяя ткань при +57 % контраста остаётся приглушённой, без ухода R и G в 0 при высоком B.
    let napkin = processed(&solid([135, 150, 175]), &edit(ImageAdjustments { contrast: 0.57093, ..Default::default() })).get_pixel(0, 0).0;
    assert!(napkin[0] >= 25 && napkin[2] <= 155, "тёмная синяя ткань не перенасыщается: {napkin:?}");
    // Насыщенный оранжевый желток при «Света +94 %» остаётся оранжево-красным, как в Keynote 14.5 (179, 58, 1).
    let yolk = processed(&solid([239, 142, 12]), &edit(ImageAdjustments { highlights: 0.94020, ..Default::default() })).get_pixel(0, 0).0;
    assert!(yolk[0] >= 165 && yolk[1] <= 75 && yolk[2] <= 5, "желток при светах +94 %: {yolk:?}");
    // Комбо (C+40 %, H+53 %, S+53 %, T+35 %, Ti−27 %): яркий луч остаётся белым, тень — чёрной, стол без сильного фиолетового сдвига.
    let combo = edit(ImageAdjustments {
        contrast: 0.39661,
        highlights: 0.52915,
        shadows: 0.52915,
        temperature: 0.34915,
        tint: -0.26780,
        ..Default::default()
    });
    let beam = processed(&solid([236, 235, 232]), &combo).get_pixel(0, 0).0;
    assert!(beam[0] >= 245 && beam[1] >= 232 && beam[2] >= 245, "комбо: светлый луч остаётся белым: {beam:?}");
    let shadow = processed(&solid([68, 63, 60]), &combo).get_pixel(0, 0).0;
    assert!(shadow[0] <= 2 && shadow[1] <= 2 && shadow[2] <= 2, "комбо: тень остаётся чёрной: {shadow:?}");
    let table = processed(&solid([214, 215, 217]), &combo).get_pixel(0, 0).0;
    assert!(
        table[0].abs_diff(217) <= 12
            && table[1].abs_diff(209) <= 12
            && table[2].abs_diff(224) <= 10
            && table[2].saturating_sub(table[1]) <= 20,
        "комбо: стол как в Keynote: {table:?}"
    );
}

#[test]
fn contrast_highlights_shadows_change_tones() {
    let mut img = RgbaImage::new(2, 1);
    img.put_pixel(0, 0, Rgba([60, 60, 60, 255]));
    img.put_pixel(1, 0, Rgba([200, 200, 200, 255]));
    let c = processed(&img, &edit(ImageAdjustments { contrast: 0.6, ..Default::default() }));
    assert!(c.get_pixel(0, 0)[0] < 60 && c.get_pixel(1, 0)[0] > 200, "контраст раздвигает тона");
    let s = processed(&img, &edit(ImageAdjustments { shadows: 1.0, ..Default::default() }));
    assert!(s.get_pixel(0, 0)[0] > 75, "тени светлеют: {:?}", s.get_pixel(0, 0));
    let h = processed(&img, &edit(ImageAdjustments { highlights: 1.0, ..Default::default() }));
    assert!(h.get_pixel(1, 0)[0] < 185, "светлые участки темнеют: {:?}", h.get_pixel(1, 0));
    assert!(h.get_pixel(0, 0)[0].abs_diff(60) <= 2, "тёмное не трогают");
}

#[test]
fn sharpness_and_denoise_work_on_neighbours() {
    // Чёрно-белая граница: резкость делает край контрастнее, шум сглаживается.
    let mut edge = RgbaImage::from_pixel(6, 3, Rgba([100, 100, 100, 255]));
    for y in 0..3 {
        for x in 3..6 {
            edge.put_pixel(x, y, Rgba([160, 160, 160, 255]));
        }
    }
    let sharp = processed(&edge, &edit(ImageAdjustments { sharpness: 1.0, ..Default::default() }));
    assert!(sharp.get_pixel(2, 1)[0] < 100 && sharp.get_pixel(3, 1)[0] > 160, "края подчёркнуты");
    let mut noisy = solid([120, 120, 120]);
    noisy.put_pixel(4, 4, Rgba([140, 140, 140, 255]));
    let clean = processed(&noisy, &edit(ImageAdjustments { denoise: 1.0, ..Default::default() }));
    assert!(clean.get_pixel(4, 4)[0] < 132, "одинокая точка шума приглушена: {:?}", clean.get_pixel(4, 4));
}

/// Слева красное, справа синее, в синем — красный островок.
fn two_halves() -> RgbaImage {
    let mut img = RgbaImage::from_pixel(10, 4, Rgba([230, 20, 20, 255]));
    for y in 0..4 {
        for x in 5..10 {
            img.put_pixel(x, y, Rgba([20, 20, 230, 255]));
        }
    }
    img.put_pixel(8, 2, Rgba([235, 25, 25, 255]));
    img
}

#[test]
fn instant_alpha_removes_the_connected_area_of_the_color() {
    let cut = ImageEdit { adjustments: Default::default(), alpha_cuts: vec![AlphaCut { x: 0.05, y: 0.1, tolerance: 0.1, everywhere: false }] };
    let out = processed(&two_halves(), &cut);
    assert_eq!(out.get_pixel(0, 0)[3], 0, "красная половина прозрачна");
    assert_eq!(out.get_pixel(4, 3)[3], 0);
    assert_eq!(out.get_pixel(6, 0)[3], 255, "синее осталось");
    assert_eq!(out.get_pixel(8, 2)[3], 255, "несвязный красный островок остался");

    let everywhere = ImageEdit { alpha_cuts: vec![AlphaCut { everywhere: true, ..cut.alpha_cuts[0].clone() }], ..cut.clone() };
    let out = processed(&two_halves(), &everywhere);
    assert_eq!(out.get_pixel(8, 2)[3], 0, "с «везде» — и островок");
    assert_eq!(out.get_pixel(6, 0)[3], 255);

    let strict = ImageEdit { alpha_cuts: vec![AlphaCut { x: 0.65, y: 0.5, tolerance: 0.0, everywhere: true }], ..cut };
    let out = processed(&two_halves(), &strict);
    assert_eq!((out.get_pixel(8, 2)[3], out.get_pixel(0, 0)[3]), (255, 255), "нулевой допуск — только точный цвет точки (синий)");
    assert_eq!(out.get_pixel(6, 0)[3], 0);
}

#[test]
fn processed_png_is_cached() {
    let e = entry(&two_halves());
    let ed = edit(ImageAdjustments { exposure: 0.3, ..Default::default() });
    // Кэш общий на процесс, а соседние тесты параллельно кладут в него свои картинки и могут
    // вытеснить нашу между двумя вызовами (ёмкость 12). Сбой кэша — это когда пара не совпадает
    // ни разу за все попытки; вытеснение соседями случайно и в каждой попытке маловероятно.
    let from_cache = (0..50).any(|_| {
        let a = processed_image(&e, &ed, None).unwrap();
        let b = processed_image(&e, &ed, None).unwrap();
        Arc::ptr_eq(&a.png, &b.png)
    });
    assert!(from_cache, "второй раз — из кэша");
    let small = processed_image(&e, &ed, Some(5)).unwrap();
    assert_eq!((small.width, small.height), (5, 2), "окну — уменьшенная до длинной стороны");
}

#[test]
fn enhance_stretches_a_flat_picture() {
    let mut flat = RgbaImage::new(16, 16);
    for (x, y, p) in flat.enumerate_pixels_mut() {
        let v = 90 + ((x + y) * 3) as u8;
        *p = Rgba([v, v, v, 255]);
    }
    let a = auto_enhance(&entry(&flat)).unwrap();
    assert!(a.black_level > 0.3 && a.white_level < 0.75, "уровни сжаты к краям гистограммы: {a:?}");
    let h = luminance_histogram(&entry(&flat)).unwrap();
    assert_eq!(h.len(), 256);
    assert_eq!(h.iter().sum::<u32>(), 256);
}

fn doc_with(img: ImageObject, pixels: &RgbaImage) -> (Document, ImageObject) {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let mut doc = Document { presentation: p, media: MediaLibrary::default() };
    let media = doc.media.insert(png_bytes(pixels), "image/png", Some(pixels.dimensions()));
    let img = ImageObject { media, ..img };
    let mut o = SlideObject::image(Frame::new(0.0, 0.0, 960.0, 540.0), img.media.clone());
    o.content = ObjectContent::Image(img.clone());
    Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(o);
    (doc, img)
}

#[test]
fn snapshot_and_window_svg_show_the_adjusted_picture() {
    let img = ImageObject { adjustments: Some(ImageAdjustments { saturation: -1.0, ..Default::default() }), ..ImageObject::new(MediaId::for_bytes(b"-")) };
    let (doc, img) = doc_with(img, &solid([230, 20, 20]));
    let scene = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    let png = rasterize_png(&scene, &doc.media, fonts(), 192).unwrap();
    let p = *image::load_from_memory(&png).unwrap().to_rgba8().get_pixel(40, 20);
    assert!(p[0].abs_diff(p[2]) <= 2, "снимок — серая картинка, а не красная: {p:?}");

    let svg = scene_to_svg(&scene, &doc.media, fonts(), &SvgOptions { media: MediaHref::UrlPrefix("mkmedia://localhost/d/".into()), id_prefix: "s".into(), colors: SvgColors::Numbers, screen_font_smoothing: false });
    let key = ImageEdit::of(&img).unwrap().key();
    assert!(svg.contains(&format!("mkmedia://localhost/d/{}?edit={key}", img.media.as_str())), "окно просит обработанную картинку: {svg}");
}

/// Снимок с телефона лежит в файле боком, EXIF Orientation = 6. Окно (WebKit) ставит его прямо — и
/// наш растр тоже: левый верхний угол файла (красный) после поворота на 90° по часовой — правый верхний.
#[test]
fn exif_rotated_jpeg_is_decoded_upright_like_in_the_window() {
    let mut stored = image::RgbImage::from_pixel(30, 50, image::Rgb([20, 20, 220]));
    for y in 0..10 {
        for x in 0..10 {
            stored.put_pixel(x, y, image::Rgb([230, 20, 20]));
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).encode_image(&stored).unwrap();
    let mut app1 = vec![0xFF, 0xE1, 0x00, 34];
    app1.extend(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    jpeg.splice(2..2, app1);
    let mut lib = MediaLibrary::default();
    let id = lib.insert(jpeg, "image/jpeg", Some((50, 30)));
    let img = decode_media(lib.get(&id).unwrap(), None).unwrap();
    assert_eq!(img.dimensions(), (50, 30));
    assert!(img.get_pixel(45, 4)[0] > 180, "красный угол — справа сверху: {:?}", img.get_pixel(45, 4));
}
