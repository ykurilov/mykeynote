//! Инструмент `export`: PDF, PowerPoint, фильм и картинки слайдов через код этапа B (`mk_interop`).
//!
//! Вызов этапа B: `mk_interop::export_pdf(&Document, &FontLibrary, &PdfOptions)`
//! и `mk_interop::export_pptx(&Document)` → байты файла. Вызов включает функция
//! сборки `export` (включена по умолчанию). Без неё инструмент сообщает, что
//! экспорт в этой сборке недоступен.
use mk_core::{DocId, Workspace};
use mk_render::FontLibrary;

use crate::output::{AResult, AgentError, ToolCall, ToolOutput};
use crate::values::Fields;

pub(crate) fn export(ws: &Workspace, fonts: &FontLibrary, doc: &DocId, f: &Fields, call: &ToolCall, motion_blur: bool, movie_frames: Option<&dyn crate::movie_frames::MovieFramesHost>) -> AResult<ToolOutput> {
    let path = call.resolve(f.req_str("path")?);
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let format = match f.str("format")? {
        Some(fmt) if matches!(fmt, "pdf" | "pptx" | "movie" | "m4v" | "mov" | "mp4" | "images") => fmt.to_string(),
        Some(other) => return Err(AgentError::new(format!("cannot export to '{other}': format is pdf, pptx, movie (m4v/mov/mp4) or images"))),
        None if matches!(ext.as_str(), "pdf" | "pptx" | "m4v" | "mov" | "mp4") => ext.clone(),
        None => return Err(AgentError::new("path must end in .pdf, .pptx, .m4v, .mov or .mp4")),
    };
    if format == "images" {
        if !ext.is_empty() {
            return Err(AgentError::new(format!("images export writes a folder: give a folder path without an extension, got {}", path.display())));
        }
        return export_images(ws, fonts, doc, f, &path, movie_frames);
    }
    for key in ["imageFormat", "eachBuildStage"] {
        if f.get(key).is_some() {
            return Err(AgentError::new(format!("{key} applies to format images only")));
        }
    }
    if matches!(format.as_str(), "movie" | "m4v" | "mov" | "mp4") {
        if !matches!(ext.as_str(), "m4v" | "mov" | "mp4") {
            return Err(AgentError::new(format!("movie export needs a path ending in .m4v, .mov or .mp4, got {}", path.display())));
        }
        if format != "movie" && ext != format {
            return Err(AgentError::new(format!("{format} export needs a path ending in .{format}, got {}", path.display())));
        }
        return export_movie(ws, fonts, doc, f, &path, motion_blur, movie_frames);
    }
    // Расширение совпадает с форматом: так экспорт не попадёт поверх .mykey или другого файла.
    if ext != format {
        return Err(AgentError::new(format!("{format} export needs a path ending in .{format}, got {}", path.display())));
    }
    let document = ws.snapshot(doc)?;
    let with_notes = f.bool("withNotes")?.unwrap_or(false);
    if with_notes && format != "pdf" {
        return Err(AgentError::new("withNotes applies to pdf; PowerPoint keeps speaker notes anyway"));
    }
    // Как «Напечатать фон слайда» в окне печати: без фона страница белая.
    let without_background = f.bool("withoutBackground")?.unwrap_or(false);
    if without_background && format != "pdf" {
        return Err(AgentError::new("withoutBackground applies to pdf only"));
    }
    // Как галочки окна печати: стикеры комментариев; поля, номера и имя с датой — лист бумаги.
    let with_comments = f.bool("withComments")?.unwrap_or(false);
    let margins = f.bool("pageMargins")?.unwrap_or(false);
    let numbers = f.bool("slideNumbers")?.unwrap_or(false);
    let name_date = f.bool("nameAndDate")?.unwrap_or(false);
    let paper = f.str("paper")?;
    let sheet_asked = margins || numbers || name_date || paper.is_some();
    if (with_comments || sheet_asked) && format != "pdf" {
        return Err(AgentError::new("withComments, pageMargins, slideNumbers, nameAndDate and paper apply to pdf only"));
    }
    if paper.is_some() && !(margins || numbers || name_date) {
        return Err(AgentError::new("paper needs pageMargins, slideNumbers or nameAndDate: without them each page is the slide itself"));
    }
    let sheet = if sheet_asked {
        let (long, short) = match paper.unwrap_or("a4") {
            "a4" => (842.0, 595.0),
            "letter" => (792.0, 612.0),
            other => return Err(AgentError::new(format!("paper is a4 or letter, got '{other}'"))),
        };
        let size = document.presentation.slide_size;
        let paper = if size.width >= size.height { mk_model::Size::new(long, short) } else { mk_model::Size::new(short, long) };
        let name_date = name_date.then(|| print_name_date(ws, doc, &document)).transpose()?;
        Some(mk_interop::PrintSheet { paper, margins, slide_numbers: numbers, name_date })
    } else {
        None
    };
    // Как «Страницы: Выбранное» в окне печати: только эти слайды, пропущенные тоже, номера прежние.
    let only_slides = match f.array("slides")? {
        Some(_) if format != "pdf" => return Err(AgentError::new("slides applies to pdf only")),
        Some(list) if list.is_empty() => return Err(AgentError::new("slides is empty: list slide numbers or ids, or leave it out for all slides")),
        Some(list) => Some(
            list.iter()
                .map(|v| crate::outline::slide_number(&document.presentation, v).map(|n| document.presentation.slides[n - 1].id.clone()))
                .collect::<AResult<std::collections::HashSet<_>>>()?,
        ),
        None => None,
    };
    let picked = only_slides.as_ref().map(|s| s.len());
    let options = mk_interop::PdfOptions { with_notes, without_background, comments: with_comments, sheet, only_slides, ..Default::default() };
    let (mut bytes, warnings) = render(&format, &document, fonts, &options)?;
    // Как в Keynote: PDF защищённой презентации получает её пароль.
    // PowerPoint с паролем (шифрование Office) пока не поддержан.
    let mut note = "";
    if let Some(protection) = ws.protection(doc)? {
        if format == "pdf" {
            bytes = protect(&bytes, protection.password())?;
            note = ", same password as the presentation";
        } else {
            note = "; note: the PowerPoint copy has no password";
        }
    }
    write_atomically(&path, &bytes)?;
    // Что попало в файл: агент не откроет его в Keynote или PowerPoint, чтобы проверить.
    let n = picked.unwrap_or(document.presentation.slides.len());
    let kept = match (format.as_str(), with_notes) {
        ("pdf", true) => "with speaker notes",
        ("pdf", false) => "without speaker notes",
        _ => "with speaker notes, transitions and builds (effects PowerPoint lacks become the closest one)",
    };
    let mut text = format!("exported {} ({n} slides {kept}, {} KB){note}", path.display(), bytes.len().div_ceil(1024));
    // Как окно «Предупреждения» в приложении: что PowerPoint покажет упрощённо.
    if !warnings.is_empty() {
        text.push_str("\nwarnings:");
        for w in &warnings {
            text.push_str("\n- ");
            text.push_str(w);
        }
    }
    Ok(ToolOutput::text_only(text))
}

