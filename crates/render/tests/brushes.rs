//! Кисти обводки, как в списке «Тип линии» Keynote: мел, перьевая кисть,
//! каллиграфия, сухая кисть, перо. Рисуем сами — замеры по кадрам Keynote s67,
//! линия 600 пт толщиной 8 пт. Мазок у Keynote толще линии: при 8 пт — около 12 пт.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

/// Горизонтальная линия от (200, 500) до (800, 500) и прямоугольник 300×200 — оба с этой обводкой.
fn render(dash: DashStyle, width: f64) -> image::RgbaImage {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let stroke = Stroke { color: Color::BLACK, width, dash };
    let mut line = SlideObject::shape(Frame::new(200.0, 500.0, 600.0, 0.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None), Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(stroke.clone());
    slide.objects.push(line);
    let mut rect = SlideObject::shape(Frame::new(1000.0, 300.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::None);
    let ObjectContent::Shape(s) = &mut rect.content else { unreachable!() };
    s.stroke = Some(stroke);
    slide.objects.push(rect);
    let doc = Document { presentation: p, media: MediaLibrary::default() };
    let scene = slide_scene(&doc.presentation, &doc.presentation.slides[0], fonts(), &SceneOptions::default());
    let bytes = rasterize_png(&scene, &doc.media, fonts(), 1920).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

fn dark(img: &image::RgbaImage, x: u32, y: u32) -> bool {
    let p = img.get_pixel(x, y);
    p[3] > 128 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 300
}

/// Толщина линии в столбце x: сколько тёмных точек между y 470 и 530.
fn thickness(img: &image::RgbaImage, x: u32) -> u32 {
    (470..530).filter(|&y| dark(img, x, y)).count() as u32
}

/// Сколько отдельных тёмных полос в столбце x (сухая кисть — несколько штрихов).
fn runs(img: &image::RgbaImage, x: u32) -> u32 {
    let mut n = 0;
    let mut was = false;
    for y in 470..530 {
        let d = dark(img, x, y);
        if d && !was {
            n += 1;
        }
        was = d;
    }
    n
}

fn ink(img: &image::RgbaImage) -> u32 {
    (200..800).map(|x| thickness(img, x)).sum()
}

#[test]
fn brushes_have_keynote_names_for_agent_and_file() {
    for (d, name) in [(DashStyle::Chalk, "chalk"), (DashStyle::Brush, "brush"), (DashStyle::Calligraphy, "calligraphy"), (DashStyle::DryBrush, "dryBrush"), (DashStyle::Pen, "pen")] {
        assert_eq!(serde_json::to_value(d).unwrap(), serde_json::json!(name));
        assert!(d.is_brush());
    }
    assert!(!DashStyle::Dash.is_brush());
}

#[test]
fn chalk_has_ragged_edges_and_grain() {
    let solid = render(DashStyle::Solid, 8.0);
    let img = render(DashStyle::Chalk, 8.0);
    let t: Vec<u32> = (220..780).step_by(3).map(|x| thickness(&img, x)).collect();
    let (min, max) = (*t.iter().min().unwrap(), *t.iter().max().unwrap());
    assert!(max >= min + 3, "края рваные: толщина {min}..{max}");
    let grain = (220..780).filter(|&x| runs(&img, x) >= 2).count();
    assert!(grain >= 20, "в полосе зерно — просветы внутри: {grain}");
    // Keynote 14.5 (Chalk2): краски в столбце около 6–7 пт при линии 8 пт (чуть уже сплошной из-за зерна и рваного края).
    let (a, b) = (ink(&img), ink(&solid));
    assert!(a * 10 > b * 5 && a * 10 < b * 10, "мел {a}, сплошная {b}");
}

#[test]
fn brush_starts_with_a_tip_and_fades_at_the_end() {
    let img = render(DashStyle::Brush, 8.0);
    let (start, mid, end) = (thickness(&img, 203), thickness(&img, 450), thickness(&img, 790));
    assert!((12..=17).contains(&mid), "до середины мазок толще линии, у Keynote 15: {mid}");
    assert!(start + 3 <= mid, "начало — острый кончик: {start} против {mid}");
    assert!(end + 3 <= mid, "к концу сходит на нет: {end} против {mid}");
}

#[test]
fn calligraphy_is_a_flat_nib_with_slanted_ends() {
    let img = render(DashStyle::Calligraphy, 8.0);
    let mid = thickness(&img, 500);
    assert!((11..=13).contains(&mid), "горизонталь — 12 пт, как у Keynote: {mid}");
    // Конец срезан наискось: у самого края снизу и сверху краска не на одной вертикали.
    let left_top = (195..215).find(|&x| dark(&img, x, 497)).unwrap();
    let left_bottom = (195..215).find(|&x| dark(&img, x, 503)).unwrap();
    assert!(left_top.abs_diff(left_bottom) >= 4, "срез под углом: верх с {left_top}, низ с {left_bottom}");
    // Вертикаль прямоугольника той же толщины, что и горизонталь.
    let vertical = (990..1010).filter(|&x| dark(&img, x, 400)).count() as u32;
    assert!(vertical.abs_diff(mid) <= 2, "вертикаль {vertical}, горизонталь {mid}");
}

#[test]
fn dry_brush_is_several_broken_streaks() {
    let solid = render(DashStyle::Solid, 8.0);
    let img = render(DashStyle::DryBrush, 8.0);
    let split = (220..780).step_by(5).filter(|&x| runs(&img, x) >= 2).count();
    assert!(split >= 10, "во многих местах полоса распадается на штрихи: {split}");
    // Keynote: около 7 пт краски в столбце при линии 8 пт.
    let (a, b) = (ink(&img), ink(&solid));
    assert!(a * 10 > b * 6 && a * 10 < b * 12, "сухая {a}, сплошная {b}");
}

#[test]
fn pen_wobbles_and_has_ink_drops_at_ends() {
    let img = render(DashStyle::Pen, 8.0);
    let t: Vec<u32> = (230..770).step_by(3).map(|x| thickness(&img, x)).collect();
    let (min, max) = (*t.iter().min().unwrap(), *t.iter().max().unwrap());
    assert!(max >= min + 2 && min >= 5, "толщина гуляет, но без разрывов: {min}..{max}");
    assert!(thickness(&img, 203) >= 14, "на конце капля около 15 пт, как у Keynote: {}", thickness(&img, 203));
}

#[test]
fn brushes_draw_the_same_every_time() {
    for d in [DashStyle::Chalk, DashStyle::Brush, DashStyle::DryBrush, DashStyle::Pen] {
        assert!(render(d, 8.0) == render(d, 8.0), "{d:?} рисуется одинаково");
    }
}

#[test]
fn brush_grows_slower_than_stroke_width() {
    // Keynote: перо 8,5 пт при линии 8 и 15 пт при 24; каллиграфия 12 и 17.
    for (d, lo, hi) in [(DashStyle::Pen, 13, 17), (DashStyle::Calligraphy, 15, 19)] {
        let t = thickness(&render(d, 24.0), 500);
        assert!((lo..=hi).contains(&t), "{d:?} при 24 пт: {t}");
    }
}

/// Высота наконечника-стрелки в конце линии (200..800, y 500): самый высокий столбец у правого края.
fn head_height(dash: DashStyle) -> u32 {
    let img = arrowed(dash);
    (700..800).map(|x| (420..580).filter(|&y| dark(&img, x, y)).count() as u32).max().unwrap()
}

/// Линия 200..800 толщиной 8 пт со стрелками на обоих концах.
fn arrowed(dash: DashStyle) -> image::RgbaImage {
    arrowed_line(dash, 600.0, LineEnd::Arrow)
}

/// Линия от x 200 длиной `len` толщиной 8 пт; стрелка в конце, в начале — `start`.
fn arrowed_line(dash: DashStyle, len: f64, start: LineEnd) -> image::RgbaImage {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let mut line = SlideObject::shape(Frame::new(200.0, 500.0, len, 0.0), ShapeGeometry::line(start, LineEnd::Arrow, None), Fill::None);
    let ObjectContent::Shape(s) = &mut line.content else { unreachable!() };
    s.stroke = Some(Stroke { color: Color::BLACK, width: 8.0, dash });
    slide.objects.push(line);
    let scene = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());
    image::load_from_memory(&rasterize_png(&scene, &MediaLibrary::default(), fonts(), 1920).unwrap()).unwrap().to_rgba8()
}

#[test]
fn arrow_heads_on_brushes_grow_like_keynote() {
    // Кадр s71, линия 8 пт: у сплошной стрелка 38 пт, у кистей Keynote — перьевая 63, перо 53, мел 69.
    let solid = head_height(DashStyle::Solid);
    for (d, keynote) in [(DashStyle::Brush, 63), (DashStyle::Pen, 53), (DashStyle::Chalk, 69)] {
        let h = head_height(d);
        assert!(h.abs_diff(keynote) <= 6, "{d:?}: стрелка {h}, у Keynote {keynote} (сплошная {solid})");
    }
}

#[test]
fn brush_does_not_stick_out_of_the_arrow_tip() {
    // У Keynote линия уходит под наконечник: у острия видна только стрелка.
    for d in [DashStyle::Chalk, DashStyle::Brush, DashStyle::Calligraphy, DashStyle::DryBrush, DashStyle::Pen] {
        let img = arrowed(d);
        for x in [196, 202, 798, 804] {
            let t = (470..530).filter(|&y| dark(&img, x, y)).count();
            assert!(t <= 4, "{d:?}: у острия x {x} толщина {t}");
        }
    }
}

#[test]
fn short_brush_line_hides_under_its_arrow() {
    // Кадр Keynote s75: линия 40 пт короче стрелки — она целиком под наконечником, у острия только стрелка.
    // Наконечник от длины линии не зависит: у острия (x 225–240) столбцы те же, что у линии 30 пт
    // со сдвигом на 10; торчащий мазок этот профиль меняет.
    for d in [DashStyle::Chalk, DashStyle::Brush, DashStyle::DryBrush, DashStyle::Pen] {
        let (long, short) = (arrowed_line(d, 40.0, LineEnd::None), arrowed_line(d, 30.0, LineEnd::None));
        let a: Vec<u32> = (225..=240).map(|x| thickness(&long, x)).collect();
        let b: Vec<u32> = (215..=230).map(|x| thickness(&short, x)).collect();
        assert_eq!(a, b, "{d:?}: мазок торчит из-под стрелки");
    }
}

#[test]
fn brush_heads_are_drawn_with_the_brush() {
    // Кадр Keynote s75: наконечник перьевой кисти и пера — скруглённый, острие не острое;
    // у мела и сухой кисти внутри наконечника зерно — светлые точки.
    for d in [DashStyle::Brush, DashStyle::Pen] {
        let img = arrowed_line(d, 40.0, LineEnd::None);
        let tip = (200..260).filter(|&x| dark(&img, x, 500)).max().unwrap();
        assert!(tip <= 237, "{d:?}: острие до x {tip}, у Keynote скруглено");
    }
    for d in [DashStyle::Chalk, DashStyle::DryBrush] {
        let img = arrowed_line(d, 40.0, LineEnd::None);
        let first = (150..240).find(|&x| dark(&img, x, 500)).unwrap();
        let light = (first + 3..236).flat_map(|x| (494..=506).map(move |y| (x, y))).filter(|&(x, y)| !dark(&img, x, y)).count();
        assert!(light >= 6, "{d:?}: в наконечнике нет зерна ({light} светлых точек)");
    }
}

#[test]
fn short_pen_line_has_no_drop_behind_its_arrow() {
    // Кадр Keynote s75: у пера короче наконечника капли у основания стрелки нет.
    let img = arrowed_line(DashStyle::Pen, 40.0, LineEnd::None);
    let solid_base = (150..240).find(|&x| dark(&img, x, 500)).unwrap();
    let hump = (150..240).find(|&x| thickness(&img, x) > 0).unwrap();
    assert!(hump + 2 >= solid_base && thickness(&img, solid_base) > 20, "капля у основания: тёмное с x {hump}, наконечник с {solid_base}");
}
