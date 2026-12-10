//! Переходы (p:transition) и появления объектов (p:timing).
use std::collections::HashMap;

use mk_model::*;

use super::super::common::{NS_P14, NS_P159};
use super::super::xml::Xml;

pub(crate) fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::Left => "l",
        Direction::Right => "r",
        Direction::Up => "u",
        Direction::Down => "d",
    }
}

/// Скорость для старых версий PowerPoint (без p14:dur).
fn speed(ms: u32) -> &'static str {
    if ms <= 600 {
        "fast"
    } else if ms <= 850 {
        "med"
    } else {
        "slow"
    }
}

/// `p14` — ветка для PowerPoint 2010+ (mc:Choice): там есть «Призма» (наш «Куб»), «Переворот»,
/// «Переключение», «Галерея» (наша «Смена»), «Рябь» (наша «Капля») и «Двери». В запасной ветке и для эффектов, которых
/// в PowerPoint нет («Качели», «Вращение», «Падение», «Кружение», «Выцветание и перемещение», «Бельевая верёвка», «Конфетти», «Сетка», «Кручение», «Перелистывание», «Дверь-вертушка»,
/// «Зеркальное отображение», «Отражение», «Со свистом»), — растворение.
fn effect_xml(x: &mut Xml, e: &TransitionEffect, p14: bool) {
    match e {
        TransitionEffect::Cube { direction, .. } if p14 => x.empty("p14:prism", &[("dir", dir_name(*direction).into())]),
        TransitionEffect::Flip { direction, .. } if p14 => {
            let side = if matches!(direction, Direction::Right) { "r" } else { "l" };
            x.empty("p14:flip", &[("dir", side.into())])
        }
        TransitionEffect::Switch if p14 => x.empty("p14:switch", &[("dir", "l".into())]),
        TransitionEffect::Swap if p14 => x.empty("p14:gallery", &[("dir", "l".into())]),
        TransitionEffect::Droplet if p14 => x.empty("p14:ripple", &[]),
        TransitionEffect::Doors if p14 => x.empty("p14:doors", &[("dir", "vert".into())]),
        // У PowerPoint «Жалюзи» без стороны: вертикальные или горизонтальные полосы.
        TransitionEffect::Blinds { direction } => {
            let slats = if matches!(direction, Direction::Up | Direction::Down) { "horz" } else { "vert" };
            x.empty("p:blinds", &[("dir", slats.into())])
        }
        TransitionEffect::MagicMove { .. } => x.empty("p:fade", &[]),
        TransitionEffect::Cube { .. }
        | TransitionEffect::Flip { .. }
        | TransitionEffect::Switch
        | TransitionEffect::Swap
        | TransitionEffect::Droplet
        | TransitionEffect::Clothesline { .. }
        | TransitionEffect::Confetti { .. }
        | TransitionEffect::Grid { .. }
        | TransitionEffect::Doors
        | TransitionEffect::Twist { .. }
        | TransitionEffect::PageFlip { .. }
        | TransitionEffect::RevolvingDoor { .. }
        | TransitionEffect::Flop { .. }
        | TransitionEffect::Reflection { .. }
        | TransitionEffect::Swoosh { .. }
        | TransitionEffect::Mosaic { .. }
        | TransitionEffect::ColorPlanes { .. }
        | TransitionEffect::Swing
        | TransitionEffect::Revolve { .. }
        | TransitionEffect::Fall
        | TransitionEffect::Twirl
        | TransitionEffect::FadeAndMove { .. } => x.empty("p:fade", &[]),
        TransitionEffect::Drop => x.empty("p:cover", &[("dir", "d".into())]),
        TransitionEffect::Iris { .. } => x.empty("p:circle", &[]),
        TransitionEffect::Dissolve => x.empty("p:fade", &[]),
        TransitionEffect::FadeThroughColor { .. } => x.empty("p:fade", &[("thruBlk", "1".into())]),
        TransitionEffect::Push { direction } => x.empty("p:push", &[("dir", dir_name(*direction).into())]),
        TransitionEffect::MoveIn { direction } => x.empty("p:cover", &[("dir", dir_name(*direction).into())]),
        TransitionEffect::Reveal { direction } => x.empty("p:pull", &[("dir", dir_name(*direction).into())]),
        TransitionEffect::Wipe { direction } => x.empty("p:wipe", &[("dir", dir_name(*direction).into())]),
        TransitionEffect::Zoom { motion: ZoomMotion::In, .. } => x.empty("p:zoom", &[("dir", "in".into())]),
        TransitionEffect::Zoom { .. } => x.empty("p:zoom", &[]),
    }
}