#[cfg(feature = "export")]
fn export_movie(ws: &Workspace, fonts: &FontLibrary, doc: &DocId, f: &Fields, path: &std::path::Path, motion_blur: bool, movie_frames: Option<&dyn crate::movie_frames::MovieFramesHost>) -> AResult<ToolOutput> {
    use mk_interop::{MovieCodec, MovieColorSpace, MovieFrameRate, MovieOptions, MoviePlayback, MovieResolution, SlideRange};
    let document = ws.snapshot(doc)?;

    let slide_delay_s = f.num("slideDelay")?.unwrap_or(5.0);
    let build_delay_s = f.num("buildDelay")?.unwrap_or(2.0);
    if !slide_delay_s.is_finite() || slide_delay_s < 0.0 {
        return Err(AgentError::new("slideDelay must be a non-negative finite number"));
    }
    if !build_delay_s.is_finite() || build_delay_s < 0.0 {
        return Err(AgentError::new("buildDelay must be a non-negative finite number"));
    }
    let playback = match f.str("playback")?.unwrap_or("selfPlaying") {
        "selfPlaying" => MoviePlayback::SelfPlaying { slide_delay_s, build_delay_s },
        "recording" => MoviePlayback::Recording,
        other => return Err(AgentError::new(format!("playback is selfPlaying or recording, got '{other}'"))),
    };

    let from_slide = f.uint("fromSlide")?;
    let to_slide = f.uint("toSlide")?;
    let slides = match (from_slide, to_slide) {
        (None, None) => SlideRange::All,
        (from, to) => {
            let total = document.presentation.slides.len() as u32;
            SlideRange::Range { from: from.unwrap_or(1), to: to.unwrap_or(total.max(1)) }
        }
    };

    let width = f.uint("width")?;
    let height = f.uint("height")?;
    let resolution = match f.str("resolution")? {
        None if width.is_some() || height.is_some() => MovieResolution::Custom {
            width: width.unwrap_or(1920),
            height: height.unwrap_or(1080),
        },
        None | Some("1080p") => MovieResolution::P1080,
        Some("720p") => MovieResolution::P720,
        Some("4k") | Some("4K") => MovieResolution::Uhd4K,
        Some("custom") => MovieResolution::Custom {
            width: width.ok_or_else(|| AgentError::new("custom resolution requires width"))?,
            height: height.ok_or_else(|| AgentError::new("custom resolution requires height"))?,
        },
        Some(other) => return Err(AgentError::new(format!("resolution is 720p, 1080p, 4k or custom, got '{other}'"))),
    };

    let frame_rate = match f.get("fps") {
        None => MovieFrameRate::Fps30,
        Some(serde_json::Value::String(s)) => MovieFrameRate::parse(s).ok_or_else(|| {
            AgentError::new(format!(
                "unsupported fps '{s}': use 12, 15, 23.98, 24, 25, 29.97, 30, 50, 59.94 or 60"
            ))
        })?,
        Some(serde_json::Value::Number(n)) => n
            .as_f64()
            .and_then(MovieFrameRate::from_number)
            .ok_or_else(|| {
                AgentError::new(format!(
                    "unsupported fps '{n}': use 12, 15, 23.98, 24, 25, 29.97, 30, 50, 59.94 or 60"
                ))
            })?,
        Some(_) => return Err(AgentError::new("'fps' must be a string or number")),
    };

    let codec = match f.str("codec")?.unwrap_or("h264") {
        "h264" => MovieCodec::H264,
        "hevc" => MovieCodec::Hevc,
        "proRes422" | "prores422" => MovieCodec::ProRes422,
        "proRes4444" | "prores4444" => MovieCodec::ProRes4444,
        other => return Err(AgentError::new(format!("codec is h264, hevc, proRes422 or proRes4444, got '{other}'"))),
    };
    let color_space = match f.str("colorSpace")?.unwrap_or("sdr") {
        "sdr" | "SDR" => MovieColorSpace::Sdr,
        "hdrHlg" | "hlg" | "dolbyVision" => MovieColorSpace::HdrHlg,
        "hdrPq" | "pq" => MovieColorSpace::HdrPq,
        other => return Err(AgentError::new(format!("colorSpace is sdr, hdrHlg or hdrPq, got '{other}'"))),
    };
    let transparent_background = f.bool("transparentBackground")?.unwrap_or(false);
    if color_space != MovieColorSpace::Sdr {
        if !codec.supports_hdr() {
            return Err(AgentError::new(
                "HDR colorSpace is not supported with codec 'h264'; use 'hevc', 'proRes422' or 'proRes4444'",
            ));
        }
        if color_space == MovieColorSpace::HdrHlg && !codec.supports_dolby_vision() {
            return Err(AgentError::new(
                "Dolby Vision 8.4 ('hdrHlg') is supported with codec 'hevc' only; use 'hevc' or colorSpace 'hdrPq'",
            ));
        }
        if transparent_background {
            return Err(AgentError::new(
                "transparentBackground is incompatible with HDR colorSpace; use colorSpace 'sdr' or disable transparentBackground",
            ));
        }
    }

    let options = MovieOptions {
        playback,
        slides,
        resolution,
        frame_rate,
        codec,
        color_space,
        transparent_background,
        motion_blur,
        ..Default::default()
    };
    // Сборки и действия фильм снимает с показа программы, как в окне экспорта.
    let mut show = match movie_frames {
        Some(host) if document.presentation.slides.iter().any(|s| mk_interop::slide_needs_show(s)) => {
            let (width, height) = mk_interop::resolve_movie_dimensions(document.presentation.slide_size, options.resolution)
                .map_err(|e| AgentError::new(format!("movie export failed: {e}")))?;
            let transparent_background = options.transparent_background && options.codec.supports_alpha();
            let request = crate::movie_frames::MovieCaptureRequest { doc, document: &document, width, height, motion_blur, transparent_background };
            Some(host.open(request).map_err(|e| AgentError::new(format!("movie export failed: {e}")))?)
        }
        _ => None,
    };
    let never = std::sync::atomic::AtomicBool::new(false);
    let stats = mk_interop::export_movie_with_show(&document, fonts, &options, path, &never, None, show.as_deref_mut())
        .map_err(|e| AgentError::new(format!("movie export failed: {e}")))?;
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let audio_note = if stats.has_audio { "with audio" } else { "silent" };
    let mut text = format!(
        "exported {} ({} slides, {}×{}, {:.1} s, {} frames, {audio_note}, {} KB)",
        path.display(),
        stats.slide_count,
        stats.width,
        stats.height,
        stats.duration_ms as f64 / 1000.0,
        stats.frame_count,
        bytes.div_ceil(1024)
    );
    if !stats.warnings.is_empty() {
        text.push_str("\nwarnings:");
        for w in &stats.warnings {
            text.push_str("\n- ");
            text.push_str(w);
        }
    }
    Ok(ToolOutput::text_only(text))
}

