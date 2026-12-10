//! Отчёт экспорта: что PowerPoint покажет не так, как мы, — строки для окна «Предупреждения».
//! Правила те же, что у записи PPTX (anim.rs, text.rs, shapes.rs, chart.rs, common.rs).
use mk_model::*;

use super::super::common::line_end_name;

/// Строки «Слайд N: …» по порядку слайдов, без повторов.
pub(crate) fn export_warnings(doc: &Document) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if has_own_list_styles(doc) {
        out.push(OWN_LIST_STYLES.to_string());
    }
    if has_named_text_styles(doc) {
        out.push(NAMED_TEXT_STYLES.to_string());
    }
    if !doc.presentation.theme.style_shortcuts.is_empty() {
        out.push(STYLE_SHORTCUTS.to_string());
    }
    if doc.presentation.slides.iter().any(|s| {
        s.builds.first().is_some_and(|b| {
            matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio)
                && matches!(b.trigger, BuildTrigger::AfterPrevious { .. })
        })
    }) {
        out.push(AFTER_TRANSITION_MEDIA_FIRST.to_string());
    }
    for layout in &doc.presentation.theme.layouts {
        let mut shifted = layout.background.as_ref().is_some_and(shifted_midpoint);
        walk(&layout.objects, &mut |o| shifted |= object_notes(o, &doc.media).iter().any(|n| n == GRADIENT_MIDPOINT));
        if shifted {
            out.push(format!("Макет «{}»: {GRADIENT_MIDPOINT}", layout.name));
        }
    }
    let skipped: Vec<bool> = doc.presentation.slides.iter().map(|s| s.skipped).collect();
    let left_to = crate::pptx::transition_order::left_to(&skipped, doc.presentation.show.loop_show);
    for (i, slide) in doc.presentation.slides.iter().enumerate() {
        let mut found = Vec::new();
        if let Some(t) = &slide.transition {
            found.extend(transition_note(&t.effect));
            if left_to[i].is_none() {
                found.push(if slide.skipped { UNPLAYED_SKIPPED } else { UNPLAYED_LAST }.to_string());
            }
        }
        if matches!(slide.background, Some(Fill::Dynamic { .. })) {
            found.push(DYNAMIC.to_string());
        }
        if slide.background.as_ref().is_some_and(shifted_midpoint) {
            found.push(GRADIENT_MIDPOINT.to_string());
        }
        for b in &slide.builds {
            found.extend(build_note(&b.effect));
            found.extend(chart_build_note(b.delivery));
        }
        walk(&slide.objects, &mut |o| found.extend(object_notes(o, &doc.media)));
        for note in found {
            let line = format!("Слайд {}: {note}", i + 1);
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// В PPTX переход — эффект входа в слайд: с пропущенного и с последнего без повтора показа в слайд не входят.
const UNPLAYED_SKIPPED: &str = "Переход пропущенного слайда PowerPoint не сыграет; MyKeynote его сохранит.";
const UNPLAYED_LAST: &str = "Переход последнего слайда PowerPoint не сыграет без «Повторять слайд-шоу»; MyKeynote его сохранит.";

/// «Границы и фон абзаца» запись PPTX не пишет: у PowerPoint их нет.
const PARAGRAPH_BORDERS: &str = "Границы и фон абзаца в PowerPoint не сохраняются: текст будет без них.";

const LIGATURES: &str = "Лигатуры «Не применять» и «Использовать все» PowerPoint не хранит: там будут обычные.";
/// Насыщенные цвета P3 вне sRGB: в файле — край охвата с тем же оттенком, точное число — в нашей таблице.
pub(crate) const WIDE_COLORS: &str = "Насыщенные цвета, которых нет в sRGB, в PowerPoint и других программах будут чуть бледнее; MyKeynote откроет файл с точными цветами.";

const GRADIENT_MIDPOINT: &str = "Маркер середины градиента записан промежуточными точками.";

/// Середина перехода сдвинута: запись PPTX раскладывает её на промежуточные точки (`resolved_gradient_stops`).
fn shifted_midpoint(fill: &Fill) -> bool {
    match fill {
        Fill::LinearGradient { stops, .. } | Fill::RadialGradient { stops } => {
            mk_model::resolved_gradient_stops(stops).len() != stops.len()
        }
        _ => false,
    }
}

const STYLE_SHORTCUTS: &str = "Клавиши F1–F8 у стилей в PowerPoint не сохраняются.";

const OWN_LIST_STYLES: &str = "Свои стили списков в PowerPoint не хранятся: у абзацев останется вид списка, но не имя стиля.";

/// Запись PPTX хранит у абзаца только имя встроенного стиля списка: тема при чтении — встроенная.
fn has_own_list_styles(doc: &Document) -> bool {
    let builtin = builtin_list_styles();
    let own = |name: &str| !builtin.iter().any(|s| s.name == name);
    if doc.presentation.theme.list_styles.iter().any(|s| own(&s.name)) {
        return true;
    }
    let mut found = false;
    for slide in &doc.presentation.slides {
        walk(&slide.objects, &mut |o| {
            let mut texts: Vec<&TextContent> = o.text_content().into_iter().collect();
            if let ObjectContent::Table(t) = &o.content {
                texts.extend(t.rows.iter().flat_map(|r| r.cells.iter().map(|c| &c.text)));
            }
            found |= texts.iter().any(|t| {
                t.paragraph_style.list_style.as_deref().is_some_and(own) || t.body.paragraphs.iter().any(|p| p.style.list_style.as_deref().is_some_and(own))
            });
        });
    }
    found
}

const NAMED_TEXT_STYLES: &str = "Стили абзацев и символов в PowerPoint не хранятся: текст выглядит так же, но без имени стиля.";

/// Свои стили абзацев темы или ссылки текста на стиль абзаца или символов по имени.
fn has_named_text_styles(doc: &Document) -> bool {
    let theme = &doc.presentation.theme;
    // Стили, которые выводятся из стилей ролей при чтении PPTX (свои или английские, как у Keynote), не теряются.
    let pptx = pptx_paragraph_styles(&theme.text_styles);
    let derived = (theme.paragraph_styles.is_empty() || theme.paragraph_styles == paragraph_styles_from_roles(&theme.text_styles)) && theme.role_style_names.is_empty()
        || (theme.paragraph_styles == pptx.0 && theme.role_style_names == pptx.1);
    if !derived {
        return true;
    }
    let named = |t: &TextContent| {
        t.paragraph_style.style_name.is_some()
            || t.body.paragraphs.iter().any(|p| p.style.style_name.is_some() || p.runs.iter().any(|r| r.char_style_name.is_some()))
    };
    let mut found = false;
    for slide in &doc.presentation.slides {
        walk(&slide.objects, &mut |o| {
            found |= o.text_content().is_some_and(named);
            if let ObjectContent::Table(t) = &o.content {
                found |= t.rows.iter().flat_map(|r| r.cells.iter()).any(|c| named(&c.text));
            }
        });
    }
    found
}

const DYNAMIC: &str = "Динамический фон в PowerPoint — неподвижная картинка.";
/// Обычная первая анимация «После предыдущей» в PowerPoint и так стартует при открытии слайда,
/// а вот запуск видео/аудио «После перехода» без ведущей сборки может стартовать раньше конца перехода.
const AFTER_TRANSITION_MEDIA_FIRST: &str = "Автозапуск видео и аудио «После перехода» без ведущей сборки в PowerPoint запускается сразу при открытии слайда.";

fn walk(objects: &[SlideObject], f: &mut impl FnMut(&SlideObject)) {
    for o in objects {
        f(o);
        if let ObjectContent::Group(g) = &o.content {
            walk(&g.objects, f);
        }
    }
}

/// Имя кисти обводки, как в списке «Тип линии» Keynote.
fn brush_label(d: DashStyle) -> Option<&'static str> {
    Some(match d {
        DashStyle::Chalk => "Мел",
        DashStyle::Brush => "Перьевая кисть",
        DashStyle::Calligraphy => "Каллиграфия",
        DashStyle::DryBrush => "Сухая кисть",
        DashStyle::Pen => "Перо",
        _ => return None,
    })
}

fn object_notes(o: &SlideObject, media: &MediaLibrary) -> Vec<String> {
    let mut notes = Vec::new();
    let frame = matches!(o.content, ObjectContent::Table(_) | ObjectContent::Chart(_));
    match o.shadow.as_ref().map(|s| s.kind) {
        // У таблицы и диаграммы в PPTX нет места для тени: её видит только MyKeynote.
        Some(_) if frame => notes.push("Тень таблицы и диаграммы в PowerPoint не видна.".into()),
        Some(Some(ShadowKind::Contact { .. })) => notes.push("Контактная тень в PowerPoint — обычная тень, сжатая к нижнему краю.".into()),
        Some(Some(ShadowKind::Curved { .. })) => notes.push("Искривленная тень в PowerPoint — обычная тень вниз, без изгиба.".into()),
        _ => {}
    }
    if o.title.is_some() || o.visible_caption().is_some() {
        notes.push("Заголовок и подпись объекта в PowerPoint — отдельные надписи: при сдвиге объекта там они останутся на месте.".into());
    }
    match &o.content {
        ObjectContent::Video(v) => {
            if !media.contains(&v.media) {
                notes.push("Файл видео отсутствует в документе и не перенесён в PowerPoint.".into());
            }
            if v.repeat == MediaRepeat::LoopBackAndForth {
                notes.push("Повтор «туда-обратно» у видео в PowerPoint заменён обычным повтором по кругу.".into());
            }
        }
        ObjectContent::WebVideo(_) => {
            notes.push("Видео из интернета были преобразованы в изображения со ссылками на исходные видео.".into());
        }
        ObjectContent::LiveVideo(_) => {
            notes.push("Видеотрансляции не поддерживаются в PowerPoint и были заменены заполнителем.".into());
        }
        ObjectContent::Gallery(_) => {
            notes.push("Галереи изображений не поддерживаются в PowerPoint: перенесён только видимый кадр с подписью.".into());
        }
        ObjectContent::Audio(a) => {
            if !media.contains(&a.media) {
                notes.push("Файл аудио отсутствует в документе и не перенесён в PowerPoint.".into());
            }
            if a.repeat == MediaRepeat::LoopBackAndForth {
                notes.push("Повтор «туда-обратно» у аудио в PowerPoint заменён обычным повтором по кругу.".into());
            }
        }
        _ => {}
    }
    if let ObjectContent::Shape(s) = &o.content {
        if let Some((start, end)) = s.geometry.line_ends() {
            for e in [start, end] {
                if let Some(note) = line_end_note(e) {
                    notes.push(note);
                }
            }
        }
        if let Some(name) = s.stroke.as_ref().and_then(|st| brush_label(st.dash)) {
            notes.push(format!("Кисть «{name}» в PowerPoint — сплошная линия."));
        }
        if matches!(s.fill, Fill::Dynamic { .. }) {
            notes.push(DYNAMIC.to_string());
        }
        if s.connection.as_ref().is_some_and(|c| c.start_offset != 0.0 || c.end_offset != 0.0) {
            notes.push("Сдвиг концов соединительной линии PowerPoint не хранит: когда объект сдвинут, линия прижмётся к нему.".into());
        }
    }
    let shifted = match &o.content {
        ObjectContent::Shape(s) => shifted_midpoint(&s.fill),
        ObjectContent::Text(t) => shifted_midpoint(&t.fill),
        ObjectContent::Table(t) => t.rows.iter().flat_map(|r| &r.cells).any(|c| shifted_midpoint(&c.fill)),
        _ => false,
    };
    if shifted {
        notes.push(GRADIENT_MIDPOINT.to_string());
    }
    let mut texts: Vec<&TextContent> = o.text_content().into_iter().collect();
    if let ObjectContent::Table(t) = &o.content {
        texts.extend(t.rows.iter().flat_map(|r| r.cells.iter().map(|c| &c.text)));
    }
    // Стили символов текста: общий и у каждого куска.
    let char_styles = || texts.iter().flat_map(|t| std::iter::once(&t.char_style).chain(t.body.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| &r.style))));
    if char_styles().any(|c| c.ligatures.is_some_and(|l| l != Ligatures::Default)) {
        notes.push(LIGATURES.to_string());
    }
    for name in char_styles().filter_map(|c| c.outline.as_ref().filter(|o| o.on).and_then(|o| brush_label(o.dash))) {
        let note = format!("Кисть «{name}» у контура букв в PowerPoint — сплошная линия.");
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    if texts.iter().any(|t| t.body.paragraphs.iter().any(|p| p.style.line_spacing_rule == Some(LineSpacingRule::AtLeast))) {
        notes.push("Межстрочный интервал «Не менее» в PowerPoint стал «Точно».".into());
    }
    let decorated = |s: &ParagraphStyle| s.border.is_some() || s.background.is_some_and(|c| c.a > 0);
    if texts.iter().any(|t| decorated(&t.paragraph_style) || t.body.paragraphs.iter().any(|p| decorated(&p.style))) {
        notes.push(PARAGRAPH_BORDERS.to_string());
    }
    // Запись PPTX: многоуровневость и «Начать с:» — только в нашем расширении, startAt не меньше 1.
    // «Начать с:» теряется, только если без него номера пошли бы иначе: у списка из pptx он
    // стоит на каждом абзаце (так его читает Keynote), а номера те же.
    let numbering_lost = |b: &Option<Bullet>| matches!(b, Some(Bullet::Numbered { start, tiered, .. }) if *tiered || *start == 0);
    if texts.iter().any(|t| numbering_lost(&t.paragraph_style.bullet) || t.body.paragraphs.iter().any(|p| numbering_lost(&p.style.bullet)) || restart_changes_numbers(t)) {
        notes.push("Многоуровневая нумерация, «Начать с:» и начало с 0 в PowerPoint не хранятся: номера могут пойти иначе.".into());
    }
    if let ObjectContent::Table(t) = &o.content {
        // Запись PPTX отмечает строки заголовков одним флагом firstRow: при чтении это одна строка.
        if t.header_rows > 1 {
            notes.push("PowerPoint хранит только одну строку заголовков: остальные там станут обычными строками.".into());
        }
        if t.rows.iter().flat_map(|r| &r.cells).any(TableCell::is_formula) {
            notes.push("Формулы в ячейках в PowerPoint стали значениями.".into());
        }
        if t.rows.iter().flat_map(|r| &r.cells).any(|c| matches!(c.format, Some(CellFormat::Custom { .. }))) {
            notes.push("Пользовательский формат ячеек в PowerPoint стал готовым текстом.".into());
        }
    }
    if let ObjectContent::Chart(c) = &o.content {
        if super::super::chart::label_places_lost(c) {
            notes.push("Место меток значений диаграммы в PowerPoint другое: у линий нет «Сверху», у областей места нет, у накопления нет «Снаружи».".into());
        }
        if (0..c.series.len()).any(|s| matches!(c.series_kind(s), ChartKind::Area | ChartKind::StackedArea) && c.series[s].line_symbol() != DataSymbol::None) {
            notes.push("Символы данных у областей в PowerPoint пропали: у площадной там нет символов.".into());
        }
        if c.kind.round() && c.segments.as_ref().is_some_and(|g| g.names || g.values) {
            notes.push("Расстояние меток долей от центра и их места (отход налезающих меток наружу, обрезку по краю круга) PowerPoint не хранит: метки там встанут иначе.".into());
        }
        if let Some(g) = c.segments.as_ref().filter(|g| c.kind.round() && (g.names || g.values) && g.leader.show) {
            if g.leader.kind == LeaderKind::Angled || g.leader.start != LineEnd::None || g.leader.end != LineEnd::None {
                notes.push("«Косые» линии выноски и их концы PowerPoint не хранит: там линии выноски прямые без концов.".into());
            }
        }
        if !c.kind.round() {
            let (v, k) = (&c.axes.value, &c.axes.category);
            let mut lost = Vec::new();
            if !v.reference_lines.is_empty() {
                lost.push("«Базовые линии»");
            }
            if (v.gridlines && v.grid.shadow) || (v.minor_gridlines && v.minor_grid.shadow) || (k.gridlines && k.grid.shadow) {
                lost.push("«Тень» линий сетки");
            }
            if !v.show_min {
                lost.push("«Показывать минимальное значение»");
            }
            if k.series_names {
                lost.push("«Названия серий» под столбцами");
            }
            if !lost.is_empty() {
                notes.push(format!("{} осей диаграммы PowerPoint не хранит: там их не будет.", lost.join(", ")));
            }
        }
        if c.series.iter().any(|s| s.symbol == Some(DataSymbol::TriangleDown)) {
            notes.push("Символ точек «Треугольник вниз» в PowerPoint — обычный треугольник.".into());
        }
    }
    notes
}

