//! Тригонометрические функции; углы — в радианах.
use super::*;

pub(super) fn call(name: &str, args: &[Arg]) -> Res<Val> {
    let f: fn(f64) -> f64 = match name {
        "SIN" => f64::sin,
        "COS" => f64::cos,
        "TAN" => f64::tan,
        "SINH" => f64::sinh,
        "COSH" => f64::cosh,
        "TANH" => f64::tanh,
        "ASINH" => f64::asinh,
        "ATAN" => f64::atan,
        "DEGREES" | "ГРАДУСЫ" => f64::to_degrees,
        "RADIANS" | "РАДИАНЫ" => f64::to_radians,
        "ASIN" | "ACOS" => {
            let x = fixed(args, 1)?[0].number()?;
            if !(-1.0..=1.0).contains(&x) {
                return Err(BAD_VALUE);
            }
            return n(if name == "ASIN" { x.asin() } else { x.acos() });
        }
        "ACOSH" => {
            let x = fixed(args, 1)?[0].number()?;
            return if x < 1.0 { Err(BAD_VALUE) } else { n(x.acosh()) };
        }
        "ATANH" => {
            let x = fixed(args, 1)?[0].number()?;
            return if x.abs() >= 1.0 { Err(BAD_VALUE) } else { n(x.atanh()) };
        }
        "ATAN2" => {
            let a = fixed(args, 2)?;
            let (x, y) = (a[0].number()?, a[1].number()?);
            if x == 0.0 && y == 0.0 {
                return Err(DIV_ZERO);
            }
            return n(y.atan2(x));
        }
        _ => return Err(UNKNOWN_FUNCTION),
    };
    n(f(fixed(args, 1)?[0].number()?))
}
