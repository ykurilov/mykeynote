//! Операции агента для видео и аудио на слайдах: `addVideo`, `addAudio`,
//! и поля `update` (вкладки «Фильм» и «Аудио» Keynote 14).
use serde_json::Value;

use mk_core::Command;
use mk_model::*;

use super::image::file_name;
use super::{EditCtx, PlannedMedia};
use crate::output::{AResult, AgentError};
use crate::values::{parse_fill, parse_frame, parse_stroke, Fields, MediaSink};

/// Поля `update`, относящиеся к видео, веб-видео, видеотрансляции и аудио.
pub(super) const MEDIA_FIELDS: &[&str] = &[
    "video",
    "audio",
    "url",
    "webTitle",
    "webAuthor",
    "loadOnClick",
    "sourceName",
    "deviceId",
    "scale",
    "mask",
    "cornerRadius",
    "background",
    "poster",
    "posterTimeMs",
    "volume",
    "startOnClick",
    "playAcrossSlides",
    "repeat",
    "trimStartMs",
    "trimEndMs",
];

/// Размер значка аудио, как в Keynote 14 (~6,6 % ширины слайда: 127 пт на 1920 пт).
pub(super) fn audio_badge_side(slide: Size) -> f64 {
    (slide.width * 0.066).round().max(36.0)
}

