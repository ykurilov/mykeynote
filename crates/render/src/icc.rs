//! Свой профиль ICC Display P3 (версия 4: матрица и кривая), посчитанный из стандартных основных цветов P3.
//! Им помечаются PNG: числа документа остаются те же, как у Keynote при выгрузке картинок.
//! Здесь же разбор матричных ICC-профилей (sRGB, Display P3, Adobe RGB, Rec.2020, ProPhoto и др.)
//! для перевода растровых картинок в Display P3 при рендере PNG.
use std::sync::OnceLock;

const P3_PRIMARIES: [(f64, f64); 3] = [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)];
const D65: (f64, f64) = (0.3127, 0.3290);
/// Белая точка PCS профиля (D50).
const D50: [f64; 3] = [0.9642, 1.0, 0.8249];
const BRADFORD: [[f64; 3]; 3] = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];

type M = [[f64; 3]; 3];

fn mul(a: &M, b: &M) -> M {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    r
}

fn apply(a: &M, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}

fn det(m: &M) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn inverse(m: &M) -> M {
    let d = det(m);
    let c = |r1: usize, c1: usize, r2: usize, c2: usize| m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1];
    [
        [c(1, 1, 2, 2) / d, -c(0, 1, 2, 2) / d, c(0, 1, 1, 2) / d],
        [-c(1, 0, 2, 2) / d, c(0, 0, 2, 2) / d, -c(0, 0, 1, 2) / d],
        [c(1, 0, 2, 1) / d, -c(0, 0, 2, 1) / d, c(0, 0, 1, 1) / d],
    ]
}

fn xyz((x, y): (f64, f64)) -> [f64; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// Колонки — XYZ основных цветов, приведённые к D50 (rXYZ, gXYZ, bXYZ), и матрица приведения (chad).
fn adapted_primaries(primaries: [(f64, f64); 3], white: (f64, f64)) -> ([[f64; 3]; 3], M) {
    let p = primaries.map(xyz);
    let raw: M = [[p[0][0], p[1][0], p[2][0]], [p[0][1], p[1][1], p[2][1]], [p[0][2], p[1][2], p[2][2]]];
    let s = apply(&inverse(&raw), xyz(white));
    let rgb_to_xyz: M = [0, 1, 2].map(|i| [0, 1, 2].map(|j| raw[i][j] * s[j]));
    let (src, dst) = (apply(&BRADFORD, xyz(white)), apply(&BRADFORD, D50));
    let scale: M = [[dst[0] / src[0], 0.0, 0.0], [0.0, dst[1] / src[1], 0.0], [0.0, 0.0, dst[2] / src[2]]];
    let chad = mul(&inverse(&BRADFORD), &mul(&scale, &BRADFORD));
    let m = mul(&chad, &rgb_to_xyz);
    ([0, 1, 2].map(|j| [m[0][j], m[1][j], m[2][j]]), chad)
}

fn adapted() -> ([[f64; 3]; 3], M) {
    adapted_primaries(P3_PRIMARIES, D65)
}

fn inv_p3_to_xyz_d50() -> &'static M {
    static INV: OnceLock<M> = OnceLock::new();
    INV.get_or_init(|| {
        let (p, _) = adapted();
        let m: M = [[p[0][0], p[1][0], p[2][0]], [p[0][1], p[1][1], p[2][1]], [p[0][2], p[1][2], p[2][2]]];
        inverse(&m)
    })
}

fn s15(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&((v * 65536.0).round() as i32).to_be_bytes());
}

fn xyz_tag(v: [f64; 3]) -> Vec<u8> {
    let mut t = b"XYZ \0\0\0\0".to_vec();
    v.iter().for_each(|&x| s15(&mut t, x));
    t
}

fn mluc(text: &str) -> Vec<u8> {
    let utf16: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
    let mut t = b"mluc\0\0\0\0".to_vec();
    for v in [1u32, 12] {
        t.extend_from_slice(&v.to_be_bytes());
    }
    t.extend_from_slice(b"enUS");
    t.extend_from_slice(&(utf16.len() as u32).to_be_bytes());
    t.extend_from_slice(&28u32.to_be_bytes());
    t.extend_from_slice(&utf16);
    t
}

