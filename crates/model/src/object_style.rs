//! Применение готового стиля темы к объекту.
use crate::{Color, DashStyle, Fill, ObjectContent, ObjectStyle, Reflection, Shadow, ShadowKind, ShapeGeometry, SlideObject, Stroke, TextContent};

impl SlideObject {
    /// Стиль объекта для «Скопировать стиль»: то, что меняет [`Self::apply_style`].
    /// У картинок, таблиц и групп такого стиля нет.
    pub fn style(&self) -> Option<ObjectStyle> {
        let (fill, stroke, text) = match &self.content {
            ObjectContent::Text(t) => (t.fill.clone(), t.stroke.clone(), Some(&t.text)),
            ObjectContent::Shape(s) => (s.fill.clone(), s.stroke.clone(), s.text.as_ref()),
            _ => return None,
        };
        Some(ObjectStyle { fill, stroke, shadow: self.shadow.clone(), reflection: self.reflection.clone(), text_color: text.and_then(|t| t.char_style.color), line_ends: None })
    }

    /// Применить стиль из сетки стилей: заливка, обводка, тень, отражение и цвет текста.
    /// Картинки, таблицы и группы стиль не меняет.
    pub fn apply_style(&mut self, style: &ObjectStyle) {
        match &mut self.content {
            ObjectContent::Text(t) => {
                t.fill = style.fill.clone();
                t.stroke = style.stroke.clone();
                if let Some(c) = style.text_color {
                    set_text_color(&mut t.text, c);
                }
            }
            ObjectContent::Shape(s) => {
                if matches!(s.geometry, ShapeGeometry::Line { .. }) {
                    // У линии есть только обводка.
                    if style.stroke.is_some() {
                        s.stroke = style.stroke.clone();
                    }
                } else {
                    s.fill = style.fill.clone();
                    s.stroke = style.stroke.clone();
                }
                if let (Some(c), Some(t)) = (style.text_color, s.text.as_mut()) {
                    set_text_color(t, c);
                }
            }
            _ => return,
        }
        self.shadow = style.shadow.clone();
        self.reflection = style.reflection.clone();
    }
}

impl SlideObject {
    /// Стиль картинки или фильма для «Нового набора параметров стиля»: обводка, тень и отражение.
    pub fn image_style(&self) -> Option<ObjectStyle> {
        let stroke = match &self.content {
            ObjectContent::Image(img) => img.stroke.clone(),
            ObjectContent::Video(vid) => vid.stroke.clone(),
            ObjectContent::WebVideo(wv) => wv.stroke.clone(),
            ObjectContent::LiveVideo(lv) => lv.stroke.clone(),
            _ => return None,
        };
        Some(ObjectStyle { fill: Fill::None, stroke, shadow: self.shadow.clone(), reflection: self.reflection.clone(), text_color: None, line_ends: None })
    }

    /// Стиль из сетки «Стили изображений» / «Стили фильма» на картинку или видео; другие объекты не меняются.
    pub fn apply_image_style(&mut self, style: &ObjectStyle) {
        match &mut self.content {
            ObjectContent::Image(img) => img.stroke = style.stroke.clone(),
            ObjectContent::Video(vid) => vid.stroke = style.stroke.clone(),
            ObjectContent::WebVideo(wv) => wv.stroke = style.stroke.clone(),
            ObjectContent::LiveVideo(lv) => lv.stroke = style.stroke.clone(),
            _ => return,
        }
        self.shadow = style.shadow.clone();
        self.reflection = style.reflection.clone();
    }
}

impl SlideObject {
    /// Линия или открытый путь пера — у них «Стили линии», а не «Стили фигуры».
    pub fn is_line_like(&self) -> bool {
        matches!(&self.content, ObjectContent::Shape(s) if matches!(s.geometry, ShapeGeometry::Line { .. }) || s.geometry.is_open_path())
    }

    /// Стиль линии для «Нового набора параметров стиля», как у Keynote: обводка (цвет, толщина,
    /// вид штриха), тень, отражение и концы.
    pub fn line_style(&self) -> Option<ObjectStyle> {
        let ObjectContent::Shape(s) = &self.content else { return None };
        let ends = s.geometry.line_ends().map(|(start, end)| [start, end]);
        self.is_line_like().then(|| ObjectStyle { fill: Fill::None, stroke: s.stroke.clone(), shadow: self.shadow.clone(), reflection: self.reflection.clone(), text_color: None, line_ends: ends })
    }

