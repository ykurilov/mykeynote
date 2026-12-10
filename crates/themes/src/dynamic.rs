//! Образцы динамических фонов — страницы 1–3 «Фон → Динамический» Keynote.
//! Названия — подписи кнопок Keynote; числа (цвета, ручки вида, скорость)
//! сняты замером. Рисует их наш рендер, файлов Apple здесь нет.
use mk_model::{Color, DynamicStyle, Fill, GradientStop};

/// Образец динамического фона: id для агента и интерфейса, подпись Keynote, заливка.
#[derive(Clone, Debug, PartialEq)]
pub struct DynamicBackgroundPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub fill: Fill,
}

/// Ручки вида; чего нет — значение вида по умолчанию.
#[derive(Clone, Copy, Default)]
struct Knobs {
    angle: Option<f64>,
    scale: Option<f64>,
    motion: Option<f64>,
    height: Option<f64>,
    peaks: Option<f64>,
    amplitude: Option<f64>,
    wavelength: Option<f64>,
    complexity: Option<f64>,
    frequency: Option<f64>,
    pattern: Option<f64>,
    background: Option<u32>,
}

/// Угол, масштаб и скорость по умолчанию — числа первого образца (замер панели Keynote).
const ANGLE: f64 = 33.7;
const SCALE: f64 = 1.4205;
const SPEED: f64 = 41.5728;

