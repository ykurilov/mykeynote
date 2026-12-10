use crate::{Capitalization, CharStyle, Ligatures, TextOutline, TextScript, TextShadow, Color, LineSpacingRule, NamedCharStyle, NamedListStyle, NamedParagraphStyle, ParagraphStyle, TextAlign, TextContent, TextRun, TextStyle, Theme};

/// Окончательный стиль символов: все поля заданы.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedCharStyle {
    pub font_family: String,
    pub font_size: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub color: Color,
    pub letter_spacing: f64,
    /// 100..900; `bold` = насыщенность от 600.
    pub font_weight: u16,
    pub baseline_shift: f64,
    pub capitalization: Capitalization,
    pub script: TextScript,
    pub ligatures: Ligatures,
    /// Только включённый контур.
    pub outline: Option<TextOutline>,
    /// Только включённая тень.
    pub text_shadow: Option<TextShadow>,
    /// Только непрозрачный фон.
    pub highlight: Option<Color>,
}

impl ResolvedCharStyle {
    pub fn from_partial(s: &CharStyle) -> Self {
        let font_weight = s.font_weight.unwrap_or(if s.bold.unwrap_or(false) { 700 } else { 400 });
        Self {
            font_family: s.font_family.clone().unwrap_or_else(|| FALLBACK_FONT_FAMILY.to_string()),
            font_size: s.font_size.unwrap_or(24.0),
            bold: font_weight >= 600,
            italic: s.italic.unwrap_or(false),
            underline: s.underline.unwrap_or(false),
            strikethrough: s.strikethrough.unwrap_or(false),
            color: s.color.unwrap_or(Color::BLACK),
            letter_spacing: s.letter_spacing.unwrap_or(0.0),
            font_weight,
            baseline_shift: s.baseline_shift.unwrap_or(0.0),
            capitalization: s.capitalization.unwrap_or_default(),
            script: s.script.unwrap_or_default(),
            ligatures: s.ligatures.unwrap_or_default(),
            outline: s.outline.clone().filter(|o| o.on && o.width > 0.0),
            text_shadow: s.text_shadow.clone().filter(|t| t.on),
            highlight: s.highlight.filter(|c| c.a > 0),
        }
    }
}

/// Окончательный стиль абзаца.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedParagraphStyle {
    pub align: TextAlign,
    pub line_spacing: f64,
    pub space_before: f64,
    pub space_after: f64,
    pub bullet: crate::Bullet,
    pub indent_per_level: f64,
    pub line_spacing_rule: LineSpacingRule,
    pub first_line_indent: f64,
    pub left_indent: f64,
    pub right_indent: f64,
    /// Не задано — прежняя раскладка маркера.
    pub bullet_indent: Option<f64>,
    pub text_indent: Option<f64>,
    /// Не задано — цвет текста абзаца.
    pub bullet_color: Option<crate::Color>,
    /// Размер маркера к кеглю текста: 1 — как текст.
    pub bullet_size: f64,
    /// Смещение маркера вверх, пт.
    pub bullet_shift: f64,
    pub drop_cap_lines: u8,
    /// Имя стиля списка, на который ссылается абзац (своё или унаследованное).
    pub list_style: Option<String>,
    /// «Границы абзаца»; нет — без линий.
    pub border: Option<crate::ParagraphBorder>,
    /// «Фон абзаца».
    pub background: Option<crate::Color>,
    /// Своё направление письма; нет — по тексту абзаца.
    pub direction: Option<crate::TextDirection>,
}

impl ResolvedParagraphStyle {
    pub fn from_partial(s: &ParagraphStyle) -> Self {
        Self {
            align: s.align.unwrap_or(TextAlign::Left),
            line_spacing: s.line_spacing.unwrap_or(1.0),
            space_before: s.space_before.unwrap_or(0.0),
            space_after: s.space_after.unwrap_or(0.0),
            bullet: s.bullet.clone().unwrap_or(crate::Bullet::None),
            indent_per_level: s.indent_per_level.unwrap_or(36.0),
            line_spacing_rule: s.line_spacing_rule.unwrap_or_default(),
            first_line_indent: s.first_line_indent.unwrap_or(0.0),
            left_indent: s.left_indent.unwrap_or(0.0),
            right_indent: s.right_indent.unwrap_or(0.0),
            bullet_indent: s.bullet_indent,
            text_indent: s.text_indent,
            bullet_color: s.bullet_color,
            bullet_size: s.bullet_size.unwrap_or(1.0),
            bullet_shift: s.bullet_shift.unwrap_or(0.0),
            drop_cap_lines: s.drop_cap_lines.unwrap_or(0),
            list_style: s.list_style.clone(),
            border: s.border.clone(),
            background: s.background,
            direction: s.direction,
        }
    }
}

/// Шрифт, который есть всегда (встроен в приложение).
pub const FALLBACK_FONT_FAMILY: &str = "Inter";

/// Каскад стилей текста объекта: тема (default) → роль → стиль списка → объект → абзац → кусок.
/// Один и тот же код используют отрисовка, экспорт и импорт.
#[derive(Clone)]
pub struct TextStyleCascade {
    default: TextStyle,
    role_name: String,
    role_style: TextStyle,
    object_char: CharStyle,
    object_para: ParagraphStyle,
    named: Vec<NamedCharStyle>,
    list_styles: Vec<NamedListStyle>,
    paragraph_styles: Vec<NamedParagraphStyle>,
    shape_label: Option<TextStyle>,
}