    /// Стиль из сетки «Стили линии» на линию: обводка, тень, отражение и концы, если они в стиле;
    /// другие объекты не меняются.
    pub fn apply_line_style(&mut self, style: &ObjectStyle) {
        if !self.is_line_like() {
            return;
        }
        if let ObjectContent::Shape(s) = &mut self.content {
            s.stroke = style.stroke.clone();
            if let Some([start, end]) = style.line_ends {
                s.geometry.set_line_ends(start, end);
            }
        }
        self.shadow = style.shadow.clone();
        self.reflection = style.reflection.clone();
    }
}

/// Шесть «Стилей изображений» «Простой белой» Keynote 14.5 с его числами: без стиля, отражение 50 %,
/// тень вниз (размытие 20, сдвиг 10, 70 %, угол 270°), чёрная обводка 2 пт, белая 2 пт с тенью
/// (4, 2, 70 %, 300°), белые поля 12 пт с искривлённой тенью вместо «Официальной рамки с тенью».
/// Набор тем без своего (`Theme::theme_image_styles`); та же таблица — `builtinImageStyles` в styles.ts.
pub fn builtin_image_styles() -> Vec<ObjectStyle> {
    let line = |color: Color, width: f64| Some(Stroke { color, width, dash: DashStyle::Solid });
    let shadow_70 = Color::rgba(0, 0, 0, 0xb3);
    let plain = ObjectStyle { fill: Fill::None, ..Default::default() };
    vec![
        plain.clone(),
        ObjectStyle { reflection: Some(Reflection { opacity: 0.5 }), ..plain.clone() },
        ObjectStyle { shadow: Some(Shadow::drop(shadow_70, 0.0, 10.0, 20.0)), ..plain.clone() },
        ObjectStyle { stroke: line(Color::BLACK, 2.0), ..plain.clone() },
        ObjectStyle { stroke: line(Color::WHITE, 2.0), shadow: Some(Shadow::drop(shadow_70, 1.0, 1.732051, 4.0)), ..plain.clone() },
        ObjectStyle { stroke: line(Color::WHITE, 12.0), shadow: Some(Shadow::keynote(Some(ShadowKind::Curved { curve: -0.12 }))), ..plain },
    ]
}

/// Шесть «Стилей фильма» для «Видеотрансляции» по замеру Keynote 14.5:
/// верхний ряд — без стиля, тонкая чёрная рамка 1 пт, мягкая тень вниз;
/// нижний ряд — отражение, серая рамка с белым зазором, белая рамка + изогнутая тень.
/// Та же таблица — `builtinLiveVideoStyles` в styles.ts.
pub fn builtin_live_video_styles() -> Vec<ObjectStyle> {
    let line = |color: Color, width: f64| Some(Stroke { color, width, dash: DashStyle::Solid });
    let gray = Color::rgb(0x8c, 0x8c, 0x8c);
    let plain = ObjectStyle { fill: Fill::None, ..Default::default() };
    vec![
        plain.clone(),
        ObjectStyle { stroke: line(Color::BLACK, 1.0), ..plain.clone() },
        ObjectStyle { shadow: Some(Shadow::drop(Color::rgba(0, 0, 0, 0x73), 0.0, 10.0, 18.0)), ..plain.clone() },
        ObjectStyle { reflection: Some(Reflection { opacity: 0.45 }), ..plain.clone() },
        ObjectStyle { stroke: line(gray, 1.0), ..plain.clone() },
        ObjectStyle { stroke: line(Color::WHITE, 8.0), shadow: Some(Shadow::keynote(Some(ShadowKind::Curved { curve: -0.12 }))), ..plain },
    ]
}

fn set_text_color(text: &mut TextContent, color: Color) {
    text.char_style.color = Some(color);
    for paragraph in &mut text.body.paragraphs {
        for run in &mut paragraph.runs {
            run.style.color = None;
        }
    }
}

impl SlideObject {
    /// Стиль объекта для его сетки ([`crate::ObjectStyleGrid::of`]): «Новый набор параметров стиля»
    /// и «Вновь определить стиль из выбранного».
    pub fn grid_style(&self) -> Option<ObjectStyle> {
        match crate::ObjectStyleGrid::of(self)? {
            crate::ObjectStyleGrid::Shape | crate::ObjectStyleGrid::TextBox => self.style(),
            crate::ObjectStyleGrid::Image => self.image_style(),
            crate::ObjectStyleGrid::Line => self.line_style(),
        }
    }

    /// Применить стиль из сетки объекта.
    pub fn apply_grid_style(&mut self, style: &ObjectStyle) {
        match crate::ObjectStyleGrid::of(self) {
            Some(crate::ObjectStyleGrid::Shape | crate::ObjectStyleGrid::TextBox) => self.apply_style(style),
            Some(crate::ObjectStyleGrid::Image) => self.apply_image_style(style),
            Some(crate::ObjectStyleGrid::Line) => self.apply_line_style(style),
            None => {}
        }
    }
}
