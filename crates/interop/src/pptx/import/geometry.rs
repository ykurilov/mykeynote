//! Геометрия фигур: prstGeom → наша геометрия, custGeom → контур 0..1.
use std::collections::HashMap;
use std::f64::consts::PI;

use mk_model::ShapeGeometry;

use super::super::common::num;
use super::super::xml::El;

/// Итог разбора геометрии.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Geo {
    pub geometry: ShapeGeometry,
    /// Добавить к повороту (стрелки влево/вверх/вниз, отражённые фигуры).
    pub extra_rotation: f64,
    /// Поменять ширину и высоту рамки местами (стрелки вверх/вниз).
    pub swap: bool,
    pub is_line: bool,
}

impl Geo {
    fn of(geometry: ShapeGeometry) -> Self {
        Self { geometry, extra_rotation: 0.0, swap: false, is_line: false }
    }
}

fn adjust(prst_geom: &El) -> HashMap<String, f64> {
    let mut m = HashMap::new();
    if let Some(av) = prst_geom.child("avLst") {
        for gd in av.children_named("gd") {
            if let (Some(n), Some(f)) = (gd.attr("name"), gd.attr("fmla")) {
                if let Some(v) = f.strip_prefix("val ").and_then(|v| v.trim().parse::<f64>().ok()) {
                    m.insert(n.to_string(), v);
                }
            }
        }
    }
    m
}

fn poly(points: &[(f64, f64)]) -> ShapeGeometry {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        d.push_str(if i == 0 { "M " } else { " L " });
        d.push_str(&format!("{} {}", num(*x), num(*y)));
    }
    d.push_str(" Z");
    ShapeGeometry::path(d)
}

fn star_default(n: u32) -> f64 {
    match n {
        4 => 12_500.0,
        5 => 19_098.0,
        6 => 28_868.0,
        7 => 34_601.0,
        10 => 42_533.0,
        _ => 37_500.0,
    }
}