fn line_end_note(e: LineEnd) -> Option<String> {
    let (pptx, exact) = line_end_name(e);
    if exact {
        return None;
    }
    let ours = match e {
        LineEnd::OpenCircle => "Пустой круг",
        LineEnd::Square => "Квадрат",
        LineEnd::OpenSquare => "Пустой квадрат",
        LineEnd::InvertedArrow => "Обратная стрелка",
        LineEnd::Bar => "Черта",
        _ => return None,
    };
    Some(match pptx {
        "none" => format!("Конец линии «{ours}» в PowerPoint убран."),
        "diamond" => format!("Конец линии «{ours}» в PowerPoint заменён на «Ромб»."),
        "oval" => format!("Конец линии «{ours}» в PowerPoint заменён на «Круг»."),
        _ => format!("Конец линии «{ours}» в PowerPoint заменён на «Стрелка»."),
    })
}

fn transition_note(e: &TransitionEffect) -> Option<String> {
    let name = match e {
        TransitionEffect::Swing => "Качели",
        TransitionEffect::Revolve { .. } => "Вращение",
        TransitionEffect::Fall => "Падение",
        TransitionEffect::Twirl => "Кружение",
        TransitionEffect::FadeAndMove { .. } => "Выцветание и перемещение",
        TransitionEffect::Clothesline { .. } => "Бельевая веревка",
        TransitionEffect::Confetti { .. } => "Конфетти",
        TransitionEffect::Grid { .. } => "Сетка",
        TransitionEffect::Twist { .. } => "Кручение",
        TransitionEffect::PageFlip { .. } => "Перелистывание",
        TransitionEffect::RevolvingDoor { .. } => "Дверь-вертушка",
        TransitionEffect::Flop { .. } => "Зеркальное отображение",
        TransitionEffect::Reflection { .. } => "Отражение",
        TransitionEffect::Swoosh { .. } => "Со свистом",
        TransitionEffect::Mosaic { .. } => "Мозаика",
        TransitionEffect::ColorPlanes { .. } => "Цветовые плоскости",
        TransitionEffect::FadeThroughColor { color } if (color.r, color.g, color.b) != (0, 0, 0) => {
            return Some("Переход «Наплыв цветом» в PowerPoint идёт через чёрный.".into());
        }
        TransitionEffect::Drop => return Some("Переход «Сброс» в PowerPoint заменён наездом сверху.".into()),
        TransitionEffect::Cube { bounce: true, .. } => return Some("Переход «Куб» в PowerPoint без «Отскока».".into()),
        TransitionEffect::Flip { bounce: true, .. } => return Some("Переход «Зеркально» в PowerPoint без «Отскока».".into()),
        TransitionEffect::Zoom { motion, bounce } => {
            let turn = match motion {
                mk_model::ZoomMotion::Up => Some("Вверх"),
                mk_model::ZoomMotion::Down => Some("Вниз"),
                _ => None,
            };
            return match (turn, bounce) {
                (Some(t), false) => Some(format!("Переход «Масштаб» «{t}» в PowerPoint станет «Наружу».")),
                (Some(t), true) => Some(format!("Переход «Масштаб» «{t}» в PowerPoint станет «Наружу» и без «Отскока».")),
                (None, true) => Some("Переход «Масштаб» в PowerPoint без «Отскока».".into()),
                (None, false) => None,
            };
        }
        TransitionEffect::Iris { inward: true } => {
            return Some("Переход «Диафрагма» «Внутрь» в PowerPoint раскрывается наружу.".into());
        }
        _ => return None,
    };
    Some(format!("Переход «{name}» в PowerPoint заменён «Растворением»."))
}