fn build_rgb_icc(name: &str, primaries: [(f64, f64); 3], white: (f64, f64), trc: Vec<u8>) -> Vec<u8> {
    let (primaries, chad) = adapted_primaries(primaries, white);
    let mut chad_tag = b"sf32\0\0\0\0".to_vec();
    chad.iter().flatten().for_each(|&v| s15(&mut chad_tag, v));
    let data: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"desc", mluc(name)),
        (b"cprt", mluc("MyKeynote")),
        (b"wtpt", xyz_tag(D50)),
        (b"rXYZ", xyz_tag(primaries[0])),
        (b"gXYZ", xyz_tag(primaries[1])),
        (b"bXYZ", xyz_tag(primaries[2])),
        (b"rTRC", trc),
        (b"chad", chad_tag),
    ];
    let mut table = Vec::new();
    let mut body = Vec::new();
    let start = 128 + 4 + 12 * (data.len() + 2);
    let mut count = 0u32;
    for (sig, bytes) in &data {
        while body.len() % 4 != 0 {
            body.push(0);
        }
        let at = (start + body.len()) as u32;
        let mut push = |sig: &[u8; 4]| {
            table.extend_from_slice(sig);
            table.extend_from_slice(&at.to_be_bytes());
            table.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            count += 1;
        };
        push(sig);
        if *sig == b"rTRC" {
            // Зелёный и синий — та же кривая.
            push(b"gTRC");
            push(b"bTRC");
        }
        body.extend_from_slice(bytes);
    }
    while body.len() % 4 != 0 {
        body.push(0);
    }
    let size = (start + body.len()) as u32;
    let mut h = Vec::with_capacity(size as usize);
    h.extend_from_slice(&size.to_be_bytes());
    h.extend_from_slice(&[0; 4]);
    h.extend_from_slice(&0x0430_0000u32.to_be_bytes());
    h.extend_from_slice(b"mntrRGB XYZ ");
    for v in [2026u16, 11, 28, 0, 0, 0] {
        h.extend_from_slice(&v.to_be_bytes());
    }
    h.extend_from_slice(b"acspAPPL");
    h.extend_from_slice(&[0; 4 + 4 + 4 + 8 + 4]);
    D50.iter().for_each(|&v| s15(&mut h, v));
    h.extend_from_slice(&[0; 4 + 16 + 28]);
    debug_assert_eq!(h.len(), 128);
    h.extend_from_slice(&count.to_be_bytes());
    h.extend_from_slice(&table);
    h.extend_from_slice(&body);
    h
}

fn srgb_para_trc() -> Vec<u8> {
    // Кривая sRGB как параметрическая функция типа 3.
    let mut trc = b"para\0\0\0\0\0\x03\0\0".to_vec();
    for v in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.040_45] {
        s15(&mut trc, v);
    }
    trc
}

/// Байты профиля «Display P3».
pub fn display_p3_icc() -> Vec<u8> {
    build_rgb_icc("Display P3", P3_PRIMARIES, D65, srgb_para_trc())
}

/// Пересчёт из ICC-профиля картинки в Display P3.
#[derive(Clone, Debug)]
pub(crate) enum IccToP3 {
    /// Профиль уже совпадает с Display P3 (те же основные цвета и кривая) — перевод не нужен.
    Identity,
    /// Матрица (линейный RGB исходника → линейный Display P3) и кривые декодирования (TRC) каналов.
    MatrixTrc {
        matrix: [[f32; 3]; 3],
        trc: [[f32; 256]; 3],
        /// Совпадают ли кривые со стандартной sRGB/P3 и сохраняет ли матрица нейтральный серый.
        skip_gray: bool,
    },
}

fn find_tag<'a>(p: &'a [u8], sig: &[u8; 4]) -> Option<&'a [u8]> {
    if p.len() < 132 || &p[36..40] != b"acsp" {
        return None;
    }
    let count = u32::from_be_bytes([p[128], p[129], p[130], p[131]]) as usize;
    let max_tags = (p.len() - 132) / 12;
    let n = count.min(max_tags);
    for i in 0..n {
        let o = 132 + 12 * i;
        if &p[o..o + 4] == sig {
            let at = u32::from_be_bytes([p[o + 4], p[o + 5], p[o + 6], p[o + 7]]) as usize;
            let len = u32::from_be_bytes([p[o + 8], p[o + 9], p[o + 10], p[o + 11]]) as usize;
            return p.get(at..at.checked_add(len)?);
        }
    }
    None
}