/// Как «Файл › Экспортировать в › Изображения…»: папка `path`, картинки «Папка.001.jpeg».
#[cfg(feature = "export")]
fn export_images(ws: &Workspace, fonts: &FontLibrary, doc: &DocId, f: &Fields, path: &std::path::Path, movie_frames: Option<&dyn crate::movie_frames::MovieFramesHost>) -> AResult<ToolOutput> {
    use mk_interop::{FolderReplace, ImagesFormat, ImagesOptions, SlideRange};
    let document = ws.snapshot(doc)?;
    let format = match f.str("imageFormat")?.unwrap_or("jpegHigh") {
        "heic" => ImagesFormat::Heic,
        "jpegHigh" | "jpeg" => ImagesFormat::JpegHigh,
        "jpegSmaller" => ImagesFormat::JpegSmaller,
        "png" => ImagesFormat::Png,
        "tiff" => ImagesFormat::Tiff,
        other => return Err(AgentError::new(format!("imageFormat is heic, jpegHigh, jpegSmaller, png or tiff, got '{other}'"))),
    };
    let slides = match (f.uint("fromSlide")?, f.uint("toSlide")?) {
        (None, None) => SlideRange::All,
        (from, to) => SlideRange::Range { from: from.unwrap_or(1), to: to.unwrap_or(document.presentation.slides.len() as u32) },
    };
    let each_build_stage = f.bool("eachBuildStage")?.unwrap_or(false);
    // Стадии считает программа тем же расчётом, что окно экспорта: картинки агента и окна одинаковы.
    // Без щелчков стадий нет: скрытое окно не нужно.
    let build_stages = match movie_frames {
        _ if !each_build_stage || !document.presentation.slides.iter().any(|s| has_steps(s)) => Default::default(),
        Some(host) => host.build_stages(doc, &document).map_err(|e| AgentError::new(format!("images export failed: {e}")))?,
        None => return Err(AgentError::new("eachBuildStage: build stages are computed by the MyKeynote app; open the presentation in MyKeynote and export again")),
    };
    let options = ImagesOptions { slides, format, each_build_stage, build_stages };
    // Как «Заменить» у Keynote, но без окна: прежнюю папку агент заменяет, только если в ней лишь картинки прошлого экспорта.
    let done = mk_interop::export_images_replacing(&document, fonts, &options, path, FolderReplace::OnlyPreviousExport).map_err(|e| AgentError::new(format!("images export failed: {e}")))?;
    let first = done.files.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(ToolOutput::text_only(format!(
        "exported {} images to {} ({first} …, {}×{}, skipped slides left out)",
        done.files.len(),
        path.display(),
        done.width,
        done.height
    )))
}