/// `p:transition` слайда: `entering` — эффект входа в него (переход слайда, с которого входят),
/// `advance_ms` — сам слайд сменяется по времени. Точная длительность в p14:dur (PowerPoint 2010+), запасной вариант — spd.
pub(crate) fn write_transition(x: &mut Xml, entering: Option<&Transition>, advance_ms: Option<u32>) {
    let advance: Vec<(&str, String)> = advance_ms.map(|ms| vec![("advClick", "0".into()), ("advTm", ms.to_string())]).unwrap_or_default();
    let Some(t) = entering else {
        if !advance.is_empty() {
            x.empty("p:transition", &advance);
        }
        return;
    };
    let mut base = vec![("spd", speed(t.duration_ms).to_string())];
    base.extend(advance);
    x.el("mc:AlternateContent", &[], |x| {
        // «Волшебный сдвиг» = «Трансформация» PowerPoint 2019+ (p159:morph); старым — растворение.
        if let TransitionEffect::MagicMove { matching, .. } = t.effect {
            let option = match matching {
                TextUnit::Object => "byObject",
                TextUnit::Word => "byWord",
                TextUnit::Character => "byChar",
            };
            x.el("mc:Choice", &[("xmlns:p159", NS_P159.into()), ("xmlns:p14", NS_P14.into()), ("Requires", "p159".into())], |x| {
                let mut attrs = base.clone();
                attrs.insert(1, ("p14:dur", t.duration_ms.to_string()));
                x.el("p:transition", &attrs, |x| x.empty("p159:morph", &[("option", option.into())]));
            });
        }
        x.el("mc:Choice", &[("xmlns:p14", NS_P14.into()), ("Requires", "p14".into())], |x| {
            let mut attrs = base.clone();
            attrs.insert(1, ("p14:dur", t.duration_ms.to_string()));
            x.el("p:transition", &attrs, |x| effect_xml(x, &t.effect, true));
        });
        x.el("mc:Fallback", &[], |x| x.el("p:transition", &base, |x| effect_xml(x, &t.effect, false)));
    });
}

/// Номер эффекта PowerPoint и подтип (откуда/куда).
pub(crate) fn preset(effect: &BuildEffect) -> (u32, u32) {
    match effect {
        BuildEffect::Appear => (1, 0),
        BuildEffect::Dissolve => (10, 0),
        BuildEffect::MoveIn { direction, .. } => (2, fly_subtype(*direction)),
        BuildEffect::Wipe { direction } => (22, wipe_subtype(*direction)),
        BuildEffect::Scale | BuildEffect::Expand | BuildEffect::Twirl | BuildEffect::FadeAndScale | BuildEffect::ScaleBig | BuildEffect::Swoosh { .. } | BuildEffect::Orbital => (53, 16),
        BuildEffect::Iris => (6, 32),
        // «Жалюзи» — родные жалюзи PowerPoint: вертикальные полосы (5) или горизонтальные (10).
        BuildEffect::Blinds { direction } => (3, if matches!(direction, Direction::Left | Direction::Right) { 5 } else { 10 }),
        BuildEffect::Mirror { .. } | BuildEffect::Cube { .. } | BuildEffect::LineDraw { .. } => (10, 0),
        BuildEffect::SpinAndScale { .. } => (53, 16),
        BuildEffect::Drop => (2, fly_subtype(Direction::Down)),
        BuildEffect::Pivot | BuildEffect::Blur | BuildEffect::Spin | BuildEffect::Flash | BuildEffect::Shimmer => (10, 0),
        // «Сверкание» — кромка идёт по тексту в сторону направления: в PowerPoint ближе всего «Стирание» по буквам.
        BuildEffect::Sparkle { direction } => (22, wipe_subtype(*direction)),
        // «Клавиатура» в PowerPoint — «Масштаб» по буквам.
        BuildEffect::Keyboard { .. } => (53, 16),
        BuildEffect::Compress | BuildEffect::Squish | BuildEffect::BounceIn => (53, 16),
        BuildEffect::FadeAndMove { direction } | BuildEffect::Skid { direction } | BuildEffect::DriftAndScale { direction } | BuildEffect::FlyIn { direction } | BuildEffect::Drift { direction } => (2, fly_subtype(*direction)),
        BuildEffect::StartMovie | BuildEffect::StartAudio => (1, 0),
        BuildEffect::StopMovie | BuildEffect::StopAudio => (3, 0),
        _ => super::action_anim::action_preset(effect),
    }
}