fn read_s15(bytes: &[u8], off: usize) -> Option<f64> {
    let b: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_be_bytes(b) as f64 / 65536.0)
}

fn read_xyz_tag(tag: &[u8]) -> Option<[f64; 3]> {
    if tag.len() < 20 || &tag[0..4] != b"XYZ " {
        return None;
    }
    let v = [read_s15(tag, 8)?, read_s15(tag, 12)?, read_s15(tag, 16)?];
    v.iter().all(|x| x.is_finite()).then_some(v)
}

fn read_trc_tag(tag: &[u8]) -> Option<[f32; 256]> {
    if tag.len() < 12 {
        return None;
    }
    match &tag[0..4] {
        b"curv" => {
            let n = u32::from_be_bytes([tag[8], tag[9], tag[10], tag[11]]) as usize;
            match n {
                0 => Some(std::array::from_fn(|i| i as f32 / 255.0)),
                1 => {
                    let raw = u16::from_be_bytes(tag.get(12..14)?.try_into().ok()?);
                    let gamma = raw as f64 / 256.0;
                    if !gamma.is_finite() || gamma <= 0.0 {
                        return None;
                    }
                    Some(std::array::from_fn(|i| (i as f64 / 255.0).powf(gamma).clamp(0.0, 1.0) as f32))
                }
                _ => {
                    let end = 12usize.checked_add(n.checked_mul(2)?)?;
                    if tag.len() < end {
                        return None;
                    }
                    let entry = |idx: usize| -> f64 {
                        let o = 12 + idx * 2;
                        u16::from_be_bytes([tag[o], tag[o + 1]]) as f64 / 65535.0
                    };
                    Some(std::array::from_fn(|i| {
                        let pos = (i as f64 / 255.0) * (n - 1) as f64;
                        let lo = pos.floor() as usize;
                        let hi = (lo + 1).min(n - 1);
                        let frac = pos - lo as f64;
                        (entry(lo) + (entry(hi) - entry(lo)) * frac).clamp(0.0, 1.0) as f32
                    }))
                }
            }
        }
        b"para" => {
            let ftype = u16::from_be_bytes([tag[8], tag[9]]);
            let param = |idx: usize| -> Option<f64> {
                let v = read_s15(tag, 12 + idx * 4)?;
                v.is_finite().then_some(v)
            };
            let g = param(0)?;
            if g <= 0.0 {
                return None;
            }
            let lut = match ftype {
                0 => std::array::from_fn(|i| (i as f64 / 255.0).powf(g).clamp(0.0, 1.0) as f32),
                1 => {
                    let (a, b) = (param(1)?, param(2)?);
                    if a == 0.0 {
                        return None;
                    }
                    let cut = -b / a;
                    std::array::from_fn(|i| {
                        let x = i as f64 / 255.0;
                        let y = if x >= cut { (a * x + b).max(0.0).powf(g) } else { 0.0 };
                        y.clamp(0.0, 1.0) as f32
                    })
                }
                2 => {
                    let (a, b, c) = (param(1)?, param(2)?, param(3)?);
                    if a == 0.0 {
                        return None;
                    }
                    let cut = -b / a;
                    std::array::from_fn(|i| {
                        let x = i as f64 / 255.0;
                        let y = if x >= cut { (a * x + b).max(0.0).powf(g) + c } else { c };
                        y.clamp(0.0, 1.0) as f32
                    })
                }
                3 => {
                    let (a, b, c, d) = (param(1)?, param(2)?, param(3)?, param(4)?);
                    std::array::from_fn(|i| {
                        let x = i as f64 / 255.0;
                        let y = if x >= d { (a * x + b).max(0.0).powf(g) } else { c * x };
                        y.clamp(0.0, 1.0) as f32
                    })
                }
                4 => {
                    let (a, b, c, d, e, f) = (param(1)?, param(2)?, param(3)?, param(4)?, param(5)?, param(6)?);
                    std::array::from_fn(|i| {
                        let x = i as f64 / 255.0;
                        let y = if x >= d { (a * x + b).max(0.0).powf(g) + e } else { c * x + f };
                        y.clamp(0.0, 1.0) as f32
                    })
                }
                _ => return None,
            };
            Some(lut)
        }
        _ => None,
    }
}