/// У слайда есть щелчки: сборки или галерея, листаемая по кадрам.
#[cfg(feature = "export")]
fn has_steps(slide: &mk_model::Slide) -> bool {
    !slide.builds.is_empty() || slide.objects.iter().any(|o| matches!(&o.content, mk_model::ObjectContent::Gallery(g) if g.images.len() >= 2))
}

#[cfg(not(feature = "export"))]
fn export_images(_ws: &Workspace, _fonts: &FontLibrary, _doc: &DocId, _f: &Fields, _path: &std::path::Path, _movie_frames: Option<&dyn crate::movie_frames::MovieFramesHost>) -> AResult<ToolOutput> {
    Err(AgentError::new("images export is not available in this build"))
}

#[cfg(not(feature = "export"))]
fn export_movie(_ws: &Workspace, _fonts: &FontLibrary, _doc: &DocId, _f: &Fields, _path: &std::path::Path, _motion_blur: bool, _movie_frames: Option<&dyn crate::movie_frames::MovieFramesHost>) -> AResult<ToolOutput> {
    Err(AgentError::new("movie export is not available in this build"))
}

/// Подпись «Включить имя и дату», как у Keynote: «Имя - 30 ноября 2026 г.» на языке документа.
pub(crate) fn print_name_date(ws: &Workspace, doc: &DocId, document: &mk_model::Document) -> AResult<String> {
    // Как у Keynote: имя файла без расширения, у несохранённого — заголовок.
    let summary = ws.summary(doc)?;
    let name = summary
        .path
        .as_deref()
        .and_then(|p| std::path::Path::new(p).file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(summary.title);
    Ok(mk_model::print_name_date(&name, &document.presentation.locale))
}

#[cfg(feature = "export")]
fn protect(pdf: &[u8], password: &str) -> AResult<Vec<u8>> {
    mk_interop::protect_pdf(pdf, password).map_err(|e| AgentError::new(format!("pdf export failed: {e}")))
}

#[cfg(not(feature = "export"))]
fn protect(_pdf: &[u8], _password: &str) -> AResult<Vec<u8>> {
    Err(AgentError::new("pdf export is not available in this build yet"))
}

/// Пишет во временный файл рядом и переименовывает: читатель не увидит полфайла.
fn write_atomically(path: &std::path::Path, bytes: &[u8]) -> AResult<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| AgentError::new(format!("cannot create {}: {e}", parent.display())))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(AgentError::new(format!("cannot write {}: {e}", path.display())));
    }
    Ok(())
}

