//! Соответствия, общие для экспорта и импорта: пространства имён, штрихи,
//! заполнители, контуры многоугольников и звёзд.
use std::f64::consts::PI;

use mk_model::{DashStyle, LineEnd, PlaceholderKind};

pub(crate) const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub(crate) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub(crate) const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
pub(crate) const NS_P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
pub(crate) const NS_P159: &str = "http://schemas.microsoft.com/office/powerpoint/2015/09/main";
pub(crate) const NS_P15: &str = "http://schemas.microsoft.com/office/powerpoint/2012/main";
/// PowerPoint 2013+: свои направляющие слайда и макета (`p15:sldGuideLst`, место в восьмых долях пункта).
pub(crate) const SLD_GUIDE_URI: &str = "{DCECCB84-F9BA-43D5-87BE-67443E8EF086}";
pub(crate) const NS_ASVG: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";
pub(crate) const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
pub(crate) const SVG_BLIP_URI: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";
/// Расширение PowerPoint 2010+ для встроенных видео и аудио (`p14:media`).
pub(crate) const P14_MEDIA_URI: &str = "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}";
/// Тип связи встроенного медиафайла (`p14:media r:embed`).
pub(crate) const MEDIA_REL: &str = "http://schemas.microsoft.com/office/2007/relationships/media";
/// Тип связи внешней гиперссылки (`a:hlinkClick r:id`).
pub(crate) const HYPERLINK_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
/// Наша метка «Видео из интернета» в `p:cNvPr`: PowerPoint видит картинку со ссылкой,
/// MyKeynote при открытии восстанавливает `ObjectContent::WebVideo` (с повторной проверкой URL).
pub(crate) const MK_WEB_VIDEO_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E36}";

/// Расширение с нашей геометрией (многоугольник, звезда): PowerPoint видит
/// обычный custGeom, а при импорте фигура восстанавливается как была.
pub(crate) const MK_GEOM_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E2F}";
/// Наша пометка вида тени Keynote (контактная, искривлённая) в `p:cNvPr`.
pub(crate) const MK_SHADOW_URI: &str = "{3B9E5C1A-7D24-4F8B-A6C0-2E5D9F8B1C47}";
pub(crate) const NS_MK: &str = "urn:mykeynote:pptx";
/// Метка текстового блока «Заголовок»/«Подпись»: чей он и где стоит.
pub(crate) const MK_LABEL_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E31}";
/// Расширение с тем, как картинка-заливка вписана в рамку.
pub(crate) const MK_FIT_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E30}";
/// Смещение маркера вверх («Пункт › Выровнять» Keynote): в PowerPoint такого нет, PowerPoint расширение пропускает.
/// Кисть Keynote у обводки (`a:ln/a:extLst`): PowerPoint видит сплошную линию.
pub(crate) const MK_BRUSH_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E33}";
/// Скрытые заполнители своего макета (галочки «Оформления» выключены): JSON объектов.
/// PowerPoint расширение пропускает, при импорте макет получает их обратно.
pub(crate) const MK_HIDDEN_PH_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E34}";
pub(crate) const MK_BULLET_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E32}";
/// Переход, который PowerPoint не сыграет (у пропущенного слайда, у последнего без повтора показа):
/// JSON нашего перехода у слайда, с которого уходим. PowerPoint расширение пропускает.
pub(crate) const MK_TRANSITION_URI: &str = "{6F1C2B7E-4D3A-4E5B-9C8D-7A6B5C4D3E35}";

/// Вид номера → `buAutoNum type`: «1.» arabicPeriod, «(1)» arabicParenBoth, «1)» arabicParenR…
pub(crate) fn autonum_type(f: mk_model::ListNumberFormat) -> String {
    use mk_model::{NumberKind as K, NumberWrap as W};
    let kind = match f.kind {
        K::Decimal => "arabic",
        K::UpperRoman => "romanUc",
        K::LowerRoman => "romanLc",
        K::UpperAlpha => "alphaUc",
        K::LowerAlpha => "alphaLc",
    };
    let wrap = match f.wrap {
        W::Dot => "Period",
        W::Parens => "ParenBoth",
        W::Paren => "ParenR",
    };
    format!("{kind}{wrap}")
}