fn trc_matches_srgb(trc: &[f32; 256]) -> bool {
    let srgb = crate::color::srgb_decode_lut();
    trc.iter().zip(srgb.iter()).all(|(a, b)| (a - b).abs() < 0.003)
}

/// Разбирает матрично-кривой ICC-профиль (`RGB` или `GRAY`) в перевод в Display P3.
/// Возвращает `None`, если профиль повреждён или не матричный (тогда картинка переводится как sRGB).
pub(crate) fn rgb_to_p3_from_icc(p: &[u8]) -> Option<IccToP3> {
    if p.len() < 132 || &p[36..40] != b"acsp" {
        return None;
    }
    match &p[16..20] {
        b"RGB " => {
            let r = read_xyz_tag(find_tag(p, b"rXYZ")?)?;
            let g = read_xyz_tag(find_tag(p, b"gXYZ")?)?;
            let b = read_xyz_tag(find_tag(p, b"bXYZ")?)?;
            let r_trc = read_trc_tag(find_tag(p, b"rTRC")?)?;
            let g_trc = read_trc_tag(find_tag(p, b"gTRC")?)?;
            let b_trc = read_trc_tag(find_tag(p, b"bTRC")?)?;
            let src_to_xyz: M = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
            if det(&src_to_xyz).abs() < 1e-6 {
                return None;
            }
            let to_p3 = mul(inv_p3_to_xyz_d50(), &src_to_xyz);
            if !to_p3.iter().flatten().all(|v| v.is_finite()) {
                return None;
            }
            let srgb_trc = trc_matches_srgb(&r_trc) && trc_matches_srgb(&g_trc) && trc_matches_srgb(&b_trc);
            let is_identity_matrix = (0..3).all(|i| (0..3).all(|j| (to_p3[i][j] - if i == j { 1.0 } else { 0.0 }).abs() < 0.005));
            if is_identity_matrix && srgb_trc {
                return Some(IccToP3::Identity);
            }
            let row_sums_unit = to_p3.iter().all(|row| (row[0] + row[1] + row[2] - 1.0).abs() < 0.005);
            let matrix = [0, 1, 2].map(|i| [0, 1, 2].map(|j| to_p3[i][j] as f32));
            Some(IccToP3::MatrixTrc { matrix, trc: [r_trc, g_trc, b_trc], skip_gray: srgb_trc && row_sums_unit })
        }
        b"GRAY" => {
            let k_trc = read_trc_tag(find_tag(p, b"kTRC")?)?;
            if trc_matches_srgb(&k_trc) {
                return Some(IccToP3::Identity);
            }
            Some(IccToP3::MatrixTrc {
                matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                trc: [k_trc, k_trc, k_trc],
                skip_gray: false,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(p: &[u8], sig: &[u8; 4]) -> Option<(usize, usize)> {
        let n = u32::from_be_bytes(p[128..132].try_into().unwrap()) as usize;
        (0..n).map(|i| 132 + 12 * i).find(|&o| &p[o..o + 4] == sig).map(|o| {
            let at = u32::from_be_bytes(p[o + 4..o + 8].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(p[o + 8..o + 12].try_into().unwrap()) as usize;
            (at, len)
        })
    }

    fn read_xyz(p: &[u8], sig: &[u8; 4]) -> [f64; 3] {
        let (at, _) = tag(p, sig).unwrap();
        [0, 1, 2].map(|i| i32::from_be_bytes(p[at + 8 + 4 * i..at + 12 + 4 * i].try_into().unwrap()) as f64 / 65536.0)
    }

    fn curv_gamma(u8fixed8: u16) -> Vec<u8> {
        let mut t = b"curv\0\0\0\0".to_vec();
        t.extend_from_slice(&1u32.to_be_bytes());
        t.extend_from_slice(&u8fixed8.to_be_bytes());
        t
    }

    #[test]
    fn profile_is_well_formed_with_p3_primaries_at_d50() {
        let p = display_p3_icc();
        assert_eq!(u32::from_be_bytes(p[0..4].try_into().unwrap()) as usize, p.len());
        assert_eq!(&p[36..40], b"acsp");
        assert_eq!(&p[12..20], b"mntrRGB ");
        for sig in [b"desc", b"cprt", b"wtpt", b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC", b"chad"] {
            let (at, len) = tag(&p, sig).unwrap_or_else(|| panic!("нет тега {:?}", std::str::from_utf8(sig)));
            assert!(at % 4 == 0 && at + len <= p.len());
        }
        // Опубликованные значения Display P3, приведённые к D50.
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-3);
        assert!(near(read_xyz(&p, b"rXYZ"), [0.5151, 0.2412, -0.0011]), "{:?}", read_xyz(&p, b"rXYZ"));
        assert!(near(read_xyz(&p, b"gXYZ"), [0.2920, 0.6922, 0.0419]), "{:?}", read_xyz(&p, b"gXYZ"));
        assert!(near(read_xyz(&p, b"bXYZ"), [0.1571, 0.0666, 0.7841]), "{:?}", read_xyz(&p, b"bXYZ"));
        let sum = [0, 1, 2].map(|i| read_xyz(&p, b"rXYZ")[i] + read_xyz(&p, b"gXYZ")[i] + read_xyz(&p, b"bXYZ")[i]);
        assert!(near(sum, D50), "белый — D50: {sum:?}");
    }

    #[test]
    fn recognizes_display_p3_and_converts_adobe_rgb_rec2020_and_prophoto() {
        assert!(matches!(rgb_to_p3_from_icc(&display_p3_icc()), Some(IccToP3::Identity)));

        // Adobe RGB (1998): rXYZ.X ≈ 0,610 (> 0,48!), но НЕ Display P3.
        let adobe = build_rgb_icc("Adobe RGB", [(0.64, 0.33), (0.21, 0.71), (0.15, 0.06)], D65, curv_gamma(563));
        assert!(read_xyz(&adobe, b"rXYZ")[0] > 0.60);
        let Some(IccToP3::MatrixTrc { matrix, trc, .. }) = rgb_to_p3_from_icc(&adobe) else {
            panic!("Adobe RGB должен переводиться по своей матрице и кривой, а не считаться Display P3");
        };
        let mut px = [200, 100, 50, 255];
        crate::color::rgba_to_p3(&mut px, &matrix, &trc, false);
        // По точной матрице Adobe RGB → Display P3 (D50) и gamma 563/256: [200,100,50] → [212, 108, 59].
        assert!(px[0].abs_diff(212) <= 2 && px[1].abs_diff(108) <= 2 && px[2].abs_diff(59) <= 2, "Adobe RGB [200,100,50] → P3: {px:?}");

        // Rec.2020: rXYZ.X ≈ 0,673 (> 0,48!), шире Display P3.
        let mut bt2020_trc = b"para\0\0\0\0\0\x03\0\0".to_vec();
        for v in [1.0 / 0.45, 1.0 / 1.099_296_8, 0.099_296_8 / 1.099_296_8, 1.0 / 4.5, 0.081_242_9] {
            s15(&mut bt2020_trc, v);
        }
        let rec2020 = build_rgb_icc("Rec.2020", [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)], D65, bt2020_trc);
        assert!(read_xyz(&rec2020, b"rXYZ")[0] > 0.65);
        let Some(IccToP3::MatrixTrc { matrix, trc, .. }) = rgb_to_p3_from_icc(&rec2020) else {
            panic!("Rec.2020 должен переводиться, а не считаться Display P3");
        };
        // По точной матрице Rec.2020 → Display P3 (D50) и кривой BT.2020: [200,80,50] → [230, 81, 66].
        let mut px2 = [200, 80, 50, 255];
        crate::color::rgba_to_p3(&mut px2, &matrix, &trc, false);
        assert!(px2[0].abs_diff(230) <= 2 && px2[1].abs_diff(81) <= 2 && px2[2].abs_diff(66) <= 2, "Rec.2020 [200,80,50] → P3: {px2:?}");

        // ProPhoto RGB (D50, gamma 1.8): rXYZ.X ≈ 0,798.
        let prophoto = build_rgb_icc("ProPhoto RGB", [(0.7347, 0.2653), (0.1596, 0.8404), (0.0366, 0.0001)], (0.3457, 0.3585), curv_gamma((1.8 * 256.0) as u16));
        assert!(matches!(rgb_to_p3_from_icc(&prophoto), Some(IccToP3::MatrixTrc { .. })));
    }
}