#[cfg(feature = "export")]
fn render(format: &str, document: &mk_model::Document, fonts: &FontLibrary, options: &mk_interop::PdfOptions) -> AResult<(Vec<u8>, Vec<String>)> {
    // Незаконченный код этапа B может паниковать (`todo!`): превращаем в понятную ошибку.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match format {
        "pdf" => mk_interop::export_pdf(document, fonts, options).map(|b| (b, Vec::new())),
        _ => mk_interop::export_pptx_with_fonts(document, fonts).map(|(b, report)| (b, report.warnings)),
    }));
    match result {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(e)) => Err(AgentError::new(format!("{format} export failed: {e}"))),
        Err(_) => Err(AgentError::new(format!("{format} export is not finished yet in this build; use snapshot for PNG images"))),
    }
}

#[cfg(not(feature = "export"))]
fn render(format: &str, _document: &mk_model::Document, _fonts: &FontLibrary, _options: &mk_interop::PdfOptions) -> AResult<(Vec<u8>, Vec<String>)> {
    Err(AgentError::new(format!(
        "{format} export is not available in this build yet (it comes with the export module); use snapshot to get PNG images of the slides"
    )))
}

/// Импорт PowerPoint (.pptx) или Keynote (.key): новая презентация (в живом режиме — в окне).
/// Возвращает её id и то, что не удалось перенести.
pub(crate) fn import(ws: &Workspace, path: &std::path::Path, password: Option<&str>) -> AResult<(DocId, Vec<String>)> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (mut document, report) = match ext.as_str() {
        "pptx" => {
            let bytes = std::fs::read(path).map_err(|e| AgentError::new(format!("cannot read {}: {e}", path.display())))?;
            import_pptx(&bytes)?
        }
        "key" => import_keynote(path, password)?,
        _ => {
            return Err(AgentError::new(format!(
                "import reads PowerPoint .pptx and Keynote .key files, got {}; open .mykey files with open_document",
                path.display()
            )));
        }
    };
    if document.presentation.title.trim().is_empty() {
        if let Some(stem) = path.file_stem() {
            document.presentation.title = stem.to_string_lossy().into_owned();
        }
    }
    Ok((ws.add_document(document, mk_core::Origin::Agent), report))
}

