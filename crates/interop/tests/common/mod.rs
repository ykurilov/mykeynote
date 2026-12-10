//! Общие для тестов PPTX: образцовый документ и сравнение «по существу».
#![allow(dead_code)]

use std::sync::Arc;

use mk_model::*;

pub fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([rgb[0], rgb[1].wrapping_add((x + y) as u8), rgb[2], 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn run(text: &str, style: CharStyle) -> TextRun {
    TextRun { text: text.into(), style, ..Default::default() }
}

fn placeholder_from(layout: &Layout, kind: PlaceholderKind, text: &str) -> SlideObject {
    let mut o = layout.placeholders().find(|o| o.placeholder == Some(kind)).unwrap().clone();
    o.id = ObjectId::random();
    o.text_content_mut().unwrap().body = TextBody::plain(text);
    o
}

/// Документ, в котором есть всё, что умеет экспорт.
pub fn sample_document() -> Document {
    let theme = mk_themes::default_theme();
    let mut media = MediaLibrary::default();
    let photo = media.insert(png(64, 32, [200, 40, 40]), "image/png", Some((64, 32)));
    let texture = media.insert(png(16, 16, [20, 40, 200]), "image/png", Some((16, 16)));

    // 1. Титульный
    let title_layout = theme.layout(&"title".into()).unwrap();
    let mut s1 = Slide::new("title".into());
    s1.objects.push(placeholder_from(title_layout, PlaceholderKind::Title, "Итоги года"));
    s1.objects.push(placeholder_from(title_layout, PlaceholderKind::Subtitle, "Отдел продаж & партнёры"));
    s1.notes = "Поздороваться.\nРассказать про план.".into();
    s1.transition = Some(Transition { effect: TransitionEffect::Dissolve, duration_ms: 700, trigger: TransitionTrigger::Automatic { delay_ms: 3000 } });

    // 2. Заголовок и список
    let tb = theme.layout(&"title-body".into()).unwrap();
    let mut s2 = Slide::new("title-body".into());
    s2.objects.push(placeholder_from(tb, PlaceholderKind::Title, "План"));
    let mut body = placeholder_from(tb, PlaceholderKind::Body, "");
    {
        let t = body.text_content_mut().unwrap();
        let bold = CharStyle { bold: Some(true), color: Some(Color::rgb(0xff, 0x45, 0x3a)), ..Default::default() };
        let fancy = CharStyle { italic: Some(true), underline: Some(true), strikethrough: Some(true), font_size: Some(30.0), letter_spacing: Some(2.0), font_family: Some("Georgia".into()), ..Default::default() };
        t.body.paragraphs = vec![
            Paragraph { runs: vec![run("Первое ", CharStyle::default()), run("важное", bold)], ..Default::default() },
            Paragraph { runs: vec![run("Подпункт", fancy)], level: 1, ..Default::default() },
            Paragraph {
                runs: vec![run("Шаг один", CharStyle::default())],
                style: ParagraphStyle { bullet: Some(Bullet::Numbered { start: 3, format: ListNumberFormat { kind: NumberKind::UpperAlpha, wrap: NumberWrap::Parens }, tiered: true, restart: false }), align: Some(TextAlign::Center), line_spacing: Some(1.5), space_before: Some(10.0), space_after: Some(20.0), ..Default::default() },
                level: 0,
            },
            Paragraph {
                runs: vec![run("Шаг два", CharStyle::default())],
                style: ParagraphStyle { bullet: Some(Bullet::Numbered { start: 3, format: ListNumberFormat { kind: NumberKind::LowerRoman, wrap: NumberWrap::Paren }, tiered: false, restart: true }), align: Some(TextAlign::Right), ..Default::default() },
                level: 0,
            },
            Paragraph { runs: vec![run("Без маркера", CharStyle::default())], style: ParagraphStyle { bullet: Some(Bullet::None), align: Some(TextAlign::Justify), ..Default::default() }, level: 2 },
            Paragraph { runs: vec![run("Стрелка", CharStyle::default())], style: ParagraphStyle { bullet: Some(Bullet::Char { char: "→".into() }), bullet_color: Some(Color::rgb(0x12, 0x34, 0x56)), bullet_size: Some(1.5), bullet_shift: Some(-4.0), indent_per_level: Some(60.0), list_style: Some("Пункт".into()), ..Default::default() }, level: 1 },
            Paragraph {
                runs: vec![
                    run("Средний ", CharStyle { font_weight: Some(500), ..Default::default() }),
                    run("Выше ", CharStyle { baseline_shift: Some(6.0), ..Default::default() }),
                    run("ВСЕ ", CharStyle { capitalization: Some(Capitalization::AllCaps), ..Default::default() }),
                    run("капитель", CharStyle { capitalization: Some(Capitalization::SmallCaps), ..Default::default() }),
                ],
                style: ParagraphStyle {
                    bullet: Some(Bullet::None),
                    line_spacing_rule: Some(LineSpacingRule::Exactly),
                    line_spacing: Some(40.0),
                    left_indent: Some(30.0),
                    first_line_indent: Some(20.0),
                    right_indent: Some(15.0),
                    ..Default::default()
                },
                level: 0,
            },
            Paragraph {
                runs: vec![run("Маркер с отступами", CharStyle::default())],
                style: ParagraphStyle { bullet: Some(Bullet::Char { char: "•".into() }), bullet_indent: Some(12.0), text_indent: Some(30.0), ..Default::default() },
                level: 0,
            },
        ];
        t.autofit = AutoFit::ShrinkText;
        t.columns = 2;
        t.column_gap = 24.0;
    }
    let body_id = body.id.clone();
    s2.objects.push(body);
    s2.skipped = true;
    s2.background = Some(Fill::LinearGradient {
        angle: 45.0,
        stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 255, 255) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0xcc, 0xdd, 0xff) }],
    });
    s2.transition = Some(Transition { effect: TransitionEffect::Push { direction: Direction::Left }, duration_ms: 1000, trigger: TransitionTrigger::OnClick });
    s2.builds = vec![Build {
        id: BuildId::random(),
        object: body_id,
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery: BuildDelivery::ByParagraph,
        range: None,
        text_animation: None,
    }];

    // 3. Фигуры, картинки, таблица
    let mut s3 = Slide::new("blank".into());
    s3.background = Some(Fill::Image { media: texture.clone(), fit: ImageFit::Tile, scale: Some(0.5), tint: None });
    let mut rect = SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(0x0a, 0x84, 0xff)));
    if let ObjectContent::Shape(s) = &mut rect.content {
        s.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 4.0, dash: DashStyle::Dash });
        let mut t = TextContent::new(TextRole::Label, "В фигуре");
        t.vertical_align = VerticalAlign::Middle;
        t.paragraph_style.align = Some(TextAlign::Center);
        t.insets = Insets { top: 4.0, right: 10.0, bottom: 6.0, left: 12.0 };
        s.text = Some(t);
    }
    let rounded = SlideObject::shape(Frame::new(450.0, 100.0, 300.0, 200.0), ShapeGeometry::RoundedRectangle { corner_radius: 40.0 }, Fill::solid(Color::rgba(0x30, 0xd1, 0x58, 0x80)));
    let mut ellipse = SlideObject::shape(Frame::new(800.0, 100.0, 200.0, 200.0), ShapeGeometry::Ellipse, Fill::solid(Color::rgb(0xff, 0x9f, 0x0a)));
    ellipse.frame.rotation = 30.0;
    ellipse.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 0x66), 6.0, 8.0, 12.0));
    let triangle = SlideObject::shape(Frame::new(1050.0, 100.0, 200.0, 150.0), ShapeGeometry::Triangle, Fill::solid(Color::rgb(0xbf, 0x5a, 0xf2)));
    let diamond = SlideObject::shape(Frame::new(1300.0, 100.0, 150.0, 200.0), ShapeGeometry::Diamond, Fill::RadialGradient {
        stops: vec![
            GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(0xff, 0xff, 0xff) },
            GradientStop { midpoint: None, offset: 0.4, color: Color::rgb(0x64, 0xd2, 0xff) },
            GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0x00, 0x30, 0x80) },
        ],
    });
    let hexagon = SlideObject::shape(Frame::new(100.0, 350.0, 200.0, 200.0), ShapeGeometry::Polygon { sides: 6 }, Fill::solid(Color::rgb(10, 10, 10)));
    let star = SlideObject::shape(Frame::new(350.0, 350.0, 200.0, 200.0), ShapeGeometry::Star { points: 5, inner_ratio: 0.45 }, Fill::solid(Color::rgb(250, 200, 0)));
    let arrow = SlideObject::shape(Frame::new(600.0, 350.0, 300.0, 120.0), ShapeGeometry::Arrow, Fill::LinearGradient {
        angle: 90.0,
        stops: vec![GradientStop { midpoint: None, offset: 0.0, color: Color::rgb(255, 0, 0) }, GradientStop { midpoint: None, offset: 0.5, color: Color::rgb(0, 255, 0) }, GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0, 0, 255) }],
    });
    let mut line = SlideObject::shape(Frame::new(950.0, 400.0, 300.0, 0.0), ShapeGeometry::Line { arrow_start: false, arrow_end: true, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }, Fill::None);
    line.frame.rotation = 20.0;
    if let ObjectContent::Shape(s) = &mut line.content {
        s.stroke = Some(Stroke { color: Color::rgb(0x1d, 0x1d, 0x1f), width: 3.0, dash: DashStyle::Dot });
    }
    let path = SlideObject::shape(Frame::new(1300.0, 350.0, 200.0, 200.0), ShapeGeometry::path("M 0 1 L 0.5 0 L 1 1 C 0.7 0.6 0.3 0.6 0 1 Z"), Fill::solid(Color::rgb(0x33, 0x66, 0x99)));
    let mut image = SlideObject::image(Frame::new(100.0, 600.0, 320.0, 160.0), photo.clone());
    if let ObjectContent::Image(i) = &mut image.content {
        i.crop = Some(Crop { left: 0.1, top: 0.05, right: 0.2, bottom: 0.0 });
        i.description = "Красная картинка".into();
        i.stroke = Some(Stroke { color: Color::rgb(0, 0, 0), width: 2.0, dash: DashStyle::Solid });
    }
    image.opacity = 0.8;
    let filled = SlideObject::shape(Frame::new(450.0, 600.0, 200.0, 200.0), ShapeGeometry::Ellipse, Fill::Image { media: photo.clone(), fit: ImageFit::Original, scale: Some(1.5), tint: Some(Color::rgba(0x10, 0x20, 0x30, 0x80)) });
    let mut text_box = SlideObject::text(Frame::new(700.0, 600.0, 400.0, 100.0), TextContent::new(TextRole::Caption, "Подпись <в> \"кавычках\""));
    if let ObjectContent::Text(t) = &mut text_box.content {
        t.fill = Fill::solid(Color::rgb(0xee, 0xee, 0xee));
        t.text.vertical_align = VerticalAlign::Bottom;
        t.text.autofit = AutoFit::GrowHeight;
    }
    text_box.name = Some("Подпись".into());
    let c = |t: &str| TableCell::new(t);
    let mut merged = c("Объединённая");
    merged.col_span = 2;
    merged.fill = Fill::solid(Color::rgb(0xdd, 0xee, 0xff));
    let mut tall = c("Высокая");
    tall.row_span = 2;
    let mut money = c("1500");
    money.format = Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true });
    money.borders = Some(CellBorders { right: Some(Stroke { color: Color::rgb(0x00, 0x99, 0x00), width: 4.0, dash: DashStyle::Dash }), ..Default::default() });
    let mut hot = c("42");
    hot.highlights = vec![HighlightRule { condition: HighlightCondition::GreaterThan { value: 10.0 }, fill: Some(Color::rgb(0xff, 0xee, 0x00)), text_color: None, bold: false, italic: true }];
    let table = SlideObject::new(
        Frame::new(1150.0, 600.0, 600.0, 320.0),
        ObjectContent::Table(TableObject {
            columns: vec![200.0, 250.0, 150.0],
            rows: vec![
                TableRow { height: 80.0, cells: vec![merged, c("Ц")] },
                TableRow { height: 80.0, cells: vec![tall, money, hot] },
                // Высокая ячейка — в пределах тела: край ячейки в PPTX один на все её строки,
                // а разделитель столбца-заголовка в теле и линия итогов — разные.
                TableRow { height: 80.0, cells: vec![c("C"), c("D")] },
                TableRow { height: 80.0, cells: vec![c("E"), c("F"), c("G")] },
            ],
            border: Some(Stroke { color: Color::rgb(0x88, 0x88, 0x88), width: 1.5, dash: DashStyle::Solid }),
            header_rows: 1,
            header_columns: 1,
            footer_rows: 1,
            gridlines: Some(TableGridlines { body_vertical: false, ..Default::default() }),
            look: Some(TableLook {
                footer_fill: Fill::solid(Color::rgb(0x33, 0x44, 0x55)),
                header_text_color: Some(Color::rgb(0x11, 0x22, 0x33)),
                separator: Some(Stroke { color: Color::rgb(0xcc, 0x00, 0x00), width: 3.0, dash: DashStyle::Solid }),
                ..Default::default()
            }),
            ..TableObject::new(Vec::new(), Vec::new())
        }),
    );
    let ids: Vec<ObjectId> = [&rect, &ellipse, &image, &text_box].iter().map(|o| o.id.clone()).collect();
    s3.objects = vec![rect, rounded, ellipse, triangle, diamond, hexagon, star, arrow, line, path, image, filled, text_box, table];
    let b = |object: &ObjectId, phase, effect, trigger| Build { id: BuildId::random(), object: object.clone(), phase, effect, trigger, duration_ms: 600, delivery: BuildDelivery::AllAtOnce, range: None, text_animation: None };
    s3.builds = vec![
        b(&ids[0], BuildPhase::In, BuildEffect::Appear, BuildTrigger::OnClick),
        b(&ids[1], BuildPhase::In, BuildEffect::MoveIn { direction: Direction::Left, bounce: false }, BuildTrigger::WithPrevious),
        b(&ids[2], BuildPhase::In, BuildEffect::Wipe { direction: Direction::Down }, BuildTrigger::AfterPrevious { delay_ms: 250 }),
        b(&ids[3], BuildPhase::In, BuildEffect::Scale, BuildTrigger::OnClick),
        b(&ids[1], BuildPhase::Out, BuildEffect::Iris, BuildTrigger::OnClick),
        b(&ids[0], BuildPhase::Out, BuildEffect::Dissolve, BuildTrigger::OnClick),
    ];
    s3.transition = Some(Transition { effect: TransitionEffect::Wipe { direction: Direction::Up }, duration_ms: 500, trigger: TransitionTrigger::OnClick });

    // 4. Прочие переходы
    let mut slides = vec![s1, s2, s3];
    for effect in [
        TransitionEffect::MoveIn { direction: Direction::Right },
        TransitionEffect::Reveal { direction: Direction::Down },
        TransitionEffect::FadeThroughColor { color: Color::BLACK },
        TransitionEffect::Zoom { motion: ZoomMotion::In, bounce: false },
        TransitionEffect::Cube { direction: Direction::Up, bounce: false },
        TransitionEffect::Flip { direction: Direction::Left, bounce: false },
        TransitionEffect::Iris { inward: false },
        TransitionEffect::Switch,
        TransitionEffect::Swap,
        TransitionEffect::Droplet,
        TransitionEffect::Doors,
        TransitionEffect::Blinds { direction: Direction::Left },
        TransitionEffect::Blinds { direction: Direction::Down },
        TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Object },
        TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Word },
        TransitionEffect::MagicMove { fade_unmatched: true, matching: TextUnit::Character },
    ] {
        let mut s = Slide::from_layout(theme.layout(&"title-only".into()).unwrap());
        s.objects[0].text_content_mut().unwrap().body = TextBody::plain(&format!("{effect:?}"));
        s.transition = Some(Transition { effect, duration_ms: 800, trigger: TransitionTrigger::OnClick });
        slides.push(s);
    }

    let presentation = Presentation {
        title: "Образец".into(),
        slide_size: mk_themes::DEFAULT_SLIDE_SIZE,
        theme: Arc::new(theme),
        slides: slides.into_iter().map(Arc::new).collect(),
        show: ShowSettings::default(),
        view: ViewSettings::default(),
        comment_colors: Default::default(),
        recording: None,
        locale: Default::default(), formula_moment: Default::default(), stock_quotes: Default::default(),
    };
    Document { presentation, media }
}