fn color(hex: u32) -> Color {
    Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Цвета на равных расстояниях.
pub(crate) fn even(hex: &[u32]) -> Vec<GradientStop> {
    let last = (hex.len() - 1).max(1) as f64;
    hex.iter().enumerate().map(|(i, h)| GradientStop { midpoint: None, offset: i as f64 / last, color: color(*h) }).collect()
}

/// Цвета на своих местах.
pub(crate) fn at(points: &[(f64, u32)]) -> Vec<GradientStop> {
    points.iter().map(|(o, h)| GradientStop { midpoint: None, offset: *o, color: color(*h) }).collect()
}

fn fill(style: DynamicStyle, stops: Vec<GradientStop>, speed: f64, k: Knobs) -> Fill {
    Fill::Dynamic {
        style,
        stops,
        angle: k.angle.unwrap_or(ANGLE),
        scale: k.scale.unwrap_or(SCALE),
        speed,
        motion: k.motion,
        height: k.height,
        peaks: k.peaks,
        amplitude: k.amplitude,
        wavelength: k.wavelength,
        complexity: k.complexity,
        frequency: k.frequency,
        pattern: k.pattern,
        background: k.background.map(color),
    }
}

pub(crate) fn blur(stops: Vec<GradientStop>, angle: f64, scale: f64, speed: f64) -> Fill {
    fill(DynamicStyle::Blur, stops, speed, Knobs { angle: Some(angle), scale: Some(scale), ..Knobs::default() })
}

/// Горы со скоростью (мягкие, размытые).
pub(crate) fn mountains(stops: Vec<GradientStop>, speed: f64, height: f64, peaks: f64) -> Fill {
    fill(DynamicStyle::Mountains, stops, speed, Knobs { height: Some(height), peaks: Some(peaks), ..Knobs::default() })
}

/// Горы с «Движением» (чёткие слои); знак — направление.
pub(crate) fn ridges(stops: Vec<GradientStop>, motion: f64, height: f64, peaks: f64) -> Fill {
    fill(DynamicStyle::Mountains, stops, motion.abs(), Knobs { motion: Some(motion), height: Some(height), peaks: Some(peaks), ..Knobs::default() })
}

pub(crate) fn waves(stops: Vec<GradientStop>, background: u32, speed: f64, amplitude: f64, wavelength: f64) -> Fill {
    fill(DynamicStyle::Waves, stops, speed, Knobs { amplitude: Some(amplitude), wavelength: Some(wavelength), background: Some(background), ..Knobs::default() })
}

pub(crate) fn flow(stops: Vec<GradientStop>, speed: f64, complexity: f64, frequency: f64) -> Fill {
    fill(DynamicStyle::Flow, stops, speed, Knobs { complexity: Some(complexity), frequency: Some(frequency), ..Knobs::default() })
}

pub(crate) fn drops(stops: Vec<GradientStop>, speed: f64, complexity: f64, pattern: f64) -> Fill {
    fill(DynamicStyle::Drops, stops, speed, Knobs { complexity: Some(complexity), pattern: Some(pattern), ..Knobs::default() })
}

/// Все образцы в порядке Keynote: по 6 на страницу.
pub fn dynamic_backgrounds() -> Vec<DynamicBackgroundPreset> {
    let p = |id, name, fill| DynamicBackgroundPreset { id, name, fill };
    vec![
        // Страница 1.
        p("rainbow", "Атмосферный размытый движущийся фон, переливающийся цветами радуги", blur(at(&[(0.0, 0x6feffd), (0.2, 0x76fcc9), (0.4, 0xe2f75b), (0.6, 0xf5c047), (0.8, 0xeb3dd9), (1.0, 0xb32ef6)]), 33.7, 1.4205, 41.5728)),
        p("blueMountains", "Черный движущийся фон с синими горами", mountains(at(&[(0.0, 0x0d0d0d), (0.5, 0x0d0d37), (1.0, 0x0e0ea6)]), 6.67, 2.68, 7.495)),
        p("blue", "Атмосферный размытый движущийся фон, переходящий от синего цвета к темно-синему и наоборот", flow(at(&[(0.0, 0x0c28a0), (0.3333, 0x275cf6), (0.6667, 0x0200af), (1.0, 0x00014d)]), 0.5686, 3.0, 1.0)),
        p("whiteMountains", "Голубой движущийся фон с белыми горами", mountains(at(&[(0.0, 0xc9daf0), (0.3333, 0xd3e4fc), (0.6667, 0xf9f8f8), (1.0, 0xf7edf9)]), 26.67, 4.7483, 1.175)),
        p("pink", "Атмосферный размытый движущийся фон, переходящий от розового цвета к пурпурному и наоборот", blur(even(&[0x6a3df4, 0xeb5ff6]), 135.0, 2.5, 61.48)),
        p("greenMountains", "Темно-синий движущийся фон с горами зеленого цвета и цвета морской волны", ridges(at(&[(0.0, 0x080340), (0.3333, 0x79faac), (0.6667, 0xbff0fc), (1.0, 0x0d0d0d)]), 100.0, 4.62834, 5.5)),
        // Страница 2.
        p("greenWaves", "Темно-синий движущийся фон с зелеными волнами", waves(at(&[(0.0, 0x5daa9e), (0.3333, 0x2f3f49), (0.6667, 0x70727c), (1.0, 0x8d9f9a)]), 0x2f3f49, 45.0, 0.9363, 3.9309)),
        p("seaBlue", "Атмосферный размытый движущийся фон, переходящий от цвета морской волны к синему и наоборот", flow(at(&[(0.0, 0x48a0f8), (0.8349, 0x76fbfc), (1.0, 0x459bf8)]), 0.5686, 3.0, 1.98)),
        p("purpleMountains", "Черный движущийся фон с размытым изображением пурпурных гор", mountains(even(&[0x060908, 0xea3cf6, 0x67128f, 0x04015a, 0x060907]), 0.5686, 1.4285, 0.09425)),
        p("greyLandscape", "Черный движущийся фон с серым ландшафтом", mountains(even(&[0x0e0e0e, 0x1d1d1c, 0x2e2e2f, 0x1d1d1c, 0x0e0e0e]), 7.067, 4.7483, 1.175)),
        p("greenDrops", "Зеленый движущийся фон со светло-зелеными каплями", drops(even(&[0x4b7c4c, 0x82fc4f, 0x78c29d, 0x649856, 0x75b66b]), 88.0, 5.0252, 8.3753)),
        p("orangeWaves", "Светло-оранжевый движущийся фон с оранжевыми волнами", waves(at(&[(0.0, 0xf3b065), (0.3333, 0xf7ca98), (0.6667, 0xf2a14a), (1.0, 0xf9dfac)]), 0xfae0bf, 45.0, 10.0, 3.2233)),
        // Страница 3.
        p("orangeMountains", "Пурпурный движущийся фон с оранжевыми горами", ridges(at(&[(0.05896, 0x29134e), (0.509, 0x93254b), (0.6524, 0x932322), (0.7957, 0xf9de51)]), -100.0, 3.59982, 5.25)),
        p("greyWaves", "Серый движущийся фон со светло-серыми волнами", waves(at(&[(0.0, 0x7e839a), (0.5, 0xfffefa), (1.0, 0xabb2d1)]), 0x7e839a, 50.0, 1.5534, 6.3395)),
        p("pinkDrops", "Оранжевый движущийся фон с розовыми каплями", drops(even(&[0xffffa3, 0xffff69, 0xf8d5fd, 0xffff69, 0xe9334e]), 13.0, 4.44, 3.5)),
        p("peach", "Атмосферный размытый движущийся фон, переходящий от розового цвета к персиковому и наоборот", blur(even(&[0xefbeb0, 0xee8a99]), 135.0, 2.5, 61.48)),
        p("colorWaves", "Белый движущийся фон с разноцветными волнами", waves(at(&[(0.0, 0xc5cff7), (0.3333, 0xc5b0b1), (0.6667, 0xcf7359), (1.0, 0x7bc7d4)]), 0xf3fdfe, 100.0, 10.0, 7.2648)),
        p("violetMountains", "Пурпурный движущийся фон с темно-пурпурными горами", ridges(at(&[(0.0, 0xa974f8), (0.2392, 0x3e3695), (0.445, 0x746af6), (1.0, 0x090001)]), -100.0, 6.51396, 5.5)),
    ]
}
