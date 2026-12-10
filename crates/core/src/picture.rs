//! Картинка при вставке, как в Keynote: PNG, JPEG, GIF, WebP и SVG — как есть
//! (при включённой оптимизации для старых устройств или iPhone/iPad WebP переводится в JPEG/PNG);
//! TIFF становится PNG; HEIC, AVIF, BMP, JPEG 2000 и PDF (первая страница) переводит в растр macOS (`sips`).
//! PDF сохраняет свой размер в пунктах («Исходный размер»), а пикселей у него
//! втрое больше — чтобы на экране Retina и в выгрузке он оставался резким.
use mk_model::sniff_mime;

use crate::media_file::{ConversionNote, MediaInsertOptions};
use crate::CoreError;

/// Картинка, готовая лечь в медиатеку документа.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedPicture {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// Размер в пунктах для «Исходного размера» и пропорций; у растра — пиксели.
    pub pixel_size: Option<(u32, u32)>,
    /// Пояснение, если картинка была преобразована или её оптимизация не удалась.
    pub conversion_note: Option<ConversionNote>,
}

/// Во сколько раз пикселей у PDF больше, чем пунктов, и предел стороны.
const PDF_SCALE: u32 = 3;
const PDF_MAX_SIDE: u32 = 6000;

#[derive(Clone, Copy)]
enum MacPictureKind {
    Pdf,
    Heif,
    Avif,
    Bmp,
    Jp2,
}

impl MacPictureKind {
    #[cfg(target_os = "macos")]
    fn ext(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Heif => "heic",
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Jp2 => "jp2",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Heif => "HEIC",
            Self::Avif => "AVIF",
            Self::Bmp => "BMP",
            Self::Jp2 => "JPEG 2000",
        }
    }
}

pub fn prepare_picture(bytes: Vec<u8>) -> Result<PreparedPicture, CoreError> {
    prepare_picture_with(bytes, MediaInsertOptions::default())
}

/// Подготовить картинку с учётом настроек совместимости форматов при вставке.
pub fn prepare_picture_with(bytes: Vec<u8>, opts: MediaInsertOptions) -> Result<PreparedPicture, CoreError> {
    if let Some(mime) = sniff_mime(&bytes) {
        if mime == "image/webp" && (opts.optimize_for_older_devices || opts.optimize_for_ios) {
            if is_animated_webp(&bytes) {
                let pixel_size = pixel_size(&bytes, mime);
                return Ok(PreparedPicture {
                    bytes,
                    mime,
                    pixel_size,
                    conversion_note: Some(ConversionNote::alert(
                        "Анимированный WebP оставлен без преобразования, чтобы сохранить анимацию.",
                    )),
                });
            }
            match webp_to_compatible(&bytes) {
                Ok(p) => return Ok(p),
                Err(_) => {
                    let pixel_size = pixel_size(&bytes, mime);
                    return Ok(PreparedPicture {
                        bytes,
                        mime,
                        pixel_size,
                        conversion_note: Some(ConversionNote::alert(
                            "Оптимизация изображения не удалась — файл вставлен в исходном формате.",
                        )),
                    });
                }
            }
        }
        let pixel_size = pixel_size(&bytes, mime);
        return Ok(PreparedPicture { bytes, mime, pixel_size, conversion_note: None });
    }
    if is_tiff(&bytes) {
        return tiff_to_png(&bytes);
    }
    if let Some(kind) = detect_macos_picture(&bytes) {
        return via_macos(&bytes, kind);
    }
    Err(CoreError::Invalid("неизвестный формат картинки: нужен PNG, JPEG, GIF, WebP, SVG, TIFF, BMP, HEIC, AVIF, JPEG 2000 или PDF".into()))
}

/// Проверить, является ли WebP анимированным (флаг анимации в чанке `VP8X` или наличие `ANIM`/`ANMF`).
pub fn is_animated_webp(b: &[u8]) -> bool {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return false;
    }
    let mut pos = 12usize;
    while pos + 8 <= b.len() {
        let fourcc = &b[pos..pos + 4];
        let size = u32::from_le_bytes([b[pos + 4], b[pos + 5], b[pos + 6], b[pos + 7]]) as usize;
        let data_start = pos + 8;
        if fourcc == b"ANIM" || fourcc == b"ANMF" {
            return true;
        }
        if fourcc == b"VP8X" && data_start < b.len() && (b[data_start] & 0x02) != 0 {
            return true;
        }
        let padded = size.saturating_add(size & 1);
        let Some(next) = data_start.checked_add(padded) else {
            break;
        };
        if next <= pos {
            break;
        }
        pos = next;
    }
    false
}

fn detect_macos_picture(b: &[u8]) -> Option<MacPictureKind> {
    if is_pdf(b) {
        Some(MacPictureKind::Pdf)
    } else if is_heif(b) {
        Some(MacPictureKind::Heif)
    } else if is_avif(b) {
        Some(MacPictureKind::Avif)
    } else if is_bmp(b) {
        Some(MacPictureKind::Bmp)
    } else if is_jp2(b) {
        Some(MacPictureKind::Jp2)
    } else {
        None
    }
}

fn is_tiff(b: &[u8]) -> bool {
    b.starts_with(b"II*\0") || b.starts_with(b"MM\0*")
}

fn is_pdf(b: &[u8]) -> bool {
    b.starts_with(b"%PDF")
}

fn is_bmp(b: &[u8]) -> bool {
    b.len() >= 14 && b.starts_with(b"BM")
}

