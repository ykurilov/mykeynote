//! ПРЕОБР: перевод числа между единицами одной величины. Единицы — строки с учётом
//! регистра; у отмеченных единиц допустимы десятичные приставки (k, M, m, u…), у бита и
//! байта — ещё и двоичные (ki, Mi, Gi…).
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    match name {
        "CONVERT" | "ПРЕОБР" => {
            let a = between(args, 3, 3)?;
            let x = a[0].number()?;
            let (from, to) = (unit(&a[1].text())?, unit(&a[2].text())?);
            if from.kind != to.kind {
                return Err(BAD_VALUE);
            }
            if from.kind == Kind::Temperature {
                return n(from_kelvin(to_kelvin(x, from), to));
            }
            n(x * from.factor / to.factor)
        }
        _ => Err(UNKNOWN_FUNCTION),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Mass,
    Length,
    Time,
    Speed,
    Pressure,
    Force,
    Energy,
    Power,
    Magnetism,
    Temperature,
    Volume,
    Area,
    Information,
}

/// Единица: величина, во сколько раз больше основной (кг, м, с, м/с, Па, Н, Дж, Вт, Тл,
/// м³, м², бит), а у температуры — шкала.
#[derive(Clone, Copy)]
struct Unit {
    kind: Kind,
    factor: f64,
    scale: Scale,
}

#[derive(Clone, Copy, PartialEq)]
enum Scale {
    None,
    Celsius,
    Fahrenheit,
    Kelvin,
    Rankine,
    Reaumur,
}

const IN: f64 = 0.0254;
const FT: f64 = 0.3048;
const MI: f64 = 1609.344;
const NMI: f64 = 1852.0;
const LY: f64 = 9_460_730_472_580_800.0;
const PICA: f64 = IN / 6.0;
const YD: f64 = 0.9144;
const ANG: f64 = 1e-10;
const TSP: f64 = 4.928_921_593_75e-6;
const UK_PT: f64 = 5.682_612_5e-4;
const HP: f64 = 745.699_871_582_270_2;
const BTU: f64 = 1055.055_852_573_48;
/// Кубическая пика — число Keynote: чуть больше куба линейной пики.
const PICA3: f64 = 7.586_620_370_370_37e-8;

