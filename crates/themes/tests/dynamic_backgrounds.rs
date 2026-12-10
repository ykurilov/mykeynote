use mk_model::{DynamicStyle, Fill};
use mk_themes::dynamic_backgrounds;

#[test]
fn first_page_of_dynamic_backgrounds_matches_keynote() {
    let all = dynamic_backgrounds();
    let names: Vec<&str> = all.iter().take(6).map(|p| p.name).collect();
    assert_eq!(
        names,
        [
            "Атмосферный размытый движущийся фон, переливающийся цветами радуги",
            "Черный движущийся фон с синими горами",
            "Атмосферный размытый движущийся фон, переходящий от синего цвета к темно-синему и наоборот",
            "Голубой движущийся фон с белыми горами",
            "Атмосферный размытый движущийся фон, переходящий от розового цвета к пурпурному и наоборот",
            "Темно-синий движущийся фон с горами зеленого цвета и цвета морской волны",
        ]
    );
    let styles: Vec<DynamicStyle> = all
        .iter()
        .take(6)
        .map(|p| match &p.fill {
            Fill::Dynamic { style, .. } => *style,
            other => panic!("не динамическая заливка: {other:?}"),
        })
        .collect();
    use DynamicStyle::*;
    assert_eq!(styles, [Blur, Mountains, Flow, Mountains, Blur, Mountains]);
}

#[test]
fn rainbow_preset_has_keynote_numbers() {
    let Fill::Dynamic { stops, angle, scale, speed, .. } = dynamic_backgrounds()[0].fill.clone() else { panic!() };
    assert_eq!((angle, scale, speed), (33.7, 1.4205, 41.5728));
    let offsets: Vec<f64> = stops.iter().map(|s| (s.offset * 100.0).round()).collect();
    assert_eq!(offsets, [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    let hex: Vec<String> = stops.iter().map(|s| format!("{:02x}{:02x}{:02x}", s.color.r, s.color.g, s.color.b)).collect();
    assert_eq!(hex, ["6feffd", "76fcc9", "e2f75b", "f5c047", "eb3dd9", "b32ef6"]);
}

#[test]
fn every_preset_has_unique_id_and_at_least_two_colors() {
    let all = dynamic_backgrounds();
    let mut ids: Vec<&str> = all.iter().map(|p| p.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    for p in &all {
        let Fill::Dynamic { stops, .. } = &p.fill else { panic!() };
        assert!(stops.len() >= 2, "{}", p.id);
    }
}

fn style(f: &Fill) -> DynamicStyle {
    match f {
        Fill::Dynamic { style, .. } => *style,
        other => panic!("не динамическая заливка: {other:?}"),
    }
}

/// Три страницы по 6, как у Keynote: все пять видов.
#[test]
fn three_pages_of_keynote_presets_cover_five_kinds() {
    let all = dynamic_backgrounds();
    assert_eq!(all.len(), 18);
    use DynamicStyle::*;
    let styles: Vec<DynamicStyle> = all.iter().map(|p| style(&p.fill)).collect();
    assert_eq!(&styles[6..], [Waves, Flow, Mountains, Mountains, Drops, Waves, Mountains, Waves, Drops, Blur, Waves, Mountains]);
    assert_eq!(all[6].name, "Темно-синий движущийся фон с зелеными волнами");
    assert_eq!(all[17].name, "Пурпурный движущийся фон с темно-пурпурными горами");
}

#[test]
fn waves_preset_has_keynote_knobs_and_background() {
    let Fill::Dynamic { speed, amplitude, wavelength, background, stops, .. } = dynamic_backgrounds()[6].fill.clone() else { panic!() };
    assert_eq!((speed, amplitude, wavelength), (45.0, Some(0.9363), Some(3.9309)));
    assert_eq!(background.map(|c| (c.r, c.g, c.b)), Some((0x2f, 0x3f, 0x49)));
    assert_eq!(stops.iter().map(|s| s.offset).collect::<Vec<_>>(), [0.0, 0.3333, 0.6667, 1.0]);
}

/// Горы с «Движением» держат направление; без него — скорость.
#[test]
fn ridges_keep_motion_direction() {
    let all = dynamic_backgrounds();
    let Fill::Dynamic { motion, height, peaks, stops, .. } = &all[12].fill else { panic!() };
    assert_eq!((*motion, *height, *peaks), (Some(-100.0), Some(3.59982), Some(5.25)));
    assert_eq!(stops[0].offset, 0.05896, "места цветов — как у Keynote");
    let Fill::Dynamic { motion, speed, .. } = &all[9].fill else { panic!() };
    assert_eq!((*motion, *speed), (None, 7.067));
}

#[test]
fn first_page_mountains_have_keynote_knobs() {
    let knobs = |i: usize| {
        let Fill::Dynamic { speed, motion, height, peaks, .. } = dynamic_backgrounds()[i].fill.clone() else { panic!() };
        (speed, motion, height, peaks)
    };
    assert_eq!(knobs(1), (6.67, None, Some(2.68), Some(7.495)));
    assert_eq!(knobs(3), (26.67, None, Some(4.7483), Some(1.175)));
    assert_eq!(knobs(5), (100.0, Some(100.0), Some(4.62834), Some(5.5)));
}