// ---------- Сравнение по существу ----------

const EPS: f64 = 0.6;

fn close(a: f64, b: f64, eps: f64, what: &str) {
    assert!((a - b).abs() <= eps, "{what}: {a} ≠ {b}");
}

fn color_close(a: Color, b: Color, what: &str) {
    let d = |x: u8, y: u8| (x as i32 - y as i32).abs();
    assert!(d(a.r, b.r) <= 1 && d(a.g, b.g) <= 1 && d(a.b, b.b) <= 1 && d(a.a, b.a) <= 2, "{what}: {} ≠ {}", a.to_hex(), b.to_hex());
}

/// Цвет с учётом прозрачности объекта.
fn with_opacity(c: Color, opacity: f64) -> Color {
    Color { a: (c.a as f64 * opacity).round() as u8, ..c }
}

fn media_bytes<'a>(doc: &'a Document, id: &MediaId) -> &'a [u8] {
    &doc.media.get(id).unwrap_or_else(|| panic!("нет медиафайла {id}")).bytes
}

fn fill_eq(a: &Fill, ad: &Document, ao: f64, b: &Fill, bd: &Document, bo: f64, what: &str) {
    match (a, b) {
        (Fill::None, Fill::None) => {}
        (Fill::Solid { color: x }, Fill::Solid { color: y }) => color_close(with_opacity(*x, ao), with_opacity(*y, bo), what),
        (Fill::RadialGradient { stops: sa }, Fill::RadialGradient { stops: sb }) => {
            assert_eq!(sa.len(), sb.len(), "{what}: точки радиального градиента");
            for (x, y) in sa.iter().zip(sb) {
                close(x.offset, y.offset, 0.001, what);
                color_close(with_opacity(x.color, ao), with_opacity(y.color, bo), what);
            }
        }
        (Fill::LinearGradient { angle: aa, stops: sa }, Fill::LinearGradient { angle: ab, stops: sb }) => {
            close(aa.rem_euclid(360.0), ab.rem_euclid(360.0), 0.01, what);
            assert_eq!(sa.len(), sb.len(), "{what}: точки градиента");
            for (x, y) in sa.iter().zip(sb) {
                close(x.offset, y.offset, 0.001, what);
                color_close(with_opacity(x.color, ao), with_opacity(y.color, bo), what);
            }
        }
        (Fill::Image { media: ma, fit: fa, scale: sa, tint: ta }, Fill::Image { media: mb, fit: fb, scale: sb, tint: tb }) => {
            assert_eq!(ta, tb, "{what}: наложение цвета");
            assert_eq!(media_bytes(ad, ma), media_bytes(bd, mb), "{what}: картинка");
            assert_eq!(fa, fb, "{what}: вписывание");
            assert!((sa.unwrap_or(1.0) - sb.unwrap_or(1.0)).abs() < 1e-3, "{what}: масштаб {sa:?} / {sb:?}");
        }
        _ => panic!("{what}: заливки различаются: {a:?} / {b:?}"),
    }
}

