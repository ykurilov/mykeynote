//! Действия объекта → эффекты PowerPoint: путь (presetClass path, p:animMotion),
//! «Вращение» (p:animRot), «Увеличение/уменьшение» (p:animScale),
//! «Прозрачность», акценты (presetClass emph).
use mk_model::*;

use super::super::xml::Xml;
use super::anim::{behavior, Ids};

/// Номер эффекта PowerPoint и подтип. Отскок, зеркально и расширение в
/// PowerPoint — «Пульсация»; подтип хранит, каким был наш акцент.
pub(crate) fn action_preset(effect: &BuildEffect) -> (u32, u32) {
    match effect {
        BuildEffect::Move { .. } => (0, 0),
        BuildEffect::Rotate { .. } => (8, 0),
        BuildEffect::Resize { .. } => (6, 0),
        BuildEffect::Opacity { .. } => (9, 0),
        BuildEffect::Emphasis { kind } => match kind {
            Emphasis::Pulse => (26, 0),
            Emphasis::Bounce => (26, 1),
            Emphasis::Flip => (26, 2),
            Emphasis::Pop => (26, 3),
            Emphasis::Blink => (35, 0),
            Emphasis::Jiggle => (32, 0),
        },
        _ => (0, 0),
    }
}

pub(crate) fn action_class(effect: &BuildEffect) -> &'static str {
    if matches!(effect, BuildEffect::Move { .. }) {
        "path"
    } else {
        "emph"
    }
}

/// Разгон и торможение — атрибуты accel/decel узла эффекта (доли 1/100000).
pub(crate) fn acceleration_attrs(effect: &BuildEffect) -> Vec<(&'static str, String)> {
    let a = match effect {
        BuildEffect::Move { acceleration, .. } | BuildEffect::Rotate { acceleration, .. } | BuildEffect::Resize { acceleration, .. } | BuildEffect::Opacity { acceleration, .. } => *acceleration,
        _ => return Vec::new(),
    };
    match a {
        Acceleration::None => Vec::new(),
        Acceleration::EaseIn => vec![("accel", "50000".into())],
        Acceleration::EaseOut => vec![("decel", "50000".into())],
        Acceleration::EaseInOut => vec![("accel", "50000".into()), ("decel", "50000".into())],
    }
}

fn num(v: f64) -> String {
    let r = (v * 1_000_000.0).round() / 1_000_000.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

/// Путь p:animMotion в долях размера слайда от места объекта: прямые (L) или
/// кривые Безье (C), эквивалентные нашей кривой через все точки.
pub(crate) fn motion_path(points: &[PathPoint], curved: bool, size: Size) -> String {
    let all: Vec<(f64, f64)> = std::iter::once((0.0, 0.0)).chain(points.iter().map(|p| (p.x / size.width, p.y / size.height))).collect();
    let pt = |p: (f64, f64)| format!("{} {}", num(p.0), num(p.1));
    let mut d = String::from("M 0 0");
    for i in 1..all.len() {
        if curved {
            let p0 = all[i.saturating_sub(2)];
            let p1 = all[i - 1];
            let p2 = all[i];
            let p3 = all[(i + 1).min(all.len() - 1)];
            let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
            let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
            d.push_str(&format!(" C {} {} {}", pt(c1), pt(c2), pt(p2)));
        } else {
            d.push_str(&format!(" L {}", pt(all[i])));
        }
    }
    d.push_str(" E");
    d
}

/// Поведение с повтором обратно (autoRev): длится `dur`, туда — половина.
fn rev_behavior(x: &mut Xml, ids: &mut Ids, dur: u32, spid: u32, attr: Option<&[&str]>) {
    // behavior() пишет обычный cTn; для autoRev — свой, с половиной длительности.
    x.el("p:cBhvr", &[], |x| {
        x.empty("p:cTn", &[("id", ids.next()), ("dur", (dur / 2).max(1).to_string()), ("autoRev", "1".into()), ("fill", "hold".into())]);
        x.el("p:tgtEl", &[], |x| x.empty("p:spTgt", &[("spid", spid.to_string())]));
        if let Some(names) = attr {
            x.el("p:attrNameLst", &[], |x| {
                for n in names {
                    x.text_el("p:attrName", &[], n);
                }
            });
        }
    });
}

pub(crate) fn action_behaviors(x: &mut Xml, ids: &mut Ids, b: &Build, spid: u32, size: Size) {
    let dur = b.duration_ms.max(1);
    let d = dur.to_string();
    match &b.effect {
        BuildEffect::Move { points, curved, align_to_path, .. } => {
            let path = motion_path(points, *curved, size);
            let mut attrs = vec![("origin", "layout".to_string()), ("path", path), ("pathEditMode", "relative".into())];
            if *align_to_path {
                attrs.push(("rAng", "0".into()));
            }
            attrs.push(("ptsTypes", String::new()));
            x.el("p:animMotion", &attrs, |x| {
                behavior(x, ids, &d, None, spid, None, Some(&["ppt_x", "ppt_y"]));
            });
        }
        BuildEffect::Rotate { degrees, .. } => {
            x.el("p:animRot", &[("by", ((degrees * 60000.0).round() as i64).to_string())], |x| behavior(x, ids, &d, None, spid, None, Some(&["r"])));
        }
        BuildEffect::Resize { percent, .. } => {
            let by = ((percent * 1000.0).round() as i64).to_string();
            x.el("p:animScale", &[], |x| {
                behavior(x, ids, &d, None, spid, None, None);
                x.empty("p:by", &[("x", by.clone()), ("y", by)]);
            });
        }
        BuildEffect::Opacity { opacity, .. } => {
            let v = num(*opacity);
            x.el("p:set", &[], |x| {
                behavior(x, ids, &d, None, spid, None, Some(&["style.opacity"]));
                x.el("p:to", &[], |x| x.empty("p:strVal", &[("val", v.clone())]));
            });
            x.el("p:animEffect", &[("filter", "image".into()), ("prLst", format!("opacity: {v}"))], |x| behavior(x, ids, &d, None, spid, None, None));
        }
        BuildEffect::Emphasis { kind: Emphasis::Blink } => {
            x.el("p:anim", &[("calcmode", "discrete".into()), ("valueType", "str".into())], |x| {
                behavior(x, ids, &d, None, spid, None, Some(&["style.visibility"]));
                x.el("p:tavLst", &[], |x| {
                    for (i, v) in ["hidden", "visible", "hidden", "visible"].iter().enumerate() {
                        x.el("p:tav", &[("tm", (i * 25000).to_string())], |x| x.el("p:val", &[], |x| x.empty("p:strVal", &[("val", (*v).into())])));
                    }
                });
            });
        }
        BuildEffect::Emphasis { kind: Emphasis::Jiggle } => {
            x.el("p:animRot", &[("by", "240000".into())], |x| rev_behavior(x, ids, dur, spid, Some(&["r"])));
        }
        BuildEffect::Emphasis { .. } => {
            x.el("p:animScale", &[], |x| {
                rev_behavior(x, ids, dur, spid, None);
                x.empty("p:by", &[("x", "105000".into()), ("y", "105000".into())]);
            });
        }
        _ => {}
    }
}