/// «Вылет»: подтип — сторона, откуда объект прилетает. Наше направление —
/// куда он движется: влево — значит прилетает справа.
pub(crate) fn fly_subtype(d: Direction) -> u32 {
    match d {
        Direction::Left => 2,
        Direction::Right => 8,
        Direction::Up => 4,
        Direction::Down => 1,
    }
}

/// «Появление сбоку» (wipe): подтип — сторона, с которой начинается.
pub(crate) fn wipe_subtype(d: Direction) -> u32 {
    match d {
        Direction::Left => 2,
        Direction::Right => 8,
        Direction::Up => 4,
        Direction::Down => 1,
    }
}

pub(crate) fn subtype_direction(sub: u32) -> Option<Direction> {
    match sub {
        2 => Some(Direction::Left),
        8 => Some(Direction::Right),
        4 => Some(Direction::Up),
        1 => Some(Direction::Down),
        _ => None,
    }
}

fn wipe_filter(d: Direction) -> &'static str {
    match d {
        Direction::Left => "wipe(left)",
        Direction::Right => "wipe(right)",
        Direction::Up => "wipe(up)",
        Direction::Down => "wipe(down)",
    }
}

pub(super) struct Ids(pub(super) u32);
impl Ids {
    pub(super) fn next(&mut self) -> String {
        self.0 += 1;
        self.0.to_string()
    }
}

/// Цель эффекта: объект или абзац текста.
fn target(x: &mut Xml, spid: u32, paragraph: Option<usize>) {
    x.el("p:tgtEl", &[], |x| match paragraph {
        None => x.empty("p:spTgt", &[("spid", spid.to_string())]),
        Some(p) => x.el("p:spTgt", &[("spid", spid.to_string())], |x| {
            x.el("p:txEl", &[], |x| x.empty("p:pRg", &[("st", p.to_string()), ("end", p.to_string())]));
        }),
    });
}

pub(super) fn behavior(x: &mut Xml, ids: &mut Ids, dur: &str, delay: Option<u32>, spid: u32, para: Option<usize>, attr: Option<&[&str]>) {
    let additive: Vec<(&str, String)> = if attr.is_some_and(|a| a[0].starts_with("ppt_")) { vec![("additive", "base".into())] } else { Vec::new() };
    x.el("p:cBhvr", &additive, |x| {
        let mut attrs = vec![("id", ids.next()), ("dur", dur.to_string())];
        if delay.is_some() {
            attrs.push(("fill", "hold".into()));
        }
        match delay {
            Some(d) => x.el("p:cTn", &attrs, |x| x.el("p:stCondLst", &[], |x| x.empty("p:cond", &[("delay", d.to_string())]))),
            None => x.empty("p:cTn", &attrs),
        }
        target(x, spid, para);
        if let Some(names) = attr {
            x.el("p:attrNameLst", &[], |x| {
                for n in names {
                    x.text_el("p:attrName", &[], n);
                }
            });
        }
    });
}

fn set_visibility(x: &mut Xml, ids: &mut Ids, delay: u32, dur: u32, spid: u32, para: Option<usize>, visible: bool) {
    x.el("p:set", &[], |x| {
        behavior(x, ids, &dur.to_string(), Some(delay), spid, para, Some(&["style.visibility"]));
        x.el("p:to", &[], |x| x.empty("p:strVal", &[("val", if visible { "visible" } else { "hidden" }.into())]));
    });
}