/// prstGeom → наша геометрия. `None` — такой фигуры у нас нет.
pub(crate) fn preset(el: &El, w: f64, h: f64, flip_h: bool, flip_v: bool) -> Option<Geo> {
    let name = el.attr("prst").unwrap_or("rect");
    let adj = adjust(el);
    let a = |k: &str, d: f64| adj.get(k).copied().unwrap_or(d) / 100_000.0;
    let ss = w.min(h).max(1e-9);
    let rot180 = |g: ShapeGeometry, flip: bool| Geo { extra_rotation: if flip { 180.0 } else { 0.0 }, ..Geo::of(g) };
    Some(match name {
        "rect" | "flowChartProcess" => Geo::of(ShapeGeometry::Rectangle),
        "roundRect" | "flowChartAlternateProcess" => Geo::of(ShapeGeometry::RoundedRectangle { corner_radius: a("adj", 16_667.0).clamp(0.0, 0.5) * ss }),
        "ellipse" | "flowChartConnector" => Geo::of(ShapeGeometry::Ellipse),
        "triangle" | "flowChartExtract" => {
            let apex = a("adj", 50_000.0);
            if (apex - 0.5).abs() < 1e-6 {
                rot180(ShapeGeometry::Triangle, flip_v)
            } else {
                let x = if flip_h { 1.0 - apex } else { apex };
                let (top, bottom) = if flip_v { (1.0, 0.0) } else { (0.0, 1.0) };
                Geo::of(poly(&[(x, top), (1.0, bottom), (0.0, bottom)]))
            }
        }
        "rtTriangle" if !flip_h && !flip_v => Geo::of(ShapeGeometry::RightTriangle),
        "leftRightArrow" if (a("adj1", 50_000.0) - 0.32).abs() < 0.005 => Geo::of(ShapeGeometry::DoubleArrow),
        "rtTriangle" => {
            let fx = |x: f64| if flip_h { 1.0 - x } else { x };
            let fy = |y: f64| if flip_v { 1.0 - y } else { y };
            Geo::of(poly(&[(fx(0.0), fy(0.0)), (fx(0.0), fy(1.0)), (fx(1.0), fy(1.0))]))
        }
        "diamond" | "flowChartDecision" => Geo::of(ShapeGeometry::Diamond),
        "pentagon" => rot180(ShapeGeometry::Polygon { sides: 5 }, flip_v),
        "heptagon" => rot180(ShapeGeometry::Polygon { sides: 7 }, flip_v),
        "decagon" => Geo::of(ShapeGeometry::Polygon { sides: 10 }),
        "dodecagon" => Geo::of(ShapeGeometry::Polygon { sides: 12 }),
        "hexagon" => {
            let k = (a("adj", 25_000.0) * ss / w).min(0.5);
            Geo::of(poly(&[(0.0, 0.5), (k, 0.0), (1.0 - k, 0.0), (1.0, 0.5), (1.0 - k, 1.0), (k, 1.0)]))
        }
        "octagon" => {
            let kx = (a("adj", 29_289.0) * ss / w).min(0.5);
            let ky = (a("adj", 29_289.0) * ss / h).min(0.5);
            Geo::of(poly(&[(kx, 0.0), (1.0 - kx, 0.0), (1.0, ky), (1.0, 1.0 - ky), (1.0 - kx, 1.0), (kx, 1.0), (0.0, 1.0 - ky), (0.0, ky)]))
        }
        "parallelogram" | "flowChartInputOutput" => {
            let k = if name == "parallelogram" { (a("adj", 25_000.0) * ss / w).min(1.0) } else { 0.2 };
            let pts = [(k, 0.0), (1.0, 0.0), (1.0 - k, 1.0), (0.0, 1.0)];
            let pts: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| (if flip_h { 1.0 - x } else { x }, if flip_v { 1.0 - y } else { y })).collect();
            Geo::of(poly(&pts))
        }
        "trapezoid" => {
            let k = (a("adj", 25_000.0) * ss / w).min(0.5);
            let (top, bottom) = if flip_v { (1.0, 0.0) } else { (0.0, 1.0) };
            Geo::of(poly(&[(0.0, bottom), (k, top), (1.0 - k, top), (1.0, bottom)]))
        }
        "homePlate" | "chevron" => {
            let k = (a("adj", 50_000.0) * ss / w).min(1.0);
            let mut pts = vec![(0.0, 0.0), (1.0 - k, 0.0), (1.0, 0.5), (1.0 - k, 1.0), (0.0, 1.0)];
            if name == "chevron" {
                pts.push((k, 0.5));
            }
            let pts: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| (if flip_h { 1.0 - x } else { x }, y)).collect();
            Geo::of(poly(&pts))
        }
        "plus" => {
            let kx = (a("adj", 25_000.0) * ss / w).min(0.5);
            let ky = (a("adj", 25_000.0) * ss / h).min(0.5);
            Geo::of(poly(&[
                (kx, 0.0),
                (1.0 - kx, 0.0),
                (1.0 - kx, ky),
                (1.0, ky),
                (1.0, 1.0 - ky),
                (1.0 - kx, 1.0 - ky),
                (1.0 - kx, 1.0),
                (kx, 1.0),
                (kx, 1.0 - ky),
                (0.0, 1.0 - ky),
                (0.0, ky),
                (kx, ky),
            ]))
        }
        s if s.starts_with("star") => {
            let n: u32 = s[4..].parse().ok()?;
            let ratio = (a("adj", star_default(n)) * 2.0).clamp(0.05, 1.0);
            rot180(ShapeGeometry::Star { points: n, inner_ratio: ratio }, flip_v && n % 2 == 1)
        }
        "rightArrow" => rot180(ShapeGeometry::Arrow, flip_h),
        "leftArrow" => rot180(ShapeGeometry::Arrow, !flip_h),
        "upArrow" | "downArrow" => {
            let down = (name == "downArrow") != flip_v;
            Geo { extra_rotation: if down { 90.0 } else { 270.0 }, swap: true, ..Geo::of(ShapeGeometry::Arrow) }
        }
        "line" | "straightConnector1" | "bentConnector2" | "bentConnector3" | "bentConnector4" | "bentConnector5" | "curvedConnector2" | "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            Geo { is_line: true, ..Geo::of(ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend: None, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] }) }
        }
        _ => return None,
    })
}