impl EditCtx<'_> {
    fn load_video_file(&mut self, path: &str, opts: mk_core::MediaInsertOptions) -> AResult<(MediaInfo, Option<MediaInfo>)> {
        let full = self.call.resolve(path);
        let (info, poster, note) = self
            .scratch
            .add_video_from_path_with(&full, opts)
            .map_err(|e| AgentError::new(format!("{}: {}", full.display(), AgentError::from(e))))?;
        self.note_conversion(note);
        let entry = self.scratch.document().media.get(&info.id).expect("только что добавлено").clone();
        self.media.push(PlannedMedia::Picture(entry));
        if let Some(p) = &poster {
            let pe = self.scratch.document().media.get(&p.id).expect("только что добавлен").clone();
            self.media.push(PlannedMedia::Picture(pe));
        }
        Ok((info, poster))
    }

    fn load_slide_audio_file(&mut self, path: &str, opts: mk_core::MediaInsertOptions) -> AResult<MediaInfo> {
        let full = self.call.resolve(path);
        let (info, note) = self
            .scratch
            .add_slide_audio_from_path_with(&full, opts)
            .map_err(|e| AgentError::new(format!("{}: {}", full.display(), AgentError::from(e))))?;
        self.note_conversion(note);
        let entry = self.scratch.document().media.get(&info.id).expect("только что добавлено").clone();
        self.media.push(PlannedMedia::Picture(entry));
        Ok(info)
    }

    fn extract_poster_at(&mut self, media: &MediaId, time_ms: u64) -> AResult<Option<MediaId>> {
        let poster = self.scratch.extract_video_poster(media, time_ms)?;
        if let Some(p) = poster {
            let pe = self.scratch.document().media.get(&p.id).expect("только что добавлен").clone();
            self.media.push(PlannedMedia::Picture(pe));
            return Ok(Some(p.id));
        }
        Ok(None)
    }

    pub(super) fn add_video_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[
            "op",
            "slide",
            "path",
            "frame",
            "poster",
            "posterTimeMs",
            "volume",
            "startOnClick",
            "playAcrossSlides",
            "repeat",
            "trimStartMs",
            "trimEndMs",
            "stroke",
            "description",
            "name",
            "rotation",
            "opacity",
            "optimizeForOlderDevices",
            "optimizeForIos",
            "ref",
        ])?;
        let slide = self.slide_field(f)?;
        let path = f.req_str("path")?;
        let opts = mk_core::MediaInsertOptions {
            optimize_for_older_devices: f.bool("optimizeForOlderDevices")?.unwrap_or(false),
            optimize_for_ios: f.bool("optimizeForIos")?.unwrap_or(false),
        };
        let (info, auto_poster) = self.load_video_file(path, opts)?;
        let size = self.p().slide_size;
        let aspect = info.pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| w as f64 / h as f64).unwrap_or(16.0 / 9.0);
        let frame = match f.get("frame") {
            None => fit_video_frame(size, info.pixel_size, aspect),
            Some(v) => match parse_frame(v, true)? {
                (x, y, w, None) => Frame::new(x, y, w, w / aspect),
                (x, y, w, Some(h)) => Frame::new(x, y, w, h),
            },
        };
        let mut vid = VideoObject::new(info.id.clone());
        vid.duration_ms = info.duration_ms;
        vid.file_name = file_name(path);
        vid.poster = auto_poster.map(|p| p.id);
        if let Some(d) = f.str("description")? {
            vid.description = d.to_string();
        }
        if f.has("stroke") {
            vid.stroke = parse_stroke(&f.map["stroke"], &self.theme())?;
        }
        let start_on_click = f.bool("startOnClick")?;
        apply_video_props(self, f, &mut vid)?;
        let obj = SlideObject::video(frame, vid);
        let obj_id = obj.id.clone();
        self.insert(f, slide.clone(), obj)?;
        if start_on_click == Some(false) {
            self.set_media_start_build(&slide, &obj_id, true, false)?;
        }
        Ok(())
    }

    pub(super) fn add_web_video_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[
            "op",
            "slide",
            "url",
            "frame",
            "webTitle",
            "webAuthor",
            "loadOnClick",
            "poster",
            "fetchPoster",
            "stroke",
            "description",
            "name",
            "rotation",
            "opacity",
            "ref",
        ])?;
        let slide = self.slide_field(f)?;
        let raw_url = f.req_str("url")?;
        let parsed = parse_web_video_url(raw_url).map_err(|e| AgentError::new(e.to_string()))?;
        let mut wv = WebVideoObject::from_parsed(parsed);
        let mut pixel_size: Option<(u32, u32)> = None;
        if f.bool("fetchPoster")? == Some(true) {
            if let Ok(raw) = mk_core::fetch_web_video_metadata(raw_url) {
                wv.title = raw.title;
                wv.author = raw.author;
                pixel_size = raw.pixel_size;
                if let Some(p) = raw.poster {
                    let info = self.scratch.add_media(p.bytes)?;
                    let entry = self.scratch.document().media.get(&info.id).expect("только что добавлено").clone();
                    self.media.push(PlannedMedia::Picture(entry));
                    wv.poster = Some(info.id);
                }
            }
        }
        if let Some(t) = f.str("webTitle")? {
            wv.title = clamp_web_video_meta(t);
        }
        if let Some(a) = f.str("webAuthor")? {
            wv.author = clamp_web_video_meta(a);
        }
        if let Some(loc) = f.bool("loadOnClick")? {
            wv.load_on_click = loc;
        }
        if let Some(p) = f.str("poster")? {
            if p == "none" {
                wv.poster = None;
            } else {
                wv.poster = Some(self.add_image(p)?.id);
            }
        }
        if let Some(d) = f.str("description")? {
            wv.description = d.to_string();
        }
        if f.has("stroke") {
            wv.stroke = parse_stroke(&f.map["stroke"], &self.theme())?;
        }
        let size = self.p().slide_size;
        let aspect = pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| w as f64 / h as f64).unwrap_or(16.0 / 9.0);
        let frame = match f.get("frame") {
            None => fit_video_frame(size, pixel_size, aspect),
            Some(v) => match parse_frame(v, true)? {
                (x, y, w, None) => Frame::new(x, y, w, w / aspect),
                (x, y, w, Some(h)) => Frame::new(x, y, w, h),
            },
        };
        let obj = SlideObject::web_video(frame, wv);
        self.insert(f, slide, obj)
    }

    pub(super) fn add_live_video_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[
            "op",
            "slide",
            "frame",
            "sourceName",
            "deviceId",
            "scale",
            "mask",
            "cornerRadius",
            "background",
            "stroke",
            "preset",
            "description",
            "name",
            "rotation",
            "opacity",
            "ref",
        ])?;
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        let mut lv = LiveVideoObject::default();
        if let Some(name) = f.str("sourceName")? {
            let trimmed = name.trim();
            lv.source_name = (!trimmed.is_empty()).then(|| trimmed.to_string());
        }
        if let Some(dev) = f.str("deviceId")? {
            let trimmed = dev.trim();
            lv.device_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
        }
        if let Some(scale) = f.num("scale")? {
            lv.scale = clamp_live_video_scale(scale);
        }
        if let Some(m) = f.str("mask")? {
            lv.mask = parse_live_video_mask(m)?;
        }
        if let Some(r) = f.num("cornerRadius")? {
            lv.corner_radius = clamp_live_video_corner_radius(r);
        }
        if f.has("background") {
            lv.background = parse_live_video_background(f.get("background"), &theme, self)?;
        }
        if let Some(d) = f.str("description")? {
            lv.description = d.to_string();
        }
        let aspect = lv.mask.aspect_ratio().unwrap_or(16.0 / 9.0);
        let size = self.p().slide_size;
        let mut frame = match f.get("frame") {
            None => fit_live_video_frame(size, aspect),
            Some(v) => match parse_frame(v, true)? {
                (x, y, w, None) => Frame::new(x, y, w, (w / aspect).round()),
                (x, y, w, Some(h)) => Frame::new(x, y, w, h),
            },
        };
        if let Some(ratio) = lv.mask.aspect_ratio() {
            resize_frame_for_aspect(&mut frame, ratio);
        }
        let mut obj = SlideObject::live_video(frame, lv);
        if let Some(n) = f.uint("preset")? {
            let mut styles = theme.keynote_image_styles.clone().unwrap_or_else(builtin_live_video_styles);
            styles.extend(theme.image_styles.clone());
            let style = n
                .checked_sub(1)
                .and_then(|i| styles.get(i as usize))
                .ok_or_else(|| AgentError::new(format!("'preset' must be 1..{}", styles.len())))?;
            obj.apply_image_style(style);
        }
        if f.has("stroke") {
            let stroke = parse_stroke(&f.map["stroke"], &theme)?;
            if let ObjectContent::LiveVideo(lv) = &mut obj.content {
                lv.stroke = stroke;
            }
        }
        self.insert(f, slide, obj)
    }

    pub(super) fn add_audio_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[
            "op",
            "slide",
            "path",
            "frame",
            "volume",
            "startOnClick",
            "playAcrossSlides",
            "repeat",
            "trimStartMs",
            "trimEndMs",
            "description",
            "name",
            "optimizeForOlderDevices",
            "optimizeForIos",
            "ref",
        ])?;
        let slide = self.slide_field(f)?;
        let path = f.req_str("path")?;
        let opts = mk_core::MediaInsertOptions {
            optimize_for_older_devices: f.bool("optimizeForOlderDevices")?.unwrap_or(false),
            optimize_for_ios: f.bool("optimizeForIos")?.unwrap_or(false),
        };
        let info = self.load_slide_audio_file(path, opts)?;
        let size = self.p().slide_size;
        let side = audio_badge_side(size);
        let frame = match f.get("frame") {
            None => Frame::new(((size.width - side) / 2.0).round(), ((size.height - side) / 2.0).round(), side, side),
            Some(Value::Array(a)) if a.len() == 2 => {
                let x = a[0].as_f64().ok_or_else(|| AgentError::new("frame [x, y] must be numbers"))?;
                let y = a[1].as_f64().ok_or_else(|| AgentError::new("frame [x, y] must be numbers"))?;
                Frame::new(x, y, side, side)
            }
            Some(v) => {
                let (x, y, w, h) = parse_frame(v, true)?;
                Frame::new(x, y, w, h.unwrap_or(w))
            }
        };
        let mut aud = AudioObject::new(info.id);
        aud.duration_ms = info.duration_ms;
        aud.file_name = file_name(path);
        if let Some(d) = f.str("description")? {
            aud.description = d.to_string();
        }
        let start_on_click = f.bool("startOnClick")?;
        apply_audio_props(f, &mut aud)?;
        let obj = SlideObject::audio(frame, aud);
        let obj_id = obj.id.clone();
        self.insert(f, slide.clone(), obj)?;
        if start_on_click == Some(false) {
            self.set_media_start_build(&slide, &obj_id, false, false)?;
        }
        Ok(())
    }

    pub(super) fn update_media_fields(&mut self, f: &Fields, slide: &SlideId, o: &mut SlideObject) -> AResult<()> {
        if !MEDIA_FIELDS.iter().any(|k| f.has(k)) {
            return Ok(());
        }
        let start_on_click = f.bool("startOnClick")?;
        if f.has("url") || f.has("webTitle") || f.has("webAuthor") || f.has("loadOnClick") || (f.has("poster") && matches!(o.content, ObjectContent::WebVideo(_))) {
            let ObjectContent::WebVideo(wv) = &mut o.content else {
                return Err(AgentError::new("'url', 'webTitle', 'webAuthor' and 'loadOnClick' apply only to webVideo objects"));
            };
            if let Some(raw_url) = f.str("url")? {
                let parsed = parse_web_video_url(raw_url).map_err(|e| AgentError::new(e.to_string()))?;
                wv.url = parsed.canonical_url;
                wv.provider = parsed.provider;
                wv.video_id = parsed.video_id;
                wv.hash = parsed.hash;
                wv.start_sec = parsed.start_sec;
            }
            if f.has("webTitle") {
                wv.title = f.str("webTitle")?.and_then(clamp_web_video_meta);
            }
            if f.has("webAuthor") {
                wv.author = f.str("webAuthor")?.and_then(clamp_web_video_meta);
            }
            if let Some(loc) = f.bool("loadOnClick")? {
                wv.load_on_click = loc;
            }
            if f.has("poster") {
                wv.poster = match f.str("poster")? {
                    None | Some("none") => None,
                    Some(p) => Some(self.add_image(p)?.id),
                };
            }
            return Ok(());
        }
        if f.has("sourceName")
            || f.has("deviceId")
            || f.has("scale")
            || f.has("mask")
            || f.has("cornerRadius")
            || f.has("background")
        {
            if !matches!(o.content, ObjectContent::LiveVideo(_)) {
                return Err(AgentError::new(
                    "'sourceName', 'deviceId', 'scale', 'mask', 'cornerRadius' and 'background' apply only to liveVideo objects",
                ));
            }
            let theme = self.theme();
            let parsed_bg = if f.has("background") {
                Some(parse_live_video_background(f.get("background"), &theme, self)?)
            } else {
                None
            };
            let ObjectContent::LiveVideo(lv) = &mut o.content else { unreachable!() };
            if f.has("sourceName") {
                lv.source_name = f.str("sourceName")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            }
            if f.has("deviceId") {
                lv.device_id = f.str("deviceId")?.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            }
            if let Some(scale) = f.num("scale")? {
                lv.scale = clamp_live_video_scale(scale);
            }
            if let Some(m) = f.str("mask")? {
                let next_mask = parse_live_video_mask(m)?;
                lv.mask = next_mask;
                if !f.has("lockAspect") {
                    o.lock_aspect = next_mask != LiveVideoMask::Custom;
                }
                if !f.has("frame") {
                    if let Some(ratio) = next_mask.aspect_ratio() {
                        resize_frame_for_aspect(&mut o.frame, ratio);
                    }
                }
            }
            if let Some(r) = f.num("cornerRadius")? {
                lv.corner_radius = clamp_live_video_corner_radius(r);
            }
            if let Some(bg) = parsed_bg {
                lv.background = bg;
            }
            // Несовместимые поля видео/аудио/веб-видео не должны молча теряться рядом с полями liveVideo.
            const LIVE_VIDEO_FIELDS: &[&str] = &["sourceName", "deviceId", "scale", "mask", "cornerRadius", "background"];
            if let Some(bad) = MEDIA_FIELDS.iter().find(|k| !LIVE_VIDEO_FIELDS.contains(k) && f.has(k)) {
                return Err(AgentError::new(format!("'{bad}' does not apply to a liveVideo object")));
            }
            return Ok(());
        }
        if f.has("video") || f.has("poster") || f.has("posterTimeMs") {
            let ObjectContent::Video(vid) = &mut o.content else {
                return Err(AgentError::new("'video', 'poster' and 'posterTimeMs' apply only to video objects"));
            };
            if let Some(path) = f.str("video")? {
                let (info, poster) = self.load_video_file(path, mk_core::MediaInsertOptions::default())?;
                vid.media = info.id;
                vid.duration_ms = info.duration_ms;
                vid.file_name = file_name(path);
                vid.poster = poster.map(|p| p.id);
                vid.poster_time_ms = 0;
                vid.trim_start_ms = 0;
                vid.trim_end_ms = None;
            }
            apply_video_props(self, f, vid)?;
            if let Some(soc) = start_on_click {
                self.set_media_start_build(slide, &o.id, true, soc)?;
            }
            return Ok(());
        }
        if f.has("audio") {
            let ObjectContent::Audio(aud) = &mut o.content else {
                return Err(AgentError::new("'audio' applies only to audio objects"));
            };
            if let Some(path) = f.str("audio")? {
                let info = self.load_slide_audio_file(path, mk_core::MediaInsertOptions::default())?;
                aud.media = info.id;
                aud.duration_ms = info.duration_ms;
                aud.file_name = file_name(path);
                aud.trim_start_ms = 0;
                aud.trim_end_ms = None;
            }
            apply_audio_props(f, aud)?;
            if let Some(soc) = start_on_click {
                self.set_media_start_build(slide, &o.id, false, soc)?;
            }
            return Ok(());
        }
        let is_video = match &mut o.content {
            ObjectContent::Video(vid) => {
                apply_video_props(self, f, vid)?;
                true
            }
            ObjectContent::Audio(aud) => {
                apply_audio_props(f, aud)?;
                false
            }
            _ => {
                return Err(AgentError::new(
                    "media fields (volume, startOnClick, playAcrossSlides, repeat, trimStartMs, trimEndMs) apply only to video or audio objects",
                ));
            }
        };
        if let Some(soc) = start_on_click {
            self.set_media_start_build(slide, &o.id, is_video, soc)?;
        }
        Ok(())
    }

    fn set_media_start_build(
        &mut self,
        slide: &SlideId,
        object: &ObjectId,
        is_video: bool,
        start_on_click: bool,
    ) -> AResult<()> {
        let mut builds = self
            .p()
            .slide(slide)
            .ok_or_else(|| AgentError::new("slide not found"))?
            .builds
            .clone();
        set_media_start_on_click_in_builds(&mut builds, object, is_video, start_on_click);
        self.push(Command::SetBuilds { slide: slide.clone(), builds }).map(drop)
    }
}