fn stroke_eq(a: &Option<Stroke>, ao: f64, b: &Option<Stroke>, bo: f64, what: &str) {
    match (a, b) {
        (None, None) => {}
        (Some(x), Some(y)) => {
            color_close(with_opacity(x.color, ao), with_opacity(y.color, bo), what);
            close(x.width, y.width, 0.01, what);
            assert_eq!(x.dash, y.dash, "{what}: штрих");
        }
        _ => panic!("{what}: обводки различаются: {a:?} / {b:?}"),
    }
}

fn text_eq(a: &TextContent, at: &Theme, ao: f64, b: &TextContent, bt: &Theme, bo: f64, what: &str) {
    assert_eq!(a.body.text(), b.body.text(), "{what}: текст");
    assert_eq!(a.vertical_align, b.vertical_align, "{what}: вертикальное выравнивание");
    assert_eq!(a.autofit, b.autofit, "{what}: автоподбор");
    assert_eq!(a.columns, b.columns, "{what}: колонки");
    close(a.column_gap, b.column_gap, 0.01, &format!("{what}: промежуток колонок"));
    for (x, y) in [(a.insets.top, b.insets.top), (a.insets.left, b.insets.left), (a.insets.right, b.insets.right), (a.insets.bottom, b.insets.bottom)] {
        close(x, y, 0.01, &format!("{what}: отступы"));
    }
    let (ca, cb) = (TextStyleCascade::new(at, a), TextStyleCascade::new(bt, b));
    assert_eq!(a.body.paragraphs.len(), b.body.paragraphs.len(), "{what}: абзацы");
    for (i, (pa, pb)) in a.body.paragraphs.iter().zip(&b.body.paragraphs).enumerate() {
        let w = format!("{what}, абзац {i}");
        assert_eq!(pa.level, pb.level, "{w}: уровень");
        let (sa, sb) = (ca.paragraph(&pa.style), cb.paragraph(&pb.style));
        assert_eq!(sa.align, sb.align, "{w}: выравнивание");
        assert_eq!(sa.bullet, sb.bullet, "{w}: маркер");
        assert_eq!(sa.list_style, sb.list_style, "{w}: стиль списка");
        if !matches!(sa.bullet, Bullet::None) {
            assert_eq!(sa.bullet_color, sb.bullet_color, "{w}: цвет маркера");
            assert_eq!(sa.bullet_size, sb.bullet_size, "{w}: размер маркера");
            assert_eq!(sa.bullet_shift, sb.bullet_shift, "{w}: смещение маркера");
        }
        assert_eq!(sa.line_spacing_rule, sb.line_spacing_rule, "{w}: правило межстрочного");
        close(sa.line_spacing, sb.line_spacing, 0.01, &format!("{w}: межстрочный"));
        // Отступы сравниваем по тому, где окажется маркер и текст: PPTX хранит их суммой.
        let place = |s: &ResolvedParagraphStyle, level: u8, size: f64| {
            let base = f64::from(level) * s.indent_per_level + s.left_indent;
            if matches!(s.bullet, Bullet::None) {
                (base, base + s.first_line_indent, s.right_indent)
            } else {
                let at = base + s.bullet_indent.unwrap_or(0.0);
                (at, at + s.text_indent.unwrap_or(default_text_indent(size)), s.right_indent)
            }
        };
        // Пустой абзац (незаполненный заполнитель) без отрезков текста.
        let size = pa.runs.first().map_or(0.0, |r| ca.text_run(r).font_size);
        let (xa, xb) = (place(&sa, pa.level, size), place(&sb, pb.level, size));
        close(xa.0, xb.0, 0.05, &format!("{w}: левый край/маркер"));
        close(xa.1, xb.1, 0.05, &format!("{w}: текст"));
        close(xa.2, xb.2, 0.05, &format!("{w}: правый отступ"));
        close(sa.space_before, sb.space_before, 0.05, &format!("{w}: до"));
        close(sa.space_after, sb.space_after, 0.05, &format!("{w}: после"));
        if pa.level > 0 {
            close(sa.indent_per_level, sb.indent_per_level, 0.05, &format!("{w}: отступ уровня"));
        }
        let runs = |p: &Paragraph| p.runs.iter().filter(|r| !r.text.is_empty()).cloned().collect::<Vec<_>>();
        let (ra, rb) = (runs(pa), runs(pb));
        assert_eq!(ra.len(), rb.len(), "{w}: куски {ra:?} / {rb:?}");
        for (x, y) in ra.iter().zip(&rb) {
            let (sx, sy) = (ca.text_run(x), cb.text_run(y));
            let wr = format!("{w}, «{}»", x.text);
            assert_eq!(x.text, y.text);
            assert_eq!(sx.font_family, sy.font_family, "{wr}: шрифт");
            close(sx.font_size, sy.font_size, 0.01, &format!("{wr}: кегль"));
            assert_eq!((sx.bold, sx.italic, sx.underline, sx.strikethrough), (sy.bold, sy.italic, sy.underline, sy.strikethrough), "{wr}: начертание");
            color_close(with_opacity(sx.color, ao), with_opacity(sy.color, bo), &format!("{wr}: цвет"));
            close(sx.letter_spacing, sy.letter_spacing, 0.02, &format!("{wr}: разрядка"));
            assert_eq!(sx.font_weight, sy.font_weight, "{wr}: насыщенность");
            close(sx.baseline_shift, sy.baseline_shift, 0.1, &format!("{wr}: смещение"));
            assert_eq!(sx.capitalization, sy.capitalization, "{wr}: регистр");
        }
    }
}