/// custGeom → контур SVG в долях рамки. `None` — в контуре формулы.
pub(crate) fn custom_path(el: &El, w_emu: f64, h_emu: f64, flip_h: bool, flip_v: bool) -> Option<String> {
    let list = el.child("pathLst")?;
    let mut d = String::new();
    for path in list.children_named("path") {
        let pw = path.attr_f64("w").filter(|v| *v > 0.0).unwrap_or(w_emu.max(1.0));
        let ph = path.attr_f64("h").filter(|v| *v > 0.0).unwrap_or(h_emu.max(1.0));
        let norm = |x: f64, y: f64| {
            let (mut nx, mut ny) = (x / pw, y / ph);
            if flip_h {
                nx = 1.0 - nx;
            }
            if flip_v {
                ny = 1.0 - ny;
            }
            (nx, ny)
        };
        let pt = |p: &El| -> Option<(f64, f64)> { Some((p.attr("x")?.parse::<f64>().ok()?, p.attr("y")?.parse::<f64>().ok()?)) };
        let mut cur = (0.0, 0.0);
        let push = |d: &mut String, cmd: &str, pts: &[(f64, f64)]| {
            if !d.is_empty() {
                d.push(' ');
            }
            d.push_str(cmd);
            for &(x, y) in pts {
                let (nx, ny) = norm(x, y);
                d.push_str(&format!(" {} {}", num(nx), num(ny)));
            }
        };
        for c in &path.children {
            let pts: Vec<(f64, f64)> = c.children_named("pt").map(pt).collect::<Option<_>>()?;
            match c.name.as_str() {
                "moveTo" => {
                    push(&mut d, "M", &pts[..1.min(pts.len())]);
                    cur = *pts.first()?;
                }
                "lnTo" => {
                    push(&mut d, "L", &pts[..1.min(pts.len())]);
                    cur = *pts.first()?;
                }
                "quadBezTo" if pts.len() == 2 => {
                    push(&mut d, "Q", &pts);
                    cur = pts[1];
                }
                "cubicBezTo" if pts.len() == 3 => {
                    push(&mut d, "C", &pts);
                    cur = pts[2];
                }
                "arcTo" => {
                    let f = |n: &str| c.attr(n).and_then(|v| v.parse::<f64>().ok());
                    let (wr, hr, st, sw) = (f("wR")?, f("hR")?, f("stAng")? / 60_000.0, f("swAng")? / 60_000.0);
                    let (st, sw) = (st.to_radians(), sw.to_radians());
                    let center = (cur.0 - wr * st.cos(), cur.1 - hr * st.sin());
                    let parts = ((sw.abs() / (PI / 2.0)).ceil() as usize).max(1);
                    let step = sw / parts as f64;
                    let k = 4.0 / 3.0 * (step / 4.0).tan();
                    let at = |t: f64| (center.0 + wr * t.cos(), center.1 + hr * t.sin());
                    let tangent = |t: f64| (-wr * t.sin(), hr * t.cos());
                    for i in 0..parts {
                        let (t0, t1) = (st + step * i as f64, st + step * (i + 1) as f64);
                        let (p0, p1) = (at(t0), at(t1));
                        let (d0, d1) = (tangent(t0), tangent(t1));
                        let c1 = (p0.0 + k * d0.0, p0.1 + k * d0.1);
                        let c2 = (p1.0 - k * d1.0, p1.1 - k * d1.1);
                        push(&mut d, "C", &[c1, c2, p1]);
                        cur = p1;
                    }
                }
                "close" => {
                    if !d.is_empty() {
                        d.push(' ');
                    }
                    d.push('Z');
                }
                _ => return None,
            }
        }
    }
    (!d.is_empty()).then_some(d)
}

#[cfg(test)]
mod tests {
    use super::super::super::xml::parse;
    use super::*;

    #[test]
    fn presets_map_to_our_shapes() {
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 20000"/></a:avLst></a:prstGeom>"#).unwrap();
        assert_eq!(preset(&el, 300.0, 200.0, false, false).unwrap().geometry, ShapeGeometry::RoundedRectangle { corner_radius: 40.0 });
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="upArrow"/>"#).unwrap();
        let g = preset(&el, 100.0, 300.0, false, false).unwrap();
        assert_eq!((g.geometry, g.extra_rotation, g.swap), (ShapeGeometry::Arrow, 270.0, true));
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="star5"/>"#).unwrap();
        assert!(matches!(preset(&el, 1.0, 1.0, false, false).unwrap().geometry, ShapeGeometry::Star { points: 5, .. }));
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="rtTriangle"/>"#).unwrap();
        assert_eq!(preset(&el, 1.0, 1.0, false, false).unwrap().geometry, ShapeGeometry::RightTriangle);
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="leftRightArrow"><a:avLst><a:gd name="adj1" fmla="val 32000"/></a:avLst></a:prstGeom>"#).unwrap();
        assert_eq!(preset(&el, 121.0, 110.0, false, false).unwrap().geometry, ShapeGeometry::DoubleArrow);
        let el = parse(br#"<a:prstGeom xmlns:a="a" prst="cloud"/>"#).unwrap();
        assert!(preset(&el, 1.0, 1.0, false, false).is_none());
    }

    #[test]
    fn custom_path_is_normalized_and_flipped() {
        let el = parse(br#"<a:custGeom xmlns:a="a"><a:pathLst><a:path w="200" h="100"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="200" y="50"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#).unwrap();
        assert_eq!(custom_path(&el, 1.0, 1.0, false, false).unwrap(), "M 0 0 L 1 0.5 Z");
        assert_eq!(custom_path(&el, 1.0, 1.0, true, false).unwrap(), "M 1 0 L 0 0.5 Z");
        let formula = parse(br#"<a:custGeom xmlns:a="a"><a:pathLst><a:path><a:moveTo><a:pt x="l" y="t"/></a:moveTo></a:path></a:pathLst></a:custGeom>"#).unwrap();
        assert!(custom_path(&formula, 1.0, 1.0, false, false).is_none());
    }
}