fn fit_video_frame(slide: Size, pixel_size: Option<(u32, u32)>, aspect: f64) -> Frame {
    let (w, h) = match pixel_size {
        Some((pw, ph)) if pw > 0 && ph > 0 => {
            let (pw, ph) = (pw as f64, ph as f64);
            let s = (slide.width / pw).min(slide.height / ph).min(1.0);
            ((pw * s).round(), (ph * s).round())
        }
        _ => {
            let (bw, bh) = (slide.width * 0.8, slide.height * 0.8);
            if bw / bh > aspect { ((bh * aspect).round(), bh.round()) } else { (bw.round(), (bw / aspect).round()) }
        }
    };
    Frame::new(((slide.width - w) / 2.0).round(), ((slide.height - h) / 2.0).round(), w, h)
}

fn fit_live_video_frame(slide: Size, aspect: f64) -> Frame {
    let (bw, bh) = (slide.width * 0.673, slide.height * 0.673);
    let (w, h) = if bw / bh > aspect {
        ((bh * aspect).round(), bh.round())
    } else {
        (bw.round(), (bw / aspect).round())
    };
    Frame::new(((slide.width - w) / 2.0).round(), ((slide.height - h) / 2.0).round(), w, h)
}

pub(super) fn resize_frame_for_aspect(frame: &mut Frame, ratio: f64) {
    if !ratio.is_finite() || ratio <= 0.0 {
        return;
    }
    let cx = frame.x + frame.width / 2.0;
    let cy = frame.y + frame.height / 2.0;
    let cur_aspect = frame.width / frame.height.max(1.0);
    let (new_w, new_h) = if cur_aspect > ratio {
        let h = frame.height.round().max(40.0);
        ((h * ratio).round().max(40.0), h)
    } else {
        let w = frame.width.round().max(40.0);
        (w, (w / ratio).round().max(40.0))
    };
    frame.x = (cx - new_w / 2.0).round();
    frame.y = (cy - new_h / 2.0).round();
    frame.width = new_w;
    frame.height = new_h;
}