/// `buAutoNum type` → вид номера; чего у Keynote нет (иероглифы, «1-»), — ближайшее «1.».
pub(crate) fn autonum_format(t: &str) -> mk_model::ListNumberFormat {
    use mk_model::{ListNumberFormat, NumberKind as K, NumberWrap as W};
    let kind = [("arabic", K::Decimal), ("romanUc", K::UpperRoman), ("romanLc", K::LowerRoman), ("alphaUc", K::UpperAlpha), ("alphaLc", K::LowerAlpha)]
        .into_iter()
        .find(|(p, _)| t.starts_with(p));
    let Some((prefix, kind)) = kind else { return ListNumberFormat::default() };
    let wrap = match &t[prefix.len()..] {
        "Period" => W::Dot,
        "ParenBoth" => W::Parens,
        "ParenR" => W::Paren,
        _ => return ListNumberFormat { kind, wrap: W::Dot },
    };
    ListNumberFormat { kind, wrap }
}

pub(crate) fn fit_name(f: mk_model::ImageFit) -> &'static str {
    match f {
        mk_model::ImageFit::Cover => "cover",
        mk_model::ImageFit::Contain => "contain",
        mk_model::ImageFit::Stretch => "stretch",
        mk_model::ImageFit::Original => "original",
        mk_model::ImageFit::Tile => "tile",
    }
}

pub(crate) fn fit_from_name(s: &str) -> Option<mk_model::ImageFit> {
    match s {
        "cover" => Some(mk_model::ImageFit::Cover),
        "contain" => Some(mk_model::ImageFit::Contain),
        "stretch" => Some(mk_model::ImageFit::Stretch),
        "original" => Some(mk_model::ImageFit::Original),
        "tile" => Some(mk_model::ImageFit::Tile),
        _ => None,
    }
}

/// Атрибуты корня частей PresentationML.
pub(crate) fn root_ns() -> Vec<(&'static str, String)> {
    vec![("xmlns:a", NS_A.into()), ("xmlns:r", NS_R.into()), ("xmlns:p", NS_P.into())]
}

/// Конец линии в PPTX (`a:headEnd`/`a:tailEnd type`) и точно ли он передаётся.
/// Чего в PPTX нет, пишется ближайшим видом, а точный — нашей пометкой.
pub(crate) fn line_end_name(e: LineEnd) -> (&'static str, bool) {
    match e {
        LineEnd::None => ("none", true),
        LineEnd::Arrow => ("triangle", true),
        LineEnd::BarbedArrow => ("stealth", true),
        LineEnd::OpenArrow => ("arrow", true),
        LineEnd::Diamond => ("diamond", true),
        LineEnd::Circle => ("oval", true),
        LineEnd::OpenCircle => ("oval", false),
        LineEnd::Square | LineEnd::OpenSquare => ("diamond", false),
        LineEnd::InvertedArrow => ("triangle", false),
        LineEnd::Bar => ("none", false),
    }
}

pub(crate) fn line_end_from_name(name: &str) -> LineEnd {
    match name {
        "none" => LineEnd::None,
        "stealth" => LineEnd::BarbedArrow,
        "arrow" => LineEnd::OpenArrow,
        "diamond" => LineEnd::Diamond,
        "oval" => LineEnd::Circle,
        _ => LineEnd::Arrow,
    }
}

pub(crate) fn dash_name(d: DashStyle) -> Option<&'static str> {
    match d {
        DashStyle::Solid => None,
        DashStyle::Dash => Some("dash"),
        DashStyle::Dot => Some("sysDot"),
        DashStyle::LongDash => Some("lgDash"),
        // Круглые точки: точки PowerPoint с круглыми концами (cap="rnd" у a:ln).
        DashStyle::RoundDot => Some("sysDot"),
        // Кисти Keynote в PowerPoint — сплошная линия, вид кисти — в нашем расширении a:ln.
        _ => None,
    }
}

/// Имя кисти в нашем расширении — то же, что в файле .mykey и у агента.
pub(crate) fn brush_name(d: DashStyle) -> Option<&'static str> {
    BRUSHES.iter().find(|(b, _)| *b == d).map(|(_, n)| *n)
}

pub(crate) fn brush_from_name(name: &str) -> Option<DashStyle> {
    BRUSHES.iter().find(|(_, n)| *n == name).map(|(b, _)| *b)
}

const BRUSHES: [(DashStyle, &str); 5] =
    [(DashStyle::Chalk, "chalk"), (DashStyle::Brush, "brush"), (DashStyle::Calligraphy, "calligraphy"), (DashStyle::DryBrush, "dryBrush"), (DashStyle::Pen, "pen")];

pub(crate) fn dash_from_name(name: &str) -> DashStyle {
    match name {
        "solid" => DashStyle::Solid,
        "dot" | "sysDot" => DashStyle::Dot,
        "lgDash" => DashStyle::LongDash,
        _ => DashStyle::Dash,
    }
}