#[cfg(feature = "export")]
fn import_pptx(bytes: &[u8]) -> AResult<(mk_model::Document, Vec<String>)> {
    match std::panic::catch_unwind(|| mk_interop::import_pptx(bytes)) {
        Ok(Ok((doc, report))) => Ok((doc, report.skipped)),
        Ok(Err(e)) => Err(AgentError::new(format!("pptx import failed: {e}"))),
        Err(_) => Err(AgentError::new("pptx import failed on this file")),
    }
}

#[cfg(not(feature = "export"))]
fn import_pptx(_bytes: &[u8]) -> AResult<(mk_model::Document, Vec<String>)> {
    Err(AgentError::new("pptx import is not available in this build"))
}

#[cfg(feature = "export")]
fn import_keynote(path: &std::path::Path, password: Option<&str>) -> AResult<(mk_model::Document, Vec<String>)> {
    let hint = |h: &Option<String>| {
        h.as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| format!(" (hint: {})", serde_json::to_string(s).unwrap_or_else(|_| format!("{s:?}"))))
            .unwrap_or_default()
    };
    match mk_interop::import_keynote_path_with_password(path, password) {
        Ok((doc, report)) => Ok((doc, report.skipped)),
        Err(mk_interop::InteropError::PasswordRequired { hint: h }) => {
            Err(AgentError::new(format!("the file is password-protected{}: pass password", hint(&h))))
        }
        Err(mk_interop::InteropError::WrongPassword { hint: h }) => {
            Err(AgentError::new(format!("wrong password{}", hint(&h))))
        }
        Err(e) => Err(AgentError::new(format!("keynote import failed: {e}"))),
    }
}

#[cfg(not(feature = "export"))]
fn import_keynote(_path: &std::path::Path, _password: Option<&str>) -> AResult<(mk_model::Document, Vec<String>)> {
    Err(AgentError::new("keynote import is not available in this build"))
}