fn parse_live_video_mask(s: &str) -> AResult<LiveVideoMask> {
    LiveVideoMask::parse(s).ok_or_else(|| {
        AgentError::new(format!(
            "unknown mask '{s}': expected 16:9, 4:3, 2:3, square, circle, or custom"
        ))
    })
}

fn parse_live_video_background(v: Option<&Value>, theme: &Theme, media: &mut dyn MediaSink) -> AResult<Option<Fill>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s == "none" => Ok(None),
        Some(other) => {
            let fill = parse_fill(other, theme, media)?;
            Ok(match fill {
                Fill::None => None,
                f => Some(f),
            })
        }
    }
}

fn parse_repeat(s: &str) -> AResult<MediaRepeat> {
    match s {
        "none" => Ok(MediaRepeat::None),
        "loop" => Ok(MediaRepeat::Loop),
        "loopBackAndForth" => Ok(MediaRepeat::LoopBackAndForth),
        other => Err(AgentError::new(format!("unknown repeat '{other}': none, loop or loopBackAndForth"))),
    }
}

fn apply_common_media_props(
    f: &Fields,
    volume: &mut f64,
    play_across_slides: &mut bool,
    repeat: &mut MediaRepeat,
    trim_start_ms: &mut u64,
    trim_end_ms: &mut Option<u64>,
) -> AResult<()> {
    if let Some(v) = f.num_in("volume", 0.0, 1.0)? {
        *volume = v;
    }
    if let Some(v) = f.bool("playAcrossSlides")? {
        *play_across_slides = v;
    }
    if let Some(r) = f.str("repeat")? {
        *repeat = parse_repeat(r)?;
    }
    if let Some(ms) = f.uint("trimStartMs")? {
        *trim_start_ms = ms as u64;
    }
    if f.has("trimEndMs") {
        *trim_end_ms = match f.get("trimEndMs") {
            None | Some(Value::Null) => None,
            Some(_) => Some(f.uint("trimEndMs")?.unwrap_or(0) as u64),
        };
    }
    if let Some(end) = *trim_end_ms {
        if end < *trim_start_ms {
            return Err(AgentError::new("trimEndMs must be >= trimStartMs"));
        }
    }
    Ok(())
}

