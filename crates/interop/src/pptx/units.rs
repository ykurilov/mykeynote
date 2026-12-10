//! Единицы: точки слайда MyKeynote ↔ EMU PowerPoint.
//!
//! Как у Keynote: 1 точка слайда = 1 пункт = 12700 EMU в обе стороны
//! (16:9 PowerPoint 13,333×7,5 дюйма → слайд 960×540, замер 30.11;
//! наш 1920×1080 → 26,667×15 дюйма). Свои файлы до этого правила писались
//! по 6350 EMU на точку; их отличает метка `Application` MyKeynote без
//! нашей метки единиц [`MK_UNITS_URI`] — такие открываются по-старому.

/// EMU в одном пункте типографики и в одной точке слайда.
pub(crate) const EMU_PER_PT: f64 = 12_700.0;
/// EMU в точке слайда в наших файлах до перехода на пункты.
pub(crate) const OLD_OWN_EMU_PER_POINT: f64 = 6_350.0;
/// Пределы размера слайда PowerPoint в EMU (1…56 дюймов): вне них экспорт и импорт зажимают.
pub(crate) const SLIDE_EMU: std::ops::RangeInclusive<i64> = 914_400..=51_206_400;
/// Значения метки единиц, которые мы пишем или писали; вне них файл читается как чужой.
const MARK_EMU_PER_POINT: std::ops::RangeInclusive<f64> = OLD_OWN_EMU_PER_POINT..=EMU_PER_PT;
/// Пределы стороны слайда в точках, как у «Размера слайда» в инспекторе (`slideSize.ts`).
pub(crate) const SLIDE_POINTS: std::ops::RangeInclusive<f64> = 100.0..=10_000.0;
/// Наша метка единиц в `p:presentation/p:extLst`: `mk:units emuPerPoint`.
pub(crate) const MK_UNITS_URI: &str = "{3B7E2C51-9A64-4F0D-8C1E-5D2A7B9E4F60}";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Units {
    emu_per_point: f64,
}

impl Units {
    pub fn export() -> Self {
        Self { emu_per_point: EMU_PER_PT }
    }

    /// Масштаб импорта: годная метка единиц файла; без метки свой старый файл — 6350, остальное — 12700, как у Keynote.
    pub fn for_import(marked: Option<f64>, old_own: bool) -> Self {
        match marked {
            Some(k) if MARK_EMU_PER_POINT.contains(&k) => Self { emu_per_point: k },
            // Метка есть, но негодная — файл новый, читается как чужой.
            Some(_) => Self::export(),
            None if old_own => Self { emu_per_point: OLD_OWN_EMU_PER_POINT },
            None => Self::export(),
        }
    }

    pub fn to_emu(&self, points: f64) -> i64 {
        (points * self.emu_per_point).round() as i64
    }

    pub fn from_emu(&self, emu: i64) -> f64 {
        emu as f64 / self.emu_per_point
    }

    /// Точки слайда → сотые доли пункта (кегль `sz`, `spcPts`, `spc`).
    pub fn to_centipoints(&self, points: f64) -> i64 {
        (points * self.emu_per_point / EMU_PER_PT * 100.0).round() as i64
    }

    pub fn from_centipoints(&self, cpt: i64) -> f64 {
        cpt as f64 / 100.0 * EMU_PER_PT / self.emu_per_point
    }

    /// Точки слайда → пункты (ширина линии в `outerShdw` и т. п. — через EMU).
    pub fn emu_per_point(&self) -> f64 {
        self.emu_per_point
    }
}

/// Градусы → 60000-е доли градуса.
pub(crate) fn to_angle(deg: f64) -> i64 {
    (deg.rem_euclid(360.0) * 60_000.0).round() as i64 % 21_600_000
}

pub(crate) fn from_angle(v: i64) -> f64 {
    v as f64 / 60_000.0
}

/// Доля 0..1 → тысячные доли процента (100000 = 100 %).
pub(crate) fn to_pct(f: f64) -> i64 {
    (f * 100_000.0).round() as i64
}

pub(crate) fn from_pct(v: i64) -> f64 {
    v as f64 / 100_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_is_one_point_per_point_like_keynote() {
        let u = Units::export();
        // 1920×1080 → 26,667×15 дюйма; 960×540 → стандартный 16:9 PowerPoint.
        assert_eq!(u.to_emu(1920.0), 24_384_000);
        assert_eq!(u.to_emu(960.0), 12_192_000);
        assert_eq!(u.to_emu(540.0), 6_858_000);
    }

    #[test]
    fn foreign_file_opens_in_points_like_keynote() {
        let u = Units::for_import(None, false);
        // 13,333×7,5 дюйма → 960×540 (Keynote: «Пользовательский (960 x 540)»).
        assert_eq!(u.from_emu(12_192_000), 960.0);
        assert_eq!(u.from_emu(6_858_000), 540.0);
        // 14,22×10,67 дюйма → 1024×768.
        assert!((u.from_emu(13_004_800) - 1024.0).abs() < 1e-9);
    }

    #[test]
    fn own_files_restore_points_old_and_new() {
        let old = Units::for_import(None, true);
        assert_eq!(old.from_emu(12_192_000), 1920.0);
        let new = Units::for_import(Some(12_700.0), true);
        assert_eq!(new.from_emu(new.to_emu(123.5)), 123.5);
        assert_eq!(new, Units::export());
    }

    #[test]
    fn absurd_units_mark_is_ignored() {
        for k in [1e-9, 0.0, -12_700.0, 1_000.0, 100_000.0, 1e12, f64::NAN, f64::INFINITY] {
            assert_eq!(Units::for_import(Some(k), false), Units::export(), "{k}");
            assert_eq!(Units::for_import(Some(k), true), Units::export(), "{k}");
        }
    }

    #[test]
    fn font_size_is_a_point_per_slide_point() {
        let u = Units::export();
        assert_eq!(u.to_centipoints(48.0), 4800);
        assert_eq!(u.from_centipoints(4800), 48.0);
        // В старом своем файле 48 пт = 96 точек.
        assert_eq!(Units::for_import(None, true).from_centipoints(4800), 96.0);
    }

    #[test]
    fn angles_wrap() {
        assert_eq!(to_angle(90.0), 5_400_000);
        assert_eq!(to_angle(-90.0), 16_200_000);
        assert_eq!(to_angle(360.0), 0);
        assert_eq!(from_angle(5_400_000), 90.0);
    }
}