fn build_note(e: &BuildEffect) -> Option<String> {
    if let BuildEffect::Keyboard { cursor: true, .. } = e {
        return Some("Анимация «Клавиатура» в PowerPoint заменена «Масштабом», курсор не переносится.".into());
    }
    // У жалюзи PowerPoint только ось: «Слева направо» вернётся «Справа налево», «Снизу вверх» — «Сверху вниз».
    if let BuildEffect::Blinds { direction } = e {
        return match direction {
            mk_model::Direction::Right => Some("Анимация «Жалюзи» «Слева направо» в PowerPoint станет «Справа налево»: направление полос там не хранится.".into()),
            mk_model::Direction::Up => Some("Анимация «Жалюзи» «Снизу вверх» в PowerPoint станет «Сверху вниз»: направление полос там не хранится.".into()),
            _ => None,
        };
    }
    if let BuildEffect::MoveIn { bounce: true, .. } = e {
        return Some("Анимация «Смещение внутрь» в PowerPoint без «Отскока».".into());
    }
    if let BuildEffect::Drift { .. } = e {
        return Some("Анимация «Дрейф» в PowerPoint заменена «Вылетом»: объект остаётся на слайде, а не уплывает.".into());
    }
    let (name, instead) = match e {
        BuildEffect::Pivot => ("Вращение", "Растворением"),
        BuildEffect::Blur => ("Размывание", "Растворением"),
        BuildEffect::Spin => ("Кручение", "Растворением"),
        BuildEffect::Flash => ("Вспышка", "Растворением"),
        BuildEffect::Expand => ("Расширение", "Масштабом"),
        BuildEffect::Twirl => ("Кружение", "Масштабом"),
        BuildEffect::FadeAndScale => ("Выцветание и масштаб", "Масштабом"),
        BuildEffect::Compress => ("Компрессия", "Масштабом"),
        BuildEffect::Squish => ("Сдавливание", "Масштабом"),
        BuildEffect::BounceIn => ("Отскок", "Масштабом"),
        BuildEffect::Drop => ("Сброс", "Вылетом"),
        BuildEffect::FadeAndMove { .. } => ("Выцветание и перемещение", "Вылетом"),
        BuildEffect::Skid { .. } => ("Занос", "Вылетом"),
        BuildEffect::DriftAndScale { .. } => ("Дрейф и масштабирование", "Вылетом"),
        BuildEffect::FlyIn { .. } => ("Прилет", "Вылетом"),
        BuildEffect::ScaleBig => ("Масштаб (крупно)", "Масштабом"),
        BuildEffect::Swoosh { .. } => ("Со свистом", "Масштабом"),
        BuildEffect::Orbital => ("По кругу", "Масштабом"),
        BuildEffect::Mirror { .. } => ("Зеркально", "Растворением"),
        BuildEffect::Cube { .. } => ("Куб", "Растворением"),
        BuildEffect::LineDraw { .. } => ("Прорисовка линии", "Растворением"),
        BuildEffect::SpinAndScale { .. } => ("Кручение и масштабирование", "Масштабом"),
        BuildEffect::Keyboard { .. } => ("Клавиатура", "Масштабом"),
        BuildEffect::Shimmer => ("Мерцание", "Растворением"),
        BuildEffect::Sparkle { .. } => ("Сверкание", "Стиранием"),
        // Как action_preset: эти акценты PowerPoint показывает «Пульсацией».
        BuildEffect::Emphasis { kind: Emphasis::Bounce } => ("Отскок", "Пульсацией"),
        BuildEffect::Emphasis { kind: Emphasis::Flip } => ("Зеркально", "Пульсацией"),
        BuildEffect::Emphasis { kind: Emphasis::Pop } => ("Расширение", "Пульсацией"),
        _ => return None,
    };
    Some(format!("Анимация «{name}» в PowerPoint заменена «{instead}»."))
}