/// Имя, величина, множитель, можно ли с приставкой.
const UNITS: &[(&str, Kind, f64, bool)] = {
    use Kind::*;
    &[
        ("g", Mass, 1e-3, true),
        ("sg", Mass, 14.5939, false),
        ("lbm", Mass, 0.453_592_37, false),
        ("lb", Mass, 0.453_592_37, false),
        ("u", Mass, 1.660_539_040_2e-27, true),
        ("ozm", Mass, 0.028_349_523_125, false),
        ("grain", Mass, 6.479_891e-5, false),
        ("cwt", Mass, 45.359_237, false),
        ("shweight", Mass, 45.359_237, false),
        ("uk_cwt", Mass, 50.802_345_44, false),
        ("lcwt", Mass, 50.802_345_44, false),
        ("hweight", Mass, 50.802_345_44, false),
        ("stone", Mass, 6.350_293_18, false),
        ("ton", Mass, 907.184_74, false),
        ("uk_ton", Mass, 1016.046_908_8, false),
        ("LTON", Mass, 1016.046_908_8, false),
        ("brton", Mass, 1016.046_908_8, false),
        ("m", Length, 1.0, true),
        ("mi", Length, MI, false),
        ("Nmi", Length, NMI, false),
        ("in", Length, IN, false),
        ("ft", Length, FT, false),
        ("yd", Length, YD, false),
        ("ang", Length, ANG, true),
        ("Pica", Length, PICA, false),
        ("Picapt", Length, IN / 72.0, false),
        ("ell", Length, 1.143, false),
        ("ly", Length, LY, false),
        ("parsec", Length, 3.085_677_581_491_367e16, false),
        ("pc", Length, 3.085_677_581_491_367e16, false),
        ("survey_mi", Length, 1609.347_218_694_437_3, false),
        ("yr", Time, 365.2425 * 86_400.0, false),
        ("wk", Time, 604_800.0, false),
        ("day", Time, 86_400.0, false),
        ("hr", Time, 3600.0, false),
        ("mn", Time, 60.0, false),
        ("sec", Time, 1.0, true),
        ("mi/h", Speed, MI / 3600.0, false),
        ("mph", Speed, MI / 3600.0, false),
        ("mi/mn", Speed, MI / 60.0, false),
        ("m/h", Speed, 1.0 / 3600.0, true),
        ("m/hr", Speed, 1.0 / 3600.0, true),
        ("m/mn", Speed, 1.0 / 60.0, true),
        ("m/s", Speed, 1.0, true),
        ("m/sec", Speed, 1.0, true),
        ("ft/mn", Speed, FT / 60.0, false),
        ("ft/s", Speed, FT, false),
        ("kt", Speed, NMI / 3600.0, false),
        ("kn", Speed, NMI / 3600.0, false),
        ("admkn", Speed, 6080.0 * FT / 3600.0, false),
        ("Pa", Pressure, 1.0, true),
        ("p", Pressure, 1.0, true),
        ("atm", Pressure, 101_325.0, true),
        ("at", Pressure, 101_325.0, true),
        ("mmHg", Pressure, 133.322_368_421_052_63, true),
        ("psi", Pressure, 6894.757_29, false),
        ("Torr", Pressure, 101_325.0 / 760.0, false),
        ("N", Force, 1.0, true),
        ("dyn", Force, 1e-5, true),
        ("dy", Force, 1e-5, true),
        ("lbf", Force, 4.448_221_615_260_5, false),
        ("pond", Force, 9.806_649_999_788e-3, false),
        ("J", Energy, 1.0, true),
        ("e", Energy, 1e-7, true),
        ("c", Energy, 4.184, true),
        ("cal", Energy, 4.1868, true),
        ("eV", Energy, 1.602_176_634e-19, true),
        ("ev", Energy, 1.602_176_634e-19, true),
        ("HPh", Energy, 2_684_520.0, false),
        ("hh", Energy, 2_684_520.0, false),
        ("Wh", Energy, 3600.0, true),
        ("wh", Energy, 3600.0, true),
        ("flb", Energy, 1.355_817_948_331_4, false),
        ("BTU", Energy, BTU, false),
        ("btu", Energy, BTU, false),
        ("HP", Power, HP, false),
        ("h", Power, HP, false),
        ("PS", Power, 735.498_75, false),
        ("W", Power, 1.0, true),
        ("w", Power, 1.0, true),
        ("T", Magnetism, 1.0, true),
        ("ga", Magnetism, 1e-4, true),
        ("tsp", Volume, TSP, false),
        ("tspm", Volume, 5e-6, false),
        ("tbs", Volume, 3.0 * TSP, false),
        ("tbsp", Volume, 3.0 * TSP, false),
        ("oz", Volume, 6.0 * TSP, false),
        ("fl oz", Volume, 6.0 * TSP, false),
        ("cup", Volume, 48.0 * TSP, false),
        ("pt", Volume, 96.0 * TSP, false),
        ("uk_pt", Volume, UK_PT, false),
        ("qt", Volume, 192.0 * TSP, false),
        ("uk_qt", Volume, 2.0 * UK_PT, false),
        ("gal", Volume, 768.0 * TSP, false),
        ("uk_gal", Volume, 8.0 * UK_PT, false),
        ("l", Volume, 1e-3, true),
        ("L", Volume, 1e-3, true),
        ("lt", Volume, 1e-3, true),
        ("ang3", Volume, ANG * ANG * ANG, false),
        ("ang^3", Volume, ANG * ANG * ANG, false),
        ("barrel", Volume, 42.0 * 768.0 * TSP, false),
        ("bushel", Volume, 0.035_239_1, false),
        ("ft3", Volume, FT * FT * FT, false),
        ("ft^3", Volume, FT * FT * FT, false),
        ("in3", Volume, IN * IN * IN, false),
        ("in^3", Volume, IN * IN * IN, false),
        ("ly3", Volume, LY * LY * LY, false),
        ("ly^3", Volume, LY * LY * LY, false),
        ("m3", Volume, 1.0, true),
        ("m^3", Volume, 1.0, true),
        ("yd3", Volume, YD * YD * YD, false),
        ("yd^3", Volume, YD * YD * YD, false),
        ("Nmi3", Volume, NMI * NMI * NMI, false),
        ("Nmi^3", Volume, NMI * NMI * NMI, false),
        ("Picapt3", Volume, PICA * PICA * PICA, false),
        ("Picapt^3", Volume, PICA * PICA * PICA, false),
        ("Pica3", Volume, PICA3, false),
        ("Pica^3", Volume, PICA3, false),
        ("GRT", Volume, 2.831_68, false),
        ("regton", Volume, 2.831_68, false),
        ("MTON", Volume, 1.132_672, false),
        ("uk_acre", Area, 4046.856_422_4, false),
        ("us_acre", Area, 4046.872_609_874_252, false),
        ("ang2", Area, ANG * ANG, false),
        ("ang^2", Area, ANG * ANG, false),
        ("ar", Area, 100.0, false),
        ("ft2", Area, FT * FT, false),
        ("ft^2", Area, FT * FT, false),
        ("ha", Area, 1e4, false),
        ("in2", Area, IN * IN, false),
        ("in^2", Area, IN * IN, false),
        ("ly2", Area, LY * LY, false),
        ("ly^2", Area, LY * LY, false),
        ("m2", Area, 1.0, true),
        ("m^2", Area, 1.0, true),
        ("Morgen", Area, 2500.0, false),
        ("mi2", Area, MI * MI, false),
        ("mi^2", Area, MI * MI, false),
        ("Nmi2", Area, NMI * NMI, false),
        ("Nmi^2", Area, NMI * NMI, false),
        ("Picapt2", Area, PICA * PICA, false),
        ("Picapt^2", Area, PICA * PICA, false),
        ("Pica2", Area, PICA * PICA, false),
        ("Pica^2", Area, PICA * PICA, false),
        ("yd2", Area, YD * YD, false),
        ("yd^2", Area, YD * YD, false),
        ("bit", Information, 1.0, true),
        ("byte", Information, 8.0, true),
    ]
};