impl TextStyleCascade {
    pub fn new(theme: &Theme, content: &TextContent) -> Self {
        let ts = &theme.text_styles;
        Self {
            default: ts.default.clone(),
            role_name: theme.role_style_name(content.role).to_string(),
            role_style: ts.for_role(content.role).clone(),
            object_char: content.char_style.clone(),
            object_para: content.paragraph_style.clone(),
            named: theme.char_styles.clone(),
            list_styles: theme.list_styles.clone(),
            paragraph_styles: theme.paragraph_styles.clone(),
            shape_label: ts.shape.clone(),
        }
    }

    /// Стиль под абзацем: именованный стиль абзаца темы, а без имени (или с неизвестным) — стиль роли.
    /// «Надпись», как у Keynote, в списке стилей не видна: без такого стиля в списке — стиль текста фигуры темы.
    fn base(&self, name: Option<&str>) -> &TextStyle {
        name.and_then(|n| {
            self.paragraph_styles.iter().find(|s| s.name == n).map(|s| &s.style)
                .or_else(|| self.shape_label.as_ref().filter(|_| n == crate::paragraph_style_names::LABEL))
        })
        .unwrap_or(&self.role_style)
    }

    /// Имя стиля абзаца, как в окне «Стили абзацев»: своё у абзаца или объекта, иначе имя роли.
    pub fn style_name(&self, para: &ParagraphStyle) -> String {
        self.object_para.merged(para).style_name.unwrap_or_else(|| self.role_name.clone())
    }

    /// Расходится ли вид абзаца с его стилем абзаца («*» у имени в окне Keynote): свой шрифт или абзац
    /// у объекта, абзаца или кусков. Стиль символов и поля списка стиль абзаца не меняют.
    pub fn paragraph_style_modified(&self, para: &crate::Paragraph) -> bool {
        self.paragraph_style_modified_over(para, None)
    }

    /// То же для заполнителя: шрифт и абзац образца макета `base` — вид стиля, «*» ставит только своё поверх них.
    pub fn paragraph_style_modified_over(&self, para: &crate::Paragraph, base: Option<&crate::TextContent>) -> bool {
        let over = self.object_para.merged(&para.style);
        let clean = ParagraphStyle { style_name: over.style_name.clone(), ..over.list_only() };
        let (object_char, object_para) = match base {
            Some(b) => {
                let mut p = ParagraphStyle { list_style: None, style_name: None, ..b.paragraph_style.clone() };
                p.clear_list_part();
                (b.char_style.clone(), p)
            }
            None => (CharStyle::default(), ParagraphStyle::default()),
        };
        let pure = Self { object_char, object_para, ..self.clone() };
        if self.paragraph(&para.style) != pure.paragraph(&clean) {
            return true;
        }
        let plain = pure.text_run_in(&clean, &TextRun::default());
        para.runs.iter().any(|r| self.text_run_in(&para.style, &TextRun { style: r.style.clone(), char_style_name: None, text: String::new() }) != plain)
    }

    /// Стиль абзаца без окончательных значений: стиль абзаца темы, поля списка из стиля списка темы под объектом и абзацем.
    pub fn paragraph_partial(&self, para: &ParagraphStyle) -> ParagraphStyle {
        let over = self.object_para.merged(para);
        let base = self.default.paragraph_style.merged(&self.base(over.style_name.as_deref()).paragraph_style);
        let name = base.merged(&over).list_style;
        match name.and_then(|n| self.list_styles.iter().find(|s| s.name == n)) {
            Some(list) => base.merged(&list.style.list_part()).merged(&over),
            None => base.merged(&over),
        }
    }

    pub fn paragraph(&self, para: &ParagraphStyle) -> ResolvedParagraphStyle {
        ResolvedParagraphStyle::from_partial(&self.paragraph_partial(para))
    }

    /// Стиль абзаца с выравниванием «Авто», решённым по его тексту.
    pub fn paragraph_of(&self, para: &crate::Paragraph) -> ResolvedParagraphStyle {
        let mut ps = self.paragraph(&para.style);
        ps.align = ps.align.for_text(&para.text());
        ps
    }

    /// Шрифт под кусками абзаца: база темы → стиль абзаца → свой шрифт объекта.
    fn base_char(&self, para: &ParagraphStyle) -> CharStyle {
        let name = self.object_para.merged(para).style_name;
        self.default.char_style.merged(&self.base(name.as_deref()).char_style).merged(&self.object_char)
    }

    /// Шрифт куска без окончательных значений и без стиля символов: стиль абзаца → объект → кусок.
    pub fn char_partial_in(&self, para: &ParagraphStyle, run: &CharStyle) -> CharStyle {
        self.base_char(para).merged(run)
    }

    /// Кусок в стиле абзаца объекта (без абзаца).
    pub fn run(&self, run: &CharStyle) -> ResolvedCharStyle {
        ResolvedCharStyle::from_partial(&self.base_char(&ParagraphStyle::default()).merged(run))
    }

    /// Стиль куска с учётом стиля символов темы: объект → стиль символов → кусок.
    pub fn text_run(&self, run: &TextRun) -> ResolvedCharStyle {
        self.text_run_in(&ParagraphStyle::default(), run)
    }

    /// Кусок абзаца `para`: шрифт его стиля абзаца → стиль символов → кусок.
    pub fn text_run_in(&self, para: &ParagraphStyle, run: &TextRun) -> ResolvedCharStyle {
        let named = run.char_style_name.as_deref().and_then(|n| self.named.iter().find(|c| c.name == n));
        let base_char = self.base_char(para);
        let base = match named {
            Some(n) => base_char.merged(&n.style),
            None => base_char,
        };
        ResolvedCharStyle::from_partial(&base.merged(&run.style))
    }
}