fn anim_prop(x: &mut Xml, ids: &mut Ids, dur: u32, spid: u32, para: Option<usize>, prop: &str, from: &str, to: &str) {
    x.el("p:anim", &[("calcmode", "lin".into()), ("valueType", "num".into())], |x| {
        behavior(x, ids, &dur.to_string(), None, spid, para, Some(&[prop]));
        x.el("p:tavLst", &[], |x| {
            x.el("p:tav", &[("tm", "0".into())], |x| x.el("p:val", &[], |x| x.empty("p:strVal", &[("val", from.into())])));
            x.el("p:tav", &[("tm", "100000".into())], |x| x.el("p:val", &[], |x| x.empty("p:strVal", &[("val", to.into())])));
        });
    });
}

fn anim_effect(x: &mut Xml, ids: &mut Ids, dur: u32, spid: u32, para: Option<usize>, filter: &str, phase: BuildPhase) {
    let transition = if phase == BuildPhase::In { "in" } else { "out" };
    x.el("p:animEffect", &[("transition", transition.into()), ("filter", filter.into())], |x| {
        behavior(x, ids, &dur.to_string(), None, spid, para, None);
    });
}

/// Поведение эффекта (видимость, растворение, движение, команды видео/аудио).
fn effect_behaviors(x: &mut Xml, ids: &mut Ids, b: &Build, spid: u32, para: Option<usize>, size: Size, clip_durs: &HashMap<u32, u64>) {
    if b.effect.is_media_playback() {
        let (cmd, dur) = match b.effect {
            BuildEffect::StartMovie | BuildEffect::StartAudio => ("playFrom(0.0)", clip_durs.get(&spid).copied().unwrap_or(1).max(1)),
            _ => ("stop", 1),
        };
        x.el("p:cmd", &[("type", "call".into()), ("cmd", cmd.into())], |x| {
            x.el("p:cBhvr", &[], |x| {
                x.empty("p:cTn", &[("id", ids.next()), ("dur", dur.to_string()), ("fill", "hold".into())]);
                target(x, spid, None);
            });
        });
        return;
    }
    if b.phase == BuildPhase::Action {
        return super::action_anim::action_behaviors(x, ids, b, spid, size);
    }
    let dur = b.duration_ms.max(1);
    let entering = b.phase == BuildPhase::In;
    if entering {
        // У «Появления» своей длительности нет: её несёт сама установка видимости.
        let set_dur = if matches!(b.effect, BuildEffect::Appear) { dur } else { 1 };
        set_visibility(x, ids, 0, set_dur, spid, para, true);
    }
    match &b.effect {
        BuildEffect::Appear => {}
        BuildEffect::Dissolve => anim_effect(x, ids, dur, spid, para, "fade", b.phase),
        BuildEffect::Wipe { direction } | BuildEffect::Sparkle { direction } => anim_effect(x, ids, dur, spid, para, wipe_filter(*direction), b.phase),
        BuildEffect::Iris => anim_effect(x, ids, dur, spid, para, "circle(in)", b.phase),
        BuildEffect::Blinds { direction } => {
            let filter = if matches!(direction, Direction::Left | Direction::Right) { "blinds(vertical)" } else { "blinds(horizontal)" };
            anim_effect(x, ids, dur, spid, para, filter, b.phase)
        }
        // «Зеркально» в PowerPoint нет — растворение.
        BuildEffect::Mirror { .. } | BuildEffect::Cube { .. } => anim_effect(x, ids, dur, spid, para, "fade", b.phase),
        // Чего в PowerPoint нет («Вращение», «Размывание», «Кручение», «Вспышка») — растворение.
        BuildEffect::Pivot | BuildEffect::Blur | BuildEffect::Spin | BuildEffect::Flash | BuildEffect::Shimmer => {
            anim_effect(x, ids, dur, spid, para, "fade", b.phase)
        }
        BuildEffect::Drop => {
            let (from, to) = if entering { ("0-#ppt_h/2", "#ppt_y") } else { ("#ppt_y", "0-#ppt_h/2") };
            anim_prop(x, ids, dur, spid, para, "ppt_y", from, to);
        }
        // В PowerPoint нет «Расширения», «Кружения» и «Выцветания и масштаба»: ближе всего — «Масштаб».
        BuildEffect::Scale | BuildEffect::Expand | BuildEffect::Twirl | BuildEffect::FadeAndScale | BuildEffect::Compress | BuildEffect::Squish | BuildEffect::BounceIn | BuildEffect::Keyboard { .. } | BuildEffect::ScaleBig | BuildEffect::Swoosh { .. } | BuildEffect::Orbital | BuildEffect::SpinAndScale { .. } => {
            let (from, to) = if entering { ("0", "#ppt_w") } else { ("#ppt_w", "0") };
            anim_prop(x, ids, dur, spid, para, "ppt_w", from, to);
            let (from, to) = if entering { ("0", "#ppt_h") } else { ("#ppt_h", "0") };
            anim_prop(x, ids, dur, spid, para, "ppt_h", from, to);
            anim_effect(x, ids, dur, spid, para, "fade", b.phase);
        }
        // «Выцветание и перемещение», «Занос», «Дрейф» и «Прилет» в PowerPoint ближе всего к «Вылету».
        BuildEffect::MoveIn { direction, .. } | BuildEffect::FadeAndMove { direction } | BuildEffect::Skid { direction } | BuildEffect::DriftAndScale { direction } | BuildEffect::FlyIn { direction } | BuildEffect::Drift { direction } => {
            let (prop, away) = match direction {
                Direction::Left => ("ppt_x", "1+#ppt_w/2"),
                Direction::Right => ("ppt_x", "0-#ppt_w/2"),
                Direction::Up => ("ppt_y", "1+#ppt_h/2"),
                Direction::Down => ("ppt_y", "0-#ppt_h/2"),
            };
            let home = if prop == "ppt_x" { "#ppt_x" } else { "#ppt_y" };
            let (from, to) = if entering { (away, home) } else { (home, away) };
            anim_prop(x, ids, dur, spid, para, prop, from, to);
        }
        _ => {}
    }
    if !entering {
        set_visibility(x, ids, dur.saturating_sub(1), 1, spid, para, false);
    }
}