const TEMPERATURES: &[(&str, Scale, bool)] = &[
    ("C", Scale::Celsius, false),
    ("cel", Scale::Celsius, false),
    ("F", Scale::Fahrenheit, false),
    ("fah", Scale::Fahrenheit, false),
    ("K", Scale::Kelvin, true),
    ("kel", Scale::Kelvin, true),
    ("Rank", Scale::Rankine, false),
    ("Reau", Scale::Reaumur, false),
];

const METRIC: &[(&str, f64)] = &[
    ("Y", 1e24),
    ("Z", 1e21),
    ("E", 1e18),
    ("P", 1e15),
    ("T", 1e12),
    ("G", 1e9),
    ("M", 1e6),
    ("k", 1e3),
    ("h", 1e2),
    ("e", 1e1),
    ("d", 1e-1),
    ("c", 1e-2),
    ("m", 1e-3),
    ("u", 1e-6),
    ("µ", 1e-6),
    ("n", 1e-9),
    ("p", 1e-12),
    ("f", 1e-15),
    ("a", 1e-18),
    ("z", 1e-21),
    ("y", 1e-24),
];

const BINARY: &[(&str, i32)] = &[("Yi", 80), ("Zi", 70), ("Ei", 60), ("Pi", 50), ("Ti", 40), ("Gi", 30), ("Mi", 20), ("ki", 10)];

/// Единица без приставки: (величина, множитель, шкала, можно ли с приставкой).
fn plain(name: &str) -> Option<(Unit, bool)> {
    if let Some(&(_, kind, factor, prefixed)) = UNITS.iter().find(|u| u.0 == name) {
        return Some((Unit { kind, factor, scale: Scale::None }, prefixed));
    }
    TEMPERATURES.iter().find(|t| t.0 == name).map(|&(_, scale, prefixed)| (Unit { kind: Kind::Temperature, factor: 1.0, scale }, prefixed))
}

/// Единица по имени: сначала как есть, затем с двоичной (только бит и байт) или
/// десятичной приставкой.
fn unit(name: &str) -> Res<Unit> {
    if let Some((u, _)) = plain(name) {
        return Ok(u);
    }
    for &(prefix, power) in BINARY {
        if let Some((mut u, true)) = name.strip_prefix(prefix).and_then(plain) {
            if u.kind == Kind::Information {
                u.factor *= 2f64.powi(power);
                return Ok(u);
            }
        }
    }
    for &(prefix, times) in METRIC {
        if let Some((mut u, true)) = name.strip_prefix(prefix).and_then(plain) {
            // У квадратных и кубических метров приставка входит в степень: км² = 10⁶ м².
            u.factor *= match u.kind {
                Kind::Area => times * times,
                Kind::Volume if name.ends_with('3') => times * times * times,
                _ => times,
            };
            return Ok(u);
        }
    }
    Err(BAD_VALUE)
}

fn to_kelvin(x: f64, u: Unit) -> f64 {
    match u.scale {
        Scale::Celsius => x + 273.15,
        Scale::Fahrenheit => (x - 32.0) * 5.0 / 9.0 + 273.15,
        Scale::Rankine => x * 5.0 / 9.0,
        Scale::Reaumur => x * 1.25 + 273.15,
        _ => x * u.factor,
    }
}

fn from_kelvin(k: f64, u: Unit) -> f64 {
    match u.scale {
        Scale::Celsius => k - 273.15,
        Scale::Fahrenheit => (k - 273.15) * 9.0 / 5.0 + 32.0,
        Scale::Rankine => k * 9.0 / 5.0,
        Scale::Reaumur => (k - 273.15) * 0.8,
        _ => k / u.factor,
    }
}