fn line_ends(f: &Frame) -> [(f64, f64); 2] {
    let (cx, cy) = f.center();
    let (s, c) = f.rotation.to_radians().sin_cos();
    let h = f.width / 2.0;
    [(cx - c * h, cy - s * h), (cx + c * h, cy + s * h)]
}

fn object_eq(a: &SlideObject, ad: &Document, b: &SlideObject, bd: &Document, what: &str) {
    let (at, bt) = (&*ad.presentation.theme, &*bd.presentation.theme);
    assert_eq!(a.placeholder, b.placeholder, "{what}: заполнитель");
    // У угловой линии рамка — её габарит, сравнивается целиком.
    let is_line = matches!(&a.content, ObjectContent::Shape(ShapeObject { geometry: ShapeGeometry::Line { elbow: None, .. }, .. }));
    if is_line {
        for (p, q) in line_ends(&a.frame).iter().zip(line_ends(&b.frame)) {
            close(p.0, q.0, EPS, &format!("{what}: конец линии x"));
            close(p.1, q.1, EPS, &format!("{what}: конец линии y"));
        }
    } else {
        close(a.frame.x, b.frame.x, EPS, &format!("{what}: x"));
        close(a.frame.y, b.frame.y, EPS, &format!("{what}: y"));
        close(a.frame.width, b.frame.width, EPS, &format!("{what}: ширина"));
        close(a.frame.height, b.frame.height, EPS, &format!("{what}: высота"));
        close(a.frame.rotation.rem_euclid(360.0), b.frame.rotation.rem_euclid(360.0), 0.01, &format!("{what}: поворот"));
    }
    match (&a.shadow, &b.shadow) {
        (None, None) => {}
        (Some(x), Some(y)) => {
            close(x.offset_x, y.offset_x, 0.05, what);
            close(x.offset_y, y.offset_y, 0.05, what);
            close(x.blur, y.blur, 0.05, what);
            color_close(x.color, y.color, &format!("{what}: тень"));
        }
        _ => panic!("{what}: тени различаются {:?} / {:?}", a.shadow, b.shadow),
    }
    assert_eq!((a.flip_horizontal, a.flip_vertical), (b.flip_horizontal, b.flip_vertical), "{what}: зеркальность");
    match (&a.reflection, &b.reflection) {
        (None, None) => {}
        (Some(x), Some(y)) => close(x.opacity, y.opacity, 0.001, &format!("{what}: отражение")),
        (x, y) => panic!("{what}: отражение {x:?} / {y:?}"),
    }
    let (ao, bo) = (a.opacity, b.opacity);
    match (&a.content, &b.content) {
        (ObjectContent::Group(x), ObjectContent::Group(y)) => {
            assert_eq!(x.objects.len(), y.objects.len(), "{what}: число объектов в группе");
            for (k, (p, q)) in x.objects.iter().zip(&y.objects).enumerate() {
                object_eq(p, ad, q, bd, &format!("{what}, в группе {k}"));
            }
        }
        (ObjectContent::Text(x), ObjectContent::Text(y)) => {
            fill_eq(&x.fill, ad, ao, &y.fill, bd, bo, &format!("{what}: заливка"));
            stroke_eq(&x.stroke, ao, &y.stroke, bo, &format!("{what}: обводка"));
            text_eq(&x.text, at, ao, &y.text, bt, bo, what);
        }
        (ObjectContent::Shape(x), ObjectContent::Shape(y)) => {
            match (&x.geometry, &y.geometry) {
                (ShapeGeometry::RoundedRectangle { corner_radius: r1 }, ShapeGeometry::RoundedRectangle { corner_radius: r2 }) => close(*r1, *r2, EPS, what),
                (ShapeGeometry::Star { points: p1, inner_ratio: i1 }, ShapeGeometry::Star { points: p2, inner_ratio: i2 }) => {
                    assert_eq!(p1, p2);
                    close(*i1, *i2, 0.001, what)
                }
                (ShapeGeometry::Path { d: d1, .. }, ShapeGeometry::Path { d: d2, .. }) => assert_eq!(path_numbers(d1), path_numbers(d2), "{what}: контур"),
                (ShapeGeometry::Line { elbow: Some(e1), .. }, ShapeGeometry::Line { elbow: Some(e2), .. }) => {
                    assert_eq!((e1.start_right, e1.start_bottom, e1.vertical), (e2.start_right, e2.start_bottom, e2.vertical), "{what}: углы угловой линии");
                    close(e1.middle, e2.middle, 0.001, &format!("{what}: место поворота"));
                    assert_eq!(x.geometry.line_ends(), y.geometry.line_ends(), "{what}: концы");
                }
                (ShapeGeometry::Line { elbow: e1, .. }, ShapeGeometry::Line { elbow: e2, .. }) if e1.is_some() != e2.is_some() => panic!("{what}: угловая {e1:?} / {e2:?}"),
                (g1, g2) => assert_eq!(g1, g2, "{what}: геометрия"),
            }
            fill_eq(&x.fill, ad, ao, &y.fill, bd, bo, &format!("{what}: заливка"));
            stroke_eq(&x.stroke, ao, &y.stroke, bo, &format!("{what}: обводка"));
            match (&x.text, &y.text) {
                (Some(p), Some(q)) => text_eq(p, at, ao, q, bt, bo, what),
                (None, None) => {}
                (p, q) => {
                    let empty = |t: &Option<TextContent>| t.as_ref().is_none_or(|t| t.body.is_empty());
                    assert!(empty(p) && empty(q), "{what}: текст в фигуре {p:?} / {q:?}");
                }
            }
        }
        (ObjectContent::Image(x), ObjectContent::Image(y)) => {
            assert_eq!(media_bytes(ad, &x.media), media_bytes(bd, &y.media), "{what}: картинка");
            assert_eq!(x.description, y.description, "{what}: описание");
            close(ao, bo, 0.01, &format!("{what}: прозрачность"));
            let crop = |c: Option<Crop>| c.map(|c| [c.left, c.top, c.right, c.bottom]).unwrap_or_default();
            for (p, q) in crop(x.crop).iter().zip(crop(y.crop)) {
                close(*p, q, 0.0001, &format!("{what}: обрезка"));
            }
            stroke_eq(&x.stroke, 1.0, &y.stroke, 1.0, &format!("{what}: обводка"));
        }
        (ObjectContent::Table(x), ObjectContent::Table(y)) => {
            assert_eq!(x.columns.len(), y.columns.len());
            for (p, q) in x.columns.iter().zip(&y.columns) {
                close(*p, *q, EPS, &format!("{what}: ширина колонки"));
            }
            assert_eq!(x.rows.len(), y.rows.len());
            assert_eq!((x.header_rows, x.header_columns, x.footer_rows), (y.header_rows, y.header_columns, y.footer_rows), "{what}: заголовки и итоги");
            // Линии сравниваются как видны: по каждому отрезку сетки.
            let (lx, ly) = (x.layout(), y.layout());
            let visible = |s: Option<Stroke>| s.filter(|s| s.width > 0.0);
            for row in 0..=x.rows.len() {
                for col in 0..=x.columns.len() {
                    if col < x.columns.len() {
                        let e = TableEdge::Horizontal { row, col };
                        stroke_eq(&visible(x.edge_stroke(&lx, e)), 1.0, &visible(y.edge_stroke(&ly, e)), 1.0, &format!("{what}: линия над {row}:{col}"));
                    }
                    if row < x.rows.len() {
                        let e = TableEdge::Vertical { col, row };
                        stroke_eq(&visible(x.edge_stroke(&lx, e)), 1.0, &visible(y.edge_stroke(&ly, e)), 1.0, &format!("{what}: линия слева от {row}:{col}"));
                    }
                }
            }
            for (r, (p, q)) in x.rows.iter().zip(&y.rows).enumerate() {
                close(p.height, q.height, EPS, &format!("{what}: высота строки"));
                assert_eq!(p.cells.len(), q.cells.len(), "{what}: ячейки строки {r}");
                for (c, (m, n)) in p.cells.iter().zip(&q.cells).enumerate() {
                    let w = format!("{what}: ячейка {r}:{c}");
                    assert_eq!((m.col_span, m.row_span), (n.col_span, n.row_span), "{w}: объединение");
                    // Заливка и текст — как видны: с оформлением, форматом и правилами.
                    let col = lx.places.iter().find(|pl| pl.r == r && pl.index == c).map(|pl| pl.c).unwrap_or(c);
                    fill_eq(&x.effective_fill(&x.values(), r, col, m), ad, 1.0, &y.effective_fill(&y.values(), r, col, n), bd, 1.0, &w);
                    text_eq(&x.effective_text(&x.values(), r, col, m), at, 1.0, &y.effective_text(&y.values(), r, col, n), bt, 1.0, &w);
                }
            }
        }
        (ObjectContent::Chart(x), ObjectContent::Chart(y)) => assert_eq!(x, y, "{what}: диаграмма"),
        _ => panic!("{what}: разные виды объектов"),
    }
}

