//! p:transition и p:timing → переход слайда и появления объектов.
use std::collections::HashMap;

use mk_model::*;

use super::super::export::subtype_direction;
use super::super::xml::El;
use super::Importer;

fn dir(el: &El, default: Direction) -> Direction {
    match el.attr("dir") {
        Some("l") => Direction::Left,
        Some("r") => Direction::Right,
        Some("u") => Direction::Up,
        Some("d") => Direction::Down,
        _ => default,
    }
}

fn effect_of(t: &El) -> Option<Option<TransitionEffect>> {
    for e in &t.children {
        let effect = match e.name.as_str() {
            "fade" if e.attr_bool("thruBlk").unwrap_or(false) => TransitionEffect::FadeThroughColor { color: Color::BLACK },
            "fade" | "dissolve" => TransitionEffect::Dissolve,
            "push" => TransitionEffect::Push { direction: dir(e, Direction::Up) },
            "cover" => TransitionEffect::MoveIn { direction: dir(e, Direction::Left) },
            "pull" => TransitionEffect::Reveal { direction: dir(e, Direction::Left) },
            "wipe" => TransitionEffect::Wipe { direction: dir(e, Direction::Left) },
            // У PowerPoint «Масштаб» только внутрь или наружу (по умолчанию наружу) и без отскока.
            "zoom" => TransitionEffect::Zoom { motion: if e.attr("dir") == Some("in") { ZoomMotion::In } else { ZoomMotion::Out }, bounce: false },
            "prism" => TransitionEffect::Cube { direction: dir(e, Direction::Left), bounce: false },
            "flip" => TransitionEffect::Flip { direction: if e.attr("dir") == Some("r") { Direction::Right } else { Direction::Left }, bounce: false },
            "circle" => TransitionEffect::Iris { inward: false },
            "switch" => TransitionEffect::Switch,
            "gallery" => TransitionEffect::Swap,
            "ripple" => TransitionEffect::Droplet,
            "doors" => TransitionEffect::Doors,
            "blinds" => TransitionEffect::Blinds { direction: if e.attr("dir") == Some("horz") { Direction::Down } else { Direction::Left } },
            "morph" => TransitionEffect::MagicMove {
                fade_unmatched: true,
                matching: match e.attr("option") {
                    Some("byWord") => TextUnit::Word,
                    Some("byChar") => TextUnit::Character,
                    _ => TextUnit::Object,
                },
            },
            "sndAc" | "extLst" => continue,
            _ => return Some(None),
        };
        return Some(Some(effect));
    }
    None
}

/// Все `p:transition` слайда: `slide` — корень p:sld (переход бывает внутри mc:AlternateContent).
fn transition_candidates(slide: &El) -> Vec<&El> {
    let mut candidates: Vec<&El> = Vec::new();
    for c in &slide.children {
        match c.name.as_str() {
            "transition" => candidates.push(c),
            "AlternateContent" => {
                for branch in c.children.iter().filter(|b| b.name == "Choice" || b.name == "Fallback") {
                    candidates.extend(branch.children_named("transition"));
                }
            }
            _ => {}
        }
    }
    candidates
}

/// Слайд сам сменяется через столько миллисекунд (`advTm`).
pub(crate) fn read_advance(slide: &El) -> Option<u32> {
    transition_candidates(slide).iter().find_map(|t| t.attr_i64("advTm")).map(|ms| ms.max(0) as u32)
}

/// Эффект входа в слайд с длительностью; смена по времени — у самого слайда, её читает `read_advance`.
pub(crate) fn read_transition(imp: &mut Importer, slide: &El) -> Option<Transition> {
    let candidates = transition_candidates(slide);
    if candidates.is_empty() {
        return None;
    }
    // Первый вариант, эффект которого нам знаком.
    let (t, effect) = candidates.iter().find_map(|t| effect_of(t).flatten().map(|e| (*t, e))).or_else(|| {
        let t = candidates[0];
        match effect_of(t) {
            Some(None) => {
                imp.skip("переход заменён растворением");
                Some((t, TransitionEffect::Dissolve))
            }
            // Только смена по времени, без эффекта.
            _ => None,
        }
    })?;
    let duration_ms = t
        .attr_i64("dur")
        .map(|d| d.max(0) as u32)
        .unwrap_or(match t.attr("spd") {
            Some("fast") => 500,
            Some("slow") => 1000,
            _ => 750,
        });
    Some(Transition { effect, duration_ms, trigger: TransitionTrigger::OnClick })
}