/// Шаг анимации: эффект одного объекта или абзаца.
struct Step {
    build: Build,
    spid: u32,
    paragraph: Option<usize>,
    trigger: BuildTrigger,
}

/// Медиаобъект на слайде, для которого нужен `<p:video>`/`<p:audio>` в `<p:timing>`.
struct SlideMedia {
    object_id: ObjectId,
    spid: u32,
    is_video: bool,
    volume: f64,
    play_across_slides: bool,
    repeat: MediaRepeat,
    clip_dur_ms: u64,
}

fn collect_slide_media(objects: &[SlideObject], spids: &HashMap<ObjectId, u32>, out: &mut Vec<SlideMedia>) {
    for obj in objects {
        match &obj.content {
            ObjectContent::Video(v) => {
                if let Some(&spid) = spids.get(&obj.id) {
                    let clip_dur_ms = v.trim_end_ms.or(v.duration_ms).map(|e| e.saturating_sub(v.trim_start_ms).max(1)).unwrap_or(1);
                    out.push(SlideMedia {
                        object_id: obj.id.clone(),
                        spid,
                        is_video: true,
                        volume: v.volume,
                        play_across_slides: v.play_across_slides,
                        repeat: v.repeat,
                        clip_dur_ms,
                    });
                }
            }
            ObjectContent::Audio(a) => {
                if let Some(&spid) = spids.get(&obj.id) {
                    let clip_dur_ms = a.trim_end_ms.or(a.duration_ms).map(|e| e.saturating_sub(a.trim_start_ms).max(1)).unwrap_or(1);
                    out.push(SlideMedia {
                        object_id: obj.id.clone(),
                        spid,
                        is_video: false,
                        volume: a.volume,
                        play_across_slides: a.play_across_slides,
                        repeat: a.repeat,
                        clip_dur_ms,
                    });
                }
            }
            ObjectContent::Group(g) => collect_slide_media(&g.objects, spids, out),
            _ => {}
        }
    }
}

/// Число абзацев объекта.
fn paragraph_count(slide: &Slide, id: &ObjectId) -> usize {
    slide.object(id).and_then(|o| o.text_content()).map(|t| t.body.paragraphs.len()).unwrap_or(0)
}

/// Шаги абзацев появления по пунктам (`None` — объект целиком).
fn paragraph_steps(slide: &Slide, b: &Build) -> Option<Vec<Vec<usize>>> {
    let text = slide.object(&b.object).and_then(|o| o.text_content())?;
    let steps = b.paragraph_steps(text);
    (steps.len() > 1 || (b.range.is_some() && !steps.is_empty())).then_some(steps)
}