/// HEIC/HEIF: контейнер `ftyp` с маркой heic, heix, hevc, mif1 и подобными.
fn is_heif(b: &[u8]) -> bool {
    b.get(4..8) == Some(b"ftyp") && b.get(8..12).is_some_and(|brand| [&b"heic"[..], b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1"].contains(&brand))
}

/// AVIF: контейнер `ftyp` с маркой `avif` или `avis`.
fn is_avif(b: &[u8]) -> bool {
    b.get(4..8) == Some(b"ftyp") && b.get(8..12).is_some_and(|brand| brand == b"avif" || brand == b"avis")
}

/// JPEG 2000: контейнер JP2 (`00 00 00 0C 6A 50 20 20`) или сырой codestream (`FF 4F FF 51`).
fn is_jp2(b: &[u8]) -> bool {
    b.starts_with(b"\x00\x00\x00\x0cjP  ") || b.starts_with(&[0xFF, 0x4F, 0xFF, 0x51])
}

/// Перевести WebP в совместимый PNG (если есть прозрачность) или JPEG 90% (если непрозрачный).
fn webp_to_compatible(bytes: &[u8]) -> Result<PreparedPicture, CoreError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .map_err(|e| CoreError::Invalid(format!("WebP не читается: {e}")))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let has_alpha = rgba.pixels().any(|p| p.0[3] < 255);
    if has_alpha {
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png)
            .map_err(|e| CoreError::Invalid(format!("WebP не переводится в PNG: {e}")))?;
        Ok(PreparedPicture {
            bytes: out.into_inner(),
            mime: "image/png",
            pixel_size: Some((w, h)),
            conversion_note: Some(ConversionNote::info("Изображение WebP преобразовано в PNG для совместимости.")),
        })
    } else {
        let rgb = img.to_rgb8();
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
        enc.encode_image(&rgb)
            .map_err(|e| CoreError::Invalid(format!("WebP не переводится в JPEG: {e}")))?;
        Ok(PreparedPicture {
            bytes: out,
            mime: "image/jpeg",
            pixel_size: Some((w, h)),
            conversion_note: Some(ConversionNote::info("Изображение WebP преобразовано в JPEG для совместимости.")),
        })
    }
}

fn tiff_to_png(bytes: &[u8]) -> Result<PreparedPicture, CoreError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Tiff).map_err(|e| CoreError::Invalid(format!("TIFF не читается: {e}")))?;
    let (w, h) = (img.width(), img.height());
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| CoreError::Invalid(format!("TIFF не переводится в PNG: {e}")))?;
    Ok(PreparedPicture {
        bytes: out.into_inner(),
        mime: "image/png",
        pixel_size: Some((w, h)),
        conversion_note: Some(ConversionNote::info("Изображение TIFF преобразовано в PNG.")),
    })
}

#[cfg(not(target_os = "macos"))]
fn via_macos(_: &[u8], kind: MacPictureKind) -> Result<PreparedPicture, CoreError> {
    Err(CoreError::Invalid(format!("{} вставляется только на macOS", kind.label())))
}

#[cfg(target_os = "macos")]
fn via_macos(bytes: &[u8], kind: MacPictureKind) -> Result<PreparedPicture, CoreError> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let pdf = matches!(kind, MacPictureKind::Pdf);
    let dir = std::env::temp_dir().join(format!("mykeynote-picture-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(io)?;
    let result = (|| {
        let src = dir.join(format!("in.{}", kind.ext()));
        std::fs::write(&src, bytes).map_err(io)?;
        let props = sips(&["-g", "pixelWidth", "-g", "pixelHeight", "-g", "hasAlpha"], &src, None)?;
        let num = |key: &str| props.lines().find_map(|l| l.trim().strip_prefix(key)?.trim().parse::<f64>().ok());
        let (w, h) = (num("pixelWidth:"), num("pixelHeight:"));
        let size = w.zip(h).map(|(w, h)| (w.round().max(1.0) as u32, h.round().max(1.0) as u32));
        let alpha = props.lines().any(|l| l.trim() == "hasAlpha: yes");
        let (format, mime, ext) = if pdf || alpha { ("png", "image/png", "png") } else { ("jpeg", "image/jpeg", "jpg") };
        let out = dir.join(format!("out.{ext}"));
        let mut args = vec!["-s", "format", format];
        let side;
        if pdf {
            let (w, h) = size.ok_or_else(|| CoreError::Invalid("у PDF нет размера страницы".into()))?;
            side = (w.max(h) * PDF_SCALE).min(PDF_MAX_SIDE).to_string();
            args.extend(["-Z", side.as_str()]);
        } else {
            args.extend(["-s", "formatOptions", "90"]);
        }
        sips(&args, &src, Some(&out))?;
        let bytes = std::fs::read(&out).map_err(io)?;
        let pixel_size = if pdf { size } else { pixel_size(&bytes, mime).or(size) };
        let target_label = if mime == "image/png" { "PNG" } else { "JPEG" };
        Ok(PreparedPicture {
            bytes,
            mime,
            pixel_size,
            conversion_note: Some(ConversionNote::info(format!(
                "Изображение {} преобразовано в {target_label}.",
                kind.label()
            ))),
        })
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(target_os = "macos")]
fn sips(args: &[&str], src: &std::path::Path, out: Option<&std::path::Path>) -> Result<String, CoreError> {
    let mut cmd = std::process::Command::new("/usr/bin/sips");
    cmd.args(args).arg(src);
    if let Some(out) = out {
        cmd.arg("--out").arg(out);
    }
    let o = cmd.output().map_err(io)?;
    if !o.status.success() {
        return Err(CoreError::Invalid(format!("картинка не переводится: {}", String::from_utf8_lossy(&o.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

#[cfg(target_os = "macos")]
fn io(e: std::io::Error) -> CoreError {
    CoreError::Invalid(format!("картинка не переводится: {e}"))
}

fn pixel_size(bytes: &[u8], mime: &str) -> Option<(u32, u32)> {
    mk_model::picture_pixel_size(bytes, mime)
}