/// Числа контура, округлённые до 1e-3 (формат записи может отличаться).
pub fn path_numbers(d: &str) -> Vec<i64> {
    d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e'))
        .filter_map(|s| s.parse::<f64>().ok())
        .map(|v| (v * 1000.0).round() as i64)
        .collect()
}

/// Два документа совпадают по существу. Объекты сравниваются по порядку;
/// у слайдов, где у `b` больше объектов (украшения макета), лишние не допускаются.
pub fn assert_same_document(a: &Document, b: &Document) {
    let (pa, pb) = (&a.presentation, &b.presentation);
    close(pa.slide_size.width, pb.slide_size.width, 0.01, "ширина слайда");
    close(pa.slide_size.height, pb.slide_size.height, 0.01, "высота слайда");
    // Фон темы
    fill_eq(&pa.theme.background, a, 1.0, &pb.theme.background, b, 1.0, "фон темы");
    assert_eq!(pa.slides.len(), pb.slides.len(), "число слайдов");
    for (i, (sa, sb)) in pa.slides.iter().zip(&pb.slides).enumerate() {
        let what = format!("слайд {}", i + 1);
        assert_eq!(sa.layout, sb.layout, "{what}: макет");
        assert_eq!(sa.skipped, sb.skipped, "{what}: пропуск");
        assert_eq!(sa.notes, sb.notes, "{what}: заметки");
        assert_eq!(sa.transition, sb.transition, "{what}: переход");
        match (&sa.background, &sb.background) {
            (None, None) => {}
            (Some(x), Some(y)) => fill_eq(x, a, 1.0, y, b, 1.0, &format!("{what}: фон")),
            (x, y) => panic!("{what}: фон {x:?} / {y:?}"),
        }
        assert_eq!(sa.objects.len(), sb.objects.len(), "{what}: число объектов");
        for (j, (oa, ob)) in sa.objects.iter().zip(&sb.objects).enumerate() {
            object_eq(oa, a, ob, b, &format!("{what}, объект {j}"));
        }
        assert_eq!(sa.builds.len(), sb.builds.len(), "{what}: появления");
        for (x, y) in sa.builds.iter().zip(&sb.builds) {
            let ia = sa.object_index(&x.object);
            let ib = sb.object_index(&y.object);
            assert_eq!(ia, ib, "{what}: объект появления");
            assert_eq!((x.phase, &x.effect, &x.trigger, x.duration_ms, x.delivery), (y.phase, &y.effect, &y.trigger, y.duration_ms, y.delivery), "{what}: появление");
        }
    }
}