fn apply_video_props(ctx: &mut EditCtx<'_>, f: &Fields, vid: &mut VideoObject) -> AResult<()> {
    apply_common_media_props(
        f,
        &mut vid.volume,
        &mut vid.play_across_slides,
        &mut vid.repeat,
        &mut vid.trim_start_ms,
        &mut vid.trim_end_ms,
    )?;
    if let Some(ms) = f.uint("posterTimeMs")? {
        vid.poster_time_ms = ms as u64;
        if !f.has("poster") {
            match ctx.extract_poster_at(&vid.media, vid.poster_time_ms)? {
                Some(pid) => vid.poster = Some(pid),
                None => {
                    return Err(AgentError::new(format!(
                        "не удалось извлечь кадр-заставку видео в момент {} мс (передайте свой файл через poster или проверьте видеофайл)",
                        vid.poster_time_ms
                    )));
                }
            }
        }
    }
    if f.has("poster") {
        vid.poster = match f.get("poster") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s == "none" => None,
            Some(Value::String(path)) => Some(ctx.add_image(path)?.id),
            Some(_) => return Err(AgentError::new("'poster' must be an image file path, \"none\", or null")),
        };
    }
    Ok(())
}

fn apply_audio_props(f: &Fields, aud: &mut AudioObject) -> AResult<()> {
    apply_common_media_props(
        f,
        &mut aud.volume,
        &mut aud.play_across_slides,
        &mut aud.repeat,
        &mut aud.trim_start_ms,
        &mut aud.trim_end_ms,
    )
}