/// Сборку диаграммы по частям запись PPTX передаёт сборкой целиком.
fn chart_build_note(d: BuildDelivery) -> Option<String> {
    let name = match d {
        BuildDelivery::BackgroundFirst => "Сначала фон",
        BuildDelivery::BySeries => "По сериям",
        BuildDelivery::ByCategory => "По наборам",
        BuildDelivery::BySeriesElement => "По элементу в серии",
        BuildDelivery::ByCategoryElement => "По элементу в наборе",
        BuildDelivery::BySegment => "По сегментам",
        _ => return None,
    };
    Some(format!("Сборка диаграммы «{name}» в PowerPoint идёт целиком."))
}

/// Пошли бы номера текста иначе без «Начать с:» — так их считает PowerPoint.
fn restart_changes_numbers(t: &TextContent) -> bool {
    let bullets = || t.body.paragraphs.iter().map(|p| (p.style.bullet.as_ref().or(t.paragraph_style.bullet.as_ref()), p.level as usize));
    if !bullets().any(|(b, _)| matches!(b, Some(Bullet::Numbered { restart: true, .. }))) {
        return false;
    }
    let (mut own, mut plain) = (ListCounter::default(), ListCounter::default());
    bullets().any(|(b, level)| {
        let b = b.cloned().unwrap_or(Bullet::None);
        let without = match &b {
            Bullet::Numbered { start, format, tiered, .. } => Bullet::Numbered { start: *start, format: *format, tiered: *tiered, restart: false },
            other => other.clone(),
        };
        own.label(&b, level) != plain.label(&without, level)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_with(style: CharStyle) -> SlideObject {
        let mut c = TextContent::new(TextRole::Body, "Текст");
        c.char_style = style;
        SlideObject::text(Frame::new(0.0, 0.0, 100.0, 50.0), c)
    }

    #[test]
    fn ligatures_other_than_default_are_reported() {
        let empty = MediaLibrary::default();
        for (l, reported) in [(None, false), (Some(Ligatures::Default), false), (Some(Ligatures::None), true), (Some(Ligatures::All), true)] {
            let notes = object_notes(&text_with(CharStyle { ligatures: l, ..Default::default() }), &empty);
            assert_eq!(notes.iter().any(|n| n == LIGATURES), reported, "{l:?}: {notes:?}");
        }
    }

    #[test]
    fn paragraph_borders_and_background_are_reported() {
        let empty = MediaLibrary::default();
        let mut c = TextContent::new(TextRole::Body, "Текст");
        let plain = object_notes(&SlideObject::text(Frame::new(0.0, 0.0, 100.0, 50.0), c.clone()), &empty);
        assert!(!plain.iter().any(|n| n == PARAGRAPH_BORDERS), "{plain:?}");
        c.body.paragraphs[0].style.background = Some(Color::rgb(60, 136, 230));
        let notes = object_notes(&SlideObject::text(Frame::new(0.0, 0.0, 100.0, 50.0), c.clone()), &empty);
        assert!(notes.iter().any(|n| n == PARAGRAPH_BORDERS), "фон: {notes:?}");
        c.body.paragraphs[0].style.background = None;
        c.paragraph_style.border = Some(ParagraphBorder::default());
        let notes = object_notes(&SlideObject::text(Frame::new(0.0, 0.0, 100.0, 50.0), c), &empty);
        assert!(notes.iter().any(|n| n == PARAGRAPH_BORDERS), "граница: {notes:?}");
    }

    #[test]
    fn brush_outline_of_letters_is_reported() {
        let empty = MediaLibrary::default();
        let brush = DashStyle::Chalk;
        let notes = object_notes(&text_with(CharStyle { outline: Some(TextOutline { on: true, dash: brush, ..Default::default() }), ..Default::default() }), &empty);
        assert!(notes.iter().any(|n| n.contains("у контура букв")), "{notes:?}");
        let notes = object_notes(&text_with(CharStyle { outline: Some(TextOutline { on: true, ..Default::default() }), ..Default::default() }), &empty);
        assert!(!notes.iter().any(|n| n.contains("у контура букв")), "{notes:?}");
    }

    /// «Отскок» и «Внутрь» PowerPoint не хранит: строка в отчёте есть ровно тогда, когда они включены.
    #[test]
    fn bounce_and_inward_iris_are_reported_only_when_on() {
        use mk_model::Direction;
        for bounce in [true, false] {
            let cube = transition_note(&TransitionEffect::Cube { direction: Direction::Left, bounce });
            assert_eq!(cube.as_deref() == Some("Переход «Куб» в PowerPoint без «Отскока»."), bounce, "{cube:?}");
            let flip = transition_note(&TransitionEffect::Flip { direction: Direction::Left, bounce });
            assert_eq!(flip.as_deref() == Some("Переход «Зеркально» в PowerPoint без «Отскока»."), bounce, "{flip:?}");
            let move_in = build_note(&BuildEffect::MoveIn { direction: Direction::Right, bounce });
            assert_eq!(move_in.as_deref() == Some("Анимация «Смещение внутрь» в PowerPoint без «Отскока»."), bounce, "{move_in:?}");
        }
        assert_eq!(
            transition_note(&TransitionEffect::Iris { inward: true }).as_deref(),
            Some("Переход «Диафрагма» «Внутрь» в PowerPoint раскрывается наружу.")
        );
        assert_eq!(transition_note(&TransitionEffect::Iris { inward: false }), None);
    }

    /// «Бельевой веревки», «Конфетти» и «Сетки» в PowerPoint нет: растворение попадает в отчёт; «Капля» уходит «Рябью» без потери.
    #[test]
    fn clothesline_confetti_grid_are_reported_droplet_is_not() {
        use mk_model::Direction;
        for (e, name) in [
            (TransitionEffect::Clothesline { direction: Direction::Left }, "Бельевая веревка"),
            (TransitionEffect::Confetti { gravity: true }, "Конфетти"),
            (TransitionEffect::Grid { direction: Direction::Right }, "Сетка"),
        ] {
            assert_eq!(transition_note(&e), Some(format!("Переход «{name}» в PowerPoint заменён «Растворением».")));
        }
        assert_eq!(transition_note(&TransitionEffect::Droplet), None);
    }

    /// «Двери-вертушки», «Зеркального отображения», «Отражения» и «Со свистом» у PowerPoint нет (K108).
    #[test]
    fn revolving_door_flop_reflection_swoosh_are_reported() {
        use mk_model::{Direction, SwooshFrom};
        for (e, name) in [
            (TransitionEffect::RevolvingDoor { direction: Direction::Left, bounce: true }, "Дверь-вертушка"),
            (TransitionEffect::Flop { direction: Direction::Down }, "Зеркальное отображение"),
            (TransitionEffect::Reflection { direction: Direction::Left }, "Отражение"),
            (TransitionEffect::Swoosh { direction: SwooshFrom::Center }, "Со свистом"),
            (TransitionEffect::Mosaic { direction: Direction::Left }, "Мозаика"),
            (TransitionEffect::ColorPlanes { direction: Direction::Right }, "Цветовые плоскости"),
        ] {
            assert_eq!(transition_note(&e), Some(format!("Переход «{name}» в PowerPoint заменён «Растворением».")));
        }
    }

    /// «Кручения» и «Перелистывания» у PowerPoint нет; «Жалюзи» и «Двери» у него свои.
    #[test]
    fn twist_and_page_flip_are_reported_blinds_and_doors_are_not() {
        use mk_model::Direction;
        assert_eq!(transition_note(&TransitionEffect::Twist { direction: Direction::Right, tilt: 3.3 }), Some("Переход «Кручение» в PowerPoint заменён «Растворением».".into()));
        assert_eq!(transition_note(&TransitionEffect::PageFlip { direction: Direction::Left }), Some("Переход «Перелистывание» в PowerPoint заменён «Растворением».".into()));
        assert_eq!(transition_note(&TransitionEffect::Blinds { direction: Direction::Left }), None);
        assert_eq!(transition_note(&TransitionEffect::Doors), None);
    }

    /// «Масштаб» у PowerPoint только «Внутрь» или «Наружу» и без «Отскока».
    #[test]
    fn zoom_motion_and_bounce_are_reported() {
        use mk_model::ZoomMotion as M;
        let note = |motion, bounce| transition_note(&TransitionEffect::Zoom { motion, bounce });
        assert_eq!(note(M::In, false), None);
        assert_eq!(note(M::Out, false), None);
        assert_eq!(note(M::Up, false).as_deref(), Some("Переход «Масштаб» «Вверх» в PowerPoint станет «Наружу»."));
        assert_eq!(note(M::Down, false).as_deref(), Some("Переход «Масштаб» «Вниз» в PowerPoint станет «Наружу»."));
        assert_eq!(note(M::In, true).as_deref(), Some("Переход «Масштаб» в PowerPoint без «Отскока»."));
        assert_eq!(note(M::Down, true).as_deref(), Some("Переход «Масштаб» «Вниз» в PowerPoint станет «Наружу» и без «Отскока»."));
    }

    /// Строка в отчёте есть ровно у тех концов, которые запись PPTX передаёт неточно.
    #[test]
    fn every_line_end_is_reported_exactly_when_pptx_changes_it() {
        for e in LineEnd::ALL {
            let (_, exact) = line_end_name(e);
            assert_eq!(line_end_note(e).is_none(), exact, "{e:?}");
        }
    }
}