/// p:timing для слайда; `None` — появлений и медиа нет или ни один объект не найден.
/// По словам или буквам — `p:iterate`: пауза между ними (`tmAbs`) или,
/// без неё, обычные для PowerPoint 10% длительности (`tmPct`).
/// «Клавиатура» «Назад» — с последней буквы: `backwards="1"`.
fn write_iterate(x: &mut Xml, t: TextAnimation, effect: &BuildEffect) {
    let kind = if t.unit == TextUnit::Word { "wd" } else { "lt" };
    let mut attrs = vec![("type", kind.to_string())];
    if matches!(effect, BuildEffect::Keyboard { order: TextOrder::Backward, .. }) {
        attrs.push(("backwards", "1".into()));
    }
    x.el("p:iterate", &attrs, |x| match t.delay_ms {
        Some(d) => x.empty("p:tmAbs", &[("val", d.to_string())]),
        None => x.empty("p:tmPct", &[("val", "10000".into())]),
    });
}

pub(crate) fn write_timing(x: &mut Xml, slide: &Slide, spids: &HashMap<ObjectId, u32>, size: Size) {
    let mut media_nodes = Vec::new();
    collect_slide_media(&slide.objects, spids, &mut media_nodes);
    let clip_durs: HashMap<u32, u64> = media_nodes.iter().map(|m| (m.spid, m.clip_dur_ms)).collect();

    let explicit_start: std::collections::HashSet<&ObjectId> = slide
        .builds
        .iter()
        .filter(|b| matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio))
        .map(|b| &b.object)
        .collect();

    let synth = |m: &SlideMedia, trigger: BuildTrigger| Build {
        id: BuildId(format!("implicit-media-{}", m.spid)),
        object: m.object_id.clone(),
        phase: BuildPhase::In,
        effect: if m.is_video { BuildEffect::StartMovie } else { BuildEffect::StartAudio },
        trigger,
        duration_ms: 0,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };

    let mut effective_builds: Vec<Build> = slide.builds.clone();
    // Медиа без явной сборки запуска получают шаг по клику (как в Keynote 14).
    for m in &media_nodes {
        if !explicit_start.contains(&m.object_id) {
            effective_builds.push(synth(m, BuildTrigger::OnClick));
        }
    }

    let mut steps = Vec::new();
    for b in &effective_builds {
        let Some(&spid) = spids.get(&b.object) else { continue };
        match paragraph_steps(slide, b) {
            // Первый абзац шага — по щелчку (первый шаг — как задано), подпункты — вместе с ним.
            Some(para_steps) => {
                for (si, group) in para_steps.iter().enumerate() {
                    for (pi, &p) in group.iter().enumerate() {
                        let trigger = match (si, pi) {
                            (0, 0) => b.trigger.clone(),
                            (_, 0) => BuildTrigger::OnClick,
                            _ => BuildTrigger::WithPrevious,
                        };
                        steps.push(Step { build: b.clone(), spid, paragraph: Some(p), trigger });
                    }
                }
            }
            None => steps.push(Step { build: b.clone(), spid, paragraph: None, trigger: b.trigger.clone() }),
        }
    }
    if steps.is_empty() && media_nodes.is_empty() {
        return;
    }

    // Группы по щелчку → подгруппы «после предыдущего» → эффекты «вместе с предыдущим».
    struct Effect {
        step: Step,
        delay: u32,
    }
    let mut clicks: Vec<Vec<(u32, Vec<Effect>)>> = Vec::new();
    for step in steps {
        match step.trigger {
            BuildTrigger::OnClick => clicks.push(vec![(0, vec![Effect { step, delay: 0 }])]),
            BuildTrigger::WithPrevious => match clicks.last_mut().and_then(|c| c.last_mut()) {
                Some((_, effects)) => effects.push(Effect { step, delay: 0 }),
                None => clicks.push(vec![(0, vec![Effect { step, delay: 0 }])]),
            },
            BuildTrigger::AfterPrevious { delay_ms } => match clicks.last_mut() {
                Some(groups) => {
                    let (start, effects) = groups.last().unwrap();
                    let end = start + effects.iter().map(|e| e.delay + e.step.build.duration_ms).max().unwrap_or(0);
                    groups.push((end, vec![Effect { step, delay: delay_ms }]));
                }
                None => clicks.push(vec![(0, vec![Effect { step, delay: delay_ms }])]),
            },
        }
    }
    // Первая группа без щелчка запускается сама вместе со слайдом.
    let auto_start = !matches!(effective_builds.first().map(|b| &b.trigger), Some(BuildTrigger::OnClick) | None);

    let mut ids = Ids(0);
    let mut bld: Vec<(u32, bool)> = Vec::new();
    x.el("p:timing", &[], |x| {
        x.el("p:tnLst", &[], |x| {
            x.el("p:par", &[], |x| {
                x.el("p:cTn", &[("id", ids.next()), ("dur", "indefinite".into()), ("restart", "never".into()), ("nodeType", "tmRoot".into())], |x| {
                    x.el("p:childTnLst", &[], |x| {
                        if !clicks.is_empty() {
                            x.el("p:seq", &[("concurrent", "1".into()), ("nextAc", "seek".into())], |x| {
                                x.el("p:cTn", &[("id", ids.next()), ("dur", "indefinite".into()), ("nodeType", "mainSeq".into())], |x| {
                                    x.el("p:childTnLst", &[], |x| {
                                        for (ci, groups) in clicks.iter().enumerate() {
                                            x.el("p:par", &[], |x| {
                                                x.el("p:cTn", &[("id", ids.next()), ("fill", "hold".into())], |x| {
                                                    x.el("p:stCondLst", &[], |x| {
                                                        x.empty("p:cond", &[("delay", "indefinite".into())]);
                                                        if ci == 0 && auto_start {
                                                            x.el("p:cond", &[("evt", "onBegin".into()), ("delay", "0".into())], |x| x.empty("p:tn", &[("val", "2".into())]));
                                                        }
                                                    });
                                                    x.el("p:childTnLst", &[], |x| {
                                                        for (gi, (start, effects)) in groups.iter().enumerate() {
                                                            x.el("p:par", &[], |x| {
                                                                x.el("p:cTn", &[("id", ids.next()), ("fill", "hold".into())], |x| {
                                                                    x.el("p:stCondLst", &[], |x| x.empty("p:cond", &[("delay", start.to_string())]));
                                                                    x.el("p:childTnLst", &[], |x| {
                                                                        for (ei, e) in effects.iter().enumerate() {
                                                                            let b = &e.step.build;
                                                                            let (pid, sub) = preset(&b.effect);
                                                                            let node = if ei > 0 {
                                                                                "withEffect"
                                                                            } else if gi > 0 {
                                                                                "afterEffect"
                                                                            } else if matches!(e.step.trigger, BuildTrigger::OnClick) {
                                                                                "clickEffect"
                                                                            } else if matches!(e.step.trigger, BuildTrigger::WithPrevious) {
                                                                                "withEffect"
                                                                            } else {
                                                                                "afterEffect"
                                                                            };
                                                                            let class = if b.effect.is_media_playback() {
                                                                                "mediacall"
                                                                            } else {
                                                                                match b.phase {
                                                                                    BuildPhase::In => "entr",
                                                                                    BuildPhase::Out => "exit",
                                                                                    BuildPhase::Action => super::action_anim::action_class(&b.effect),
                                                                                }
                                                                            };
                                                                            let text_obj = e.step.paragraph.is_some() || paragraph_count(slide, &b.object) > 0;
                                                                            if !bld.iter().any(|(s, _)| *s == e.step.spid) && text_obj {
                                                                                bld.push((e.step.spid, e.step.paragraph.is_some()));
                                                                            }
                                                                            let mut attrs = vec![
                                                                                ("id", ids.next()),
                                                                                ("presetID", pid.to_string()),
                                                                                ("presetClass", class.to_string()),
                                                                                ("presetSubtype", sub.to_string()),
                                                                                ("fill", "hold".to_string()),
                                                                            ];
                                                                            if text_obj {
                                                                                attrs.push(("grpId", "0".into()));
                                                                            }
                                                                            attrs.push(("nodeType", node.into()));
                                                                            attrs.extend(super::action_anim::acceleration_attrs(&b.effect));
                                                                            x.el("p:par", &[], |x| {
                                                                                x.el("p:cTn", &attrs, |x| {
                                                                                    x.el("p:stCondLst", &[], |x| x.empty("p:cond", &[("delay", e.delay.to_string())]));
                                                                                    if let Some(t) = b.effective_text_animation() {
                                                                                        write_iterate(x, t, &b.effect);
                                                                                    }
                                                                                    x.el("p:childTnLst", &[], |x| effect_behaviors(x, &mut ids, b, e.step.spid, e.step.paragraph, size, &clip_durs));
                                                                                });
                                                                            });
                                                                        }
                                                                    });
                                                                });
                                                            });
                                                        }
                                                    });
                                                });
                                            });
                                        }
                                    });
                                });
                                x.el("p:prevCondLst", &[], |x| {
                                    x.el("p:cond", &[("evt", "onPrev".into()), ("delay", "0".into())], |x| x.el("p:tgtEl", &[], |x| x.empty("p:sldTgt", &[])));
                                });
                                x.el("p:nextCondLst", &[], |x| {
                                    x.el("p:cond", &[("evt", "onNext".into()), ("delay", "0".into())], |x| x.el("p:tgtEl", &[], |x| x.empty("p:sldTgt", &[])));
                                });
                            });
                        }
                        for m in &media_nodes {
                            let vol = (m.volume.clamp(0.0, 1.0) * 100_000.0).round() as u32;
                            let mute = if vol == 0 { "1" } else { "0" };
                            let show_when_stopped = if m.is_video { "1" } else { "0" };
                            let num_sld = if m.play_across_slides { "999" } else { "1" };
                            let (outer, outer_attrs) = if m.is_video {
                                ("p:video", [("fullScrn", "0".to_string())])
                            } else {
                                ("p:audio", [("isNarration", "0".to_string())])
                            };
                            x.el(outer, &outer_attrs, |x| {
                                x.el("p:cMediaNode", &[
                                    ("mute", mute.into()),
                                    ("showWhenStopped", show_when_stopped.into()),
                                    ("numSld", num_sld.into()),
                                    ("vol", vol.to_string()),
                                ], |x| {
                                    let mut ctn_attrs = vec![("id", ids.next()), ("fill", "hold".into()), ("display", "0".into())];
                                    if m.repeat != MediaRepeat::None {
                                        ctn_attrs.push(("repeatCount", "indefinite".into()));
                                    }
                                    x.el("p:cTn", &ctn_attrs, |x| {
                                        x.el("p:stCondLst", &[], |x| x.empty("p:cond", &[("delay", "indefinite".into())]));
                                    });
                                    target(x, m.spid, None);
                                });
                            });
                        }
                    });
                });
            });
        });
        if !bld.is_empty() {
            x.el("p:bldLst", &[], |x| {
                for (spid, by_para) in &bld {
                    let mut attrs = vec![("spid", spid.to_string()), ("grpId", "0".to_string())];
                    if *by_para {
                        attrs.push(("build", "p".into()));
                    } else {
                        attrs.push(("animBg", "1".into()));
                    }
                    x.empty("p:bldP", &attrs);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fly_and_wipe_subtypes_round_trip() {
        for d in [Direction::Left, Direction::Right, Direction::Up, Direction::Down] {
            assert_eq!(subtype_direction(fly_subtype(d)), Some(d));
            assert_eq!(subtype_direction(wipe_subtype(d)), Some(d));
        }
    }

    #[test]
    fn transition_has_exact_duration_and_fallback() {
        let mut x = Xml::fragment();
        write_transition(&mut x, Some(&Transition { effect: TransitionEffect::Push { direction: Direction::Left }, duration_ms: 1000, trigger: TransitionTrigger::OnClick }), Some(2500));
        let s = x.finish();
        assert!(s.contains("p14:dur=\"1000\""), "{s}");
        assert!(s.contains("<mc:Fallback><p:transition spd=\"slow\" advClick=\"0\" advTm=\"2500\"><p:push dir=\"l\"/>"), "{s}");
    }

    #[test]
    fn timing_without_entering_effect_is_a_bare_transition() {
        let mut x = Xml::fragment();
        write_transition(&mut x, None, Some(1500));
        assert_eq!(x.finish(), "<p:transition advClick=\"0\" advTm=\"1500\"/>");
        let mut x = Xml::fragment();
        write_transition(&mut x, None, None);
        assert_eq!(x.finish(), "");
    }
}