/// Эффект одного узла анимации.
struct Step {
    spid: i64,
    paragraph: Option<i64>,
    phase: BuildPhase,
    effect: BuildEffect,
    trigger: BuildTrigger,
    duration_ms: u32,
    text_animation: Option<TextAnimation>,
}

/// `p:iterate`: текст по словам (`wd`) или буквам (`lt`); `tmAbs` — пауза между ними.
fn text_animation(ctn: &El) -> Option<TextAnimation> {
    let it = ctn.child("iterate")?;
    let unit = match it.attr("type").unwrap_or("el") {
        "wd" => TextUnit::Word,
        "lt" => TextUnit::Character,
        _ => return None,
    };
    let delay_ms = it.child("tmAbs").and_then(|t| t.attr_i64("val")).map(|v| v.max(0) as u32);
    Some(TextAnimation { unit, delay_ms })
}

fn cond_delay(ctn: &El) -> u32 {
    ctn.child("stCondLst")
        .and_then(|l| l.children_named("cond").find_map(|c| c.attr_i64("delay")))
        .map(|d| d.max(0) as u32)
        .unwrap_or(0)
}

/// Длительность эффекта: самое позднее окончание его поведений.
fn effect_duration(ctn: &El) -> u32 {
    let mut end = 0i64;
    let mut stack: Vec<&El> = ctn.child("childTnLst").map(|l| l.children.iter().collect()).unwrap_or_default();
    while let Some(e) = stack.pop() {
        if e.name == "cTn" {
            // С повтором обратно (autoRev) поведение длится вдвое дольше.
            let rev = if e.attr_bool("autoRev") == Some(true) { 2 } else { 1 };
            let dur = e.attr_i64("dur").unwrap_or(0) * rev;
            end = end.max(cond_delay(e) as i64 + dur);
        }
        stack.extend(e.children.iter());
    }
    end.max(1) as u32
}

fn target(ctn: &El) -> Option<(i64, Option<i64>)> {
    let mut stack: Vec<&El> = vec![ctn];
    while let Some(e) = stack.pop() {
        if e.name == "spTgt" {
            let para = e.path(&["txEl", "pRg"]).and_then(|p| p.attr_i64("st"));
            return Some((e.attr_i64("spid")?, para));
        }
        stack.extend(e.children.iter());
    }
    None
}

fn build_effect(imp: &mut Importer, ctn: &El, class: &str) -> Option<BuildEffect> {
    let id = ctn.attr_i64("presetID").unwrap_or(0);
    let sub = ctn.attr_i64("presetSubtype").unwrap_or(0).max(0) as u32;
    Some(match id {
        1 => BuildEffect::Appear,
        9 | 10 => BuildEffect::Dissolve,
        2 => BuildEffect::MoveIn { direction: subtype_direction(sub).unwrap_or(Direction::Up), bounce: false },
        22 => BuildEffect::Wipe { direction: subtype_direction(sub).unwrap_or(Direction::Left) },
        23 | 53 => BuildEffect::Scale,
        6 => BuildEffect::Iris,
        // Жалюзи PowerPoint: 10 — горизонтальные полосы, остальное — вертикальные (как у Keynote, справа налево).
        3 => BuildEffect::Blinds { direction: if sub == 10 { Direction::Down } else { Direction::Left } },
        _ if class == "entr" || class == "exit" => {
            imp.skip("эффект появления заменён растворением");
            BuildEffect::Dissolve
        }
        _ => return None,
    })
}

/// Поиск объекта по `ObjectId` (включая группы).
fn find_object<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    for o in objects {
        if &o.id == id {
            return Some(o);
        }
        if let ObjectContent::Group(g) = &o.content {
            if let Some(found) = find_object(&g.objects, id) {
                return Some(found);
            }
        }
    }
    None
}