/// Тип заполнителя PowerPoint для нашей роли.
pub(crate) fn ph_type(kind: PlaceholderKind) -> &'static str {
    match kind {
        PlaceholderKind::Title => "title",
        PlaceholderKind::Subtitle => "subTitle",
        PlaceholderKind::Body => "body",
        PlaceholderKind::SlideNumber => "sldNum",
        PlaceholderKind::Media => "pic",
        PlaceholderKind::LiveVideo => "media",
    }
}

/// Тип заполнителя PowerPoint → наша роль. `None` — не переносим как заполнитель.
pub(crate) fn ph_kind(ty: &str) -> Option<PlaceholderKind> {
    match ty {
        "title" | "ctrTitle" => Some(PlaceholderKind::Title),
        "subTitle" => Some(PlaceholderKind::Subtitle),
        "body" | "obj" => Some(PlaceholderKind::Body),
        "sldNum" => Some(PlaceholderKind::SlideNumber),
        "pic" => Some(PlaceholderKind::Media),
        "media" => Some(PlaceholderKind::LiveVideo),
        _ => None,
    }
}

/// Вершины правильного многоугольника или звезды в долях рамки 0..1
/// (как их рисует mk-render: первая вершина сверху, по часовой).
pub(crate) fn star_points(radii: &[f64]) -> Vec<(f64, f64)> {
    let n = radii.len();
    radii
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let a = -PI / 2.0 + 2.0 * PI * i as f64 / n as f64;
            (0.5 + a.cos() * 0.5 * r, 0.5 + a.sin() * 0.5 * r)
        })
        .collect()
}

pub(crate) fn polygon_radii(sides: u32) -> Vec<f64> {
    vec![1.0; sides.max(3) as usize]
}

pub(crate) fn star_radii(points: u32, inner_ratio: f64) -> Vec<f64> {
    let inner = inner_ratio.clamp(0.05, 1.0);
    (0..points.max(3) * 2).map(|i| if i % 2 == 0 { 1.0 } else { inner }).collect()
}

/// Число с точностью до 1e-6 без лишних нулей.
pub(crate) fn num(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_keynote_number_formats_round_trip_through_autonum() {
        use mk_model::{ListNumberFormat, NumberKind as K, NumberWrap as W};
        let mut types = Vec::new();
        for kind in [K::Decimal, K::UpperRoman, K::LowerRoman, K::UpperAlpha, K::LowerAlpha] {
            for wrap in [W::Dot, W::Parens, W::Paren] {
                let f = ListNumberFormat { kind, wrap };
                types.push(autonum_type(f));
                assert_eq!(autonum_format(&autonum_type(f)), f);
            }
        }
        assert_eq!(types[..3], ["arabicPeriod", "arabicParenBoth", "arabicParenR"]);
        assert_eq!(types[11], "alphaUcParenR");
        // Чего у Keynote нет — ближайшее.
        assert_eq!(autonum_format("arabicPlain"), ListNumberFormat::default());
        assert_eq!(autonum_format("circleNumDbPlain"), ListNumberFormat::default());
        assert_eq!(autonum_format("romanLcParenBoth").kind, K::LowerRoman);
    }

    #[test]
    fn dash_names_round_trip() {
        for d in [DashStyle::Dash, DashStyle::Dot, DashStyle::LongDash] {
            assert_eq!(dash_from_name(dash_name(d).unwrap()), d);
        }
        assert_eq!(dash_from_name("lgDashDot"), DashStyle::Dash);
    }

    #[test]
    fn placeholder_types_round_trip() {
        for k in [PlaceholderKind::Title, PlaceholderKind::Subtitle, PlaceholderKind::Body, PlaceholderKind::SlideNumber, PlaceholderKind::Media, PlaceholderKind::LiveVideo] {
            assert_eq!(ph_kind(ph_type(k)), Some(k));
        }
        assert_eq!(ph_kind("ctrTitle"), Some(PlaceholderKind::Title));
        assert_eq!(ph_kind("dt"), None);
    }

    #[test]
    fn square_polygon_starts_at_top() {
        let p = star_points(&polygon_radii(4));
        assert!((p[0].0 - 0.5).abs() < 1e-9 && p[0].1.abs() < 1e-9);
        assert!((p[1].0 - 1.0).abs() < 1e-9 && (p[1].1 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn num_is_compact() {
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(1.0), "1");
        assert_eq!(num(-0.0000001), "0");
    }
}