fn find_object_mut<'a>(objects: &'a mut [SlideObject], id: &ObjectId) -> Option<&'a mut SlideObject> {
    for o in objects {
        if &o.id == id {
            return Some(o);
        }
        if let ObjectContent::Group(g) = &mut o.content {
            if let Some(found) = find_object_mut(&mut g.objects, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Узлы `<p:video>` и `<p:audio>` в `<p:timing>` → громкость, сквозное воспроизведение и повтор.
fn apply_media_nodes(node: &El, by_spid: &HashMap<i64, ObjectId>, objects: &mut [SlideObject]) {
    for c in &node.children {
        if matches!(c.name.as_str(), "video" | "audio") {
            if let Some(cmn) = c.child("cMediaNode") {
                if let Some((spid, _)) = target(cmn) {
                    if let Some(oid) = by_spid.get(&spid) {
                        if let Some(obj) = find_object_mut(objects, oid) {
                            let muted = cmn.attr_bool("mute") == Some(true);
                            let vol = if muted {
                                Some(0.0)
                            } else {
                                cmn.attr_f64("vol").map(|v| (v / 100_000.0).clamp(0.0, 1.0))
                            };
                            let across = cmn.attr_i64("numSld").is_some_and(|n| n > 1);
                            // В OOXML `repeatCount` задаётся в тысячных долях: 1000 = один раз, >1000 или indefinite = повтор.
                            let repeat = cmn.child("cTn").and_then(|t| t.attr("repeatCount")).is_some_and(|r| {
                                r == "indefinite" || r.parse::<f64>().is_ok_and(|n| n > 1000.0)
                            });
                            match &mut obj.content {
                                ObjectContent::Video(v) => {
                                    if let Some(vol) = vol {
                                        v.volume = vol;
                                    }
                                    if across {
                                        v.play_across_slides = true;
                                    }
                                    if repeat {
                                        v.repeat = MediaRepeat::Loop;
                                    }
                                }
                                ObjectContent::Audio(a) => {
                                    if let Some(vol) = vol {
                                        a.volume = vol;
                                    }
                                    if across {
                                        a.play_across_slides = true;
                                    }
                                    if repeat {
                                        a.repeat = MediaRepeat::Loop;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            continue;
        }
        apply_media_nodes(c, by_spid, objects);
    }
}

/// Команда внутри `<p:cTn presetClass="mediacall">`: play/playFrom, stop/pause или прочая.
enum MediaCmd {
    Play(Option<u64>),
    Stop,
    Other,
}

fn find_media_cmd(node: &El) -> Option<MediaCmd> {
    let mut stack: Vec<&El> = vec![node];
    while let Some(e) = stack.pop() {
        if e.name == "cmd" {
            let cmd = e.attr("cmd").unwrap_or("").trim().to_ascii_lowercase();
            let dur = e.path(&["cBhvr", "cTn"]).and_then(|t| t.attr_i64("dur")).filter(|d| *d > 1).map(|d| d as u64);
            if cmd.starts_with("play") {
                return Some(MediaCmd::Play(dur));
            }
            if cmd == "stop" || cmd == "pause" {
                return Some(MediaCmd::Stop);
            }
            if !cmd.is_empty() {
                return Some(MediaCmd::Other);
            }
        }
        stack.extend(e.children.iter());
    }
    None
}

/// Все эффекты главной последовательности по порядку.
fn collect_steps(imp: &mut Importer, node: &El, by_spid: &HashMap<i64, ObjectId>, objects: &[SlideObject], out: &mut Vec<Step>, size: Size) {
    for c in &node.children {
        if c.name == "cTn" {
            if let Some(class) = c.attr("presetClass") {
                match class {
                    "entr" | "exit" | "emph" | "path" => {
                        let Some((spid, paragraph)) = target(c) else { continue };
                        let effect = if class == "emph" || class == "path" {
                            let Some(e) = super::action_anim::action_effect(c, class, size) else {
                                imp.skip(if class == "path" { "движение по траектории не перенесено" } else { "эффект выделения не перенесён" });
                                continue;
                            };
                            e
                        } else {
                            let Some(e) = build_effect(imp, c, class) else { continue };
                            e
                        };
                        let trigger = match c.attr("nodeType") {
                            Some("withEffect") => BuildTrigger::WithPrevious,
                            Some("afterEffect") => BuildTrigger::AfterPrevious { delay_ms: cond_delay(c) },
                            _ => BuildTrigger::OnClick,
                        };
                        let phase = match class {
                            "entr" => BuildPhase::In,
                            "exit" => BuildPhase::Out,
                            _ => BuildPhase::Action,
                        };
                        let text_animation = if phase == BuildPhase::Action { None } else { text_animation(c) };
                        out.push(Step { spid, paragraph, phase, effect, trigger, duration_ms: effect_duration(c), text_animation });
                    }
                    "mediacall" => {
                        let Some((spid, _)) = target(c) else {
                            imp.skip("действие управления видео или аудио не перенесено");
                            continue;
                        };
                        let Some(cmd) = find_media_cmd(c) else {
                            imp.skip("действие управления видео или аудио не перенесено");
                            continue;
                        };
                        if matches!(cmd, MediaCmd::Other) {
                            imp.skip("действие управления видео или аудио не перенесено");
                            continue;
                        }
                        let Some(oid) = by_spid.get(&spid) else { continue };
                        let Some(obj) = find_object(objects, oid) else { continue };
                        let (phase, effect, clip_dur) = match (&obj.content, cmd) {
                            (ObjectContent::Video(_), MediaCmd::Play(d)) => (BuildPhase::In, BuildEffect::StartMovie, d),
                            (ObjectContent::Video(_), MediaCmd::Stop) => (BuildPhase::Out, BuildEffect::StopMovie, None),
                            (ObjectContent::Audio(_), MediaCmd::Play(d)) => (BuildPhase::In, BuildEffect::StartAudio, d),
                            (ObjectContent::Audio(_), MediaCmd::Stop) => (BuildPhase::Out, BuildEffect::StopAudio, None),
                            _ => continue,
                        };
                        let trigger = match c.attr("nodeType") {
                            Some("withEffect") => BuildTrigger::WithPrevious,
                            Some("afterEffect") => BuildTrigger::AfterPrevious { delay_ms: cond_delay(c) },
                            _ => BuildTrigger::OnClick,
                        };
                        let dur = clip_dur.unwrap_or(0).min(u32::MAX as u64) as u32;
                        out.push(Step { spid, paragraph: None, phase, effect, trigger, duration_ms: dur, text_animation: None });
                    }
                    _ => imp.skip("эффект анимации не перенесён"),
                }
                continue;
            }
        }
        collect_steps(imp, c, by_spid, objects, out, size);
    }
}

/// Появления слайда и медиа-тайминг (`<p:video>`/`<p:audio>` + `mediacall`).
/// `by_spid` — номер фигуры (spid) → объект слайда; `objects` — объекты слайда
/// (по тексту узнаётся «по пункту»/«с группами»/«с N по M», у видео/аудио заполняются
/// громкость, повтор, сквозной показ и запуск по нажатию).
pub(crate) fn read_builds(imp: &mut Importer, slide: &El, by_spid: &HashMap<i64, ObjectId>, size: Size, objects: &mut [SlideObject]) -> Vec<Build> {
    let Some(tn) = slide.path(&["timing", "tnLst"]) else { return Vec::new() };
    apply_media_nodes(tn, by_spid, objects);

    let mut steps = Vec::new();
    collect_steps(imp, tn, by_spid, objects, &mut steps, size);

    // Дозаполняем длительность медиа из mediacall, если из контейнера она не прочиталась.
    let mut seen_start: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
    for s in &steps {
        if !matches!(s.effect, BuildEffect::StartMovie | BuildEffect::StartAudio) {
            continue;
        }
        let Some(oid) = by_spid.get(&s.spid) else { continue };
        if !seen_start.insert(oid.clone()) {
            continue;
        }
        let fallback_dur = (s.duration_ms > 1).then_some(s.duration_ms as u64);
        if let Some(obj) = find_object_mut(objects, oid) {
            match &mut obj.content {
                ObjectContent::Video(v) => {
                    if v.duration_ms.is_none() && v.trim_start_ms == 0 && v.trim_end_ms.is_none() {
                        v.duration_ms = fallback_dur;
                    }
                }
                ObjectContent::Audio(a) => {
                    if a.duration_ms.is_none() && a.trim_start_ms == 0 && a.trim_end_ms.is_none() {
                        a.duration_ms = fallback_dur;
                    }
                }
                _ => {}
            }
        }
    }

    // Появление и шаги его абзацев (номера абзацев каждого щелчка).
    // Как в Keynote 14, все сборки запуска медиа (и автостарт «После перехода», и по щелчку)
    // сохраняются прямо в `slide.builds`.
    let mut builds: Vec<(Build, Vec<Vec<usize>>)> = Vec::new();
    let mut last_para: Option<(i64, i64)> = None;
    for s in steps {
        let Some(object) = by_spid.get(&s.spid) else {
            imp.skip("появление объекта, который не перенесён, пропущено");
            continue;
        };
        // Абзацы подряд одного объекта → одно появление по пунктам: по щелчку — новый
        // шаг, «вместе с предыдущим» — подпункт в шаге.
        if let (Some(p), Some((spid, prev)), Some((b, para_steps))) = (s.paragraph, last_para, builds.last_mut()) {
            let continues = spid == s.spid && p > prev && b.effect == s.effect && b.phase == s.phase && b.text_animation == s.text_animation;
            if continues && matches!(s.trigger, BuildTrigger::OnClick | BuildTrigger::WithPrevious) {
                match s.trigger {
                    BuildTrigger::OnClick => para_steps.push(vec![p as usize]),
                    _ => para_steps.last_mut().unwrap().push(p as usize),
                }
                last_para = Some((spid, p));
                continue;
            }
        }
        last_para = s.paragraph.map(|p| (s.spid, p));
        let trigger = if builds.is_empty() && matches!(s.trigger, BuildTrigger::WithPrevious) {
            BuildTrigger::AfterPrevious { delay_ms: 0 }
        } else {
            s.trigger
        };
        let build = Build {
            id: BuildId::random(),
            object: object.clone(),
            phase: s.phase,
            effect: s.effect.clone(),
            trigger,
            duration_ms: if s.effect.is_media_playback() { 0 } else { s.duration_ms },
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: s.text_animation,
        };
        builds.push((build, s.paragraph.map(|p| vec![vec![p as usize]]).unwrap_or_default()));
    }
    builds
        .into_iter()
        .map(|(mut b, para_steps)| {
            if !para_steps.is_empty() {
                let text = objects.iter().find(|o| o.id == b.object).and_then(|o| o.text_content());
                match text.and_then(|t| text_delivery(&b, t, &para_steps)) {
                    Some((delivery, range)) => (b.delivery, b.range) = (delivery, range),
                    // Шаги не сходятся с текстом — хотя бы «по пункту», как было.
                    None if para_steps.len() > 1 => b.delivery = BuildDelivery::ByParagraph,
                    None => {}
                }
            }
            b
        })
        .collect()
}

/// Способ появления текста, при котором шаги абзацев совпадают с прочитанными:
/// «по пункту» или «с группами», весь текст или «с N по M».
fn text_delivery(b: &Build, text: &TextContent, read: &[Vec<usize>]) -> Option<(BuildDelivery, Option<ParagraphRange>)> {
    for delivery in [BuildDelivery::ByParagraph, BuildDelivery::ByParagraphGroup] {
        let all = Build { delivery, range: None, ..b.clone() }.paragraph_steps(text);
        let Some(start) = all.iter().position(|s| *s == read[0]) else { continue };
        if all.get(start..start + read.len()) != Some(read) {
            continue;
        }
        let range = (start > 0 || read.len() < all.len()).then(|| ParagraphRange { first: start as u32 + 1, last: (start + read.len()) as u32 });
        if range.is_none() && all.len() == 1 {
            return Some((BuildDelivery::AllAtOnce, None));
        }
        return Some((delivery, range));
    }
    None
}
