//! «Вид › Структура» Keynote 14.5: перестройка слайдов клавишами Tab и ⇧Tab.
//! Строка структуры — заголовок слайда (заполнитель заголовка) или пункт
//! (абзац заполнителя тела). `paragraph` — номер абзаца тела с нуля.
use std::sync::Arc;

use mk_model::*;

use crate::apply::slide_index;
use crate::{CommandResult, CoreError};

/// Глубже этого уровня пункт не сдвигается.
const MAX_ITEM_LEVEL: u8 = 8;

fn invalid(msg: &str) -> CoreError {
    CoreError::Invalid(msg.into())
}

/// Индекс текстового заполнителя вида `kind` на слайде.
fn placeholder(s: &Slide, kind: PlaceholderKind) -> Option<usize> {
    s.objects.iter().position(|o| o.placeholder == Some(kind) && o.text_content().is_some())
}

fn body_mut(s: &mut Slide) -> Result<&mut TextContent, CoreError> {
    let i = placeholder(s, PlaceholderKind::Body).ok_or_else(|| invalid("на слайде нет заполнителя пунктов"))?;
    let o = &mut s.objects[i];
    if o.locked {
        return Err(invalid("заполнитель пунктов заперт"));
    }
    Ok(o.text_content_mut().expect("заполнитель с текстом"))
}

fn paragraph_index(text: &TextContent, paragraph: u32) -> Result<usize, CoreError> {
    let k = paragraph as usize;
    if k >= text.body.paragraphs.len() {
        return Err(CoreError::InvalidIndex { index: paragraph, max: text.body.paragraphs.len().saturating_sub(1) as u32 });
    }
    Ok(k)
}

/// Абзац с текстом `text` в оформлении образца (стиль абзаца и первого куска).
fn styled_like(template: Option<&Paragraph>, text: String, level: u8) -> Paragraph {
    let mut p = template.cloned().unwrap_or_default();
    let mut run = p.runs.first().cloned().unwrap_or_default();
    run.text = text;
    p.runs = vec![run];
    p.level = level;
    p
}

/// У слайда без тела оно появляется из макета, как «Оформление › Основной текст».
fn ensure_body(p: &mut Presentation, at: usize) -> Result<(), CoreError> {
    if placeholder(&p.slides[at], PlaceholderKind::Body).is_some() {
        return Ok(());
    }
    let template = p.theme.placeholder_templates(p.layout_for(&p.slides[at]), PlaceholderKind::Body).into_iter().next().map(SlideObject::placeholder_copy);
    let mut o = template.ok_or_else(|| invalid("у слайда нет места для пунктов: в его макете нет основного текста"))?;
    o.id = ObjectId::random();
    Arc::make_mut(&mut p.slides[at]).objects.push(o);
    Ok(())
}

/// Tab на заголовке: слайд становится пунктом предыдущего слайда, его пункты — на уровень глубже.
/// Остальное со слайда (фигуры, заметки, комментарии, фон) уходит вместе с ним без вопроса,
/// как в Keynote 14 (сверено 03.12): отмена одним шагом возвращает всё.
pub(crate) fn demote_slide(p: &mut Presentation, slide: &SlideId) -> Result<(), CoreError> {
    let i = slide_index(p, slide)?;
    if i == 0 {
        return Err(invalid("первый слайд нельзя сделать пунктом: нет предыдущего слайда"));
    }
    let src = p.slides[i].clone();
    // Вложенные слайды остались бы без своего слайда и съехали бы под чужой.
    if p.slides.get(i + 1).is_some_and(|next| next.indent > src.indent) {
        return Err(invalid("под слайдом есть вложенные слайды — сначала уберите отступ у них"));
    }
    let text_of = |kind| placeholder(&src, kind).and_then(|k| src.objects[k].text_content()).map(|t| t.body.clone());
    let title = text_of(PlaceholderKind::Title);
    let items = text_of(PlaceholderKind::Body);

    let prev_id = p.slides[i - 1].id.clone();
    ensure_body(p, i - 1)?;

    let at = slide_index(p, &prev_id)?;
    let prev = Arc::make_mut(&mut p.slides[at]);
    let body = body_mut(prev)?;
    let paragraphs = &mut body.body.paragraphs;
    let empty = paragraphs.iter().all(|q| q.text().is_empty());
    let template = paragraphs.last().cloned();
    if empty {
        paragraphs.clear();
    }
    let title_lines: Vec<String> = match &title {
        Some(t) => t.paragraphs.iter().map(Paragraph::text).filter(|s| !s.is_empty()).collect(),
        None => Vec::new(),
    };
    let title_lines = if title_lines.is_empty() { vec![String::new()] } else { title_lines };
    paragraphs.extend(title_lines.into_iter().map(|line| styled_like(template.as_ref().map(|t| Paragraph { level: 0, ..t.clone() }).as_ref(), line, 0)));
    if let Some(items) = items {
        paragraphs.extend(items.paragraphs.into_iter().filter(|q| !q.text().is_empty()).map(|mut q| {
            q.level = (q.level + 1).min(MAX_ITEM_LEVEL);
            q
        }));
    }
    p.slides.retain(|s| &s.id != slide);
    Ok(())
}

/// Tab на пункте: на уровень глубже, но не глубже чем на шаг от пункта над ним.
pub(crate) fn demote_item(p: &mut Presentation, slide: &SlideId, paragraph: u32) -> Result<(), CoreError> {
    let i = slide_index(p, slide)?;
    let body = body_mut(Arc::make_mut(&mut p.slides[i]))?;
    let k = paragraph_index(body, paragraph)?;
    if k == 0 {
        return Err(invalid("первый пункт слайда глубже не сдвинуть"));
    }
    let paragraphs = &mut body.body.paragraphs;
    let max = (paragraphs[k - 1].level + 1).min(MAX_ITEM_LEVEL);
    if paragraphs[k].level >= max {
        return Err(invalid("пункт уже на шаг глубже пункта над ним"));
    }
    paragraphs[k].level += 1;
    Ok(())
}

/// Макет слайда, который появляется из пункта: как у исходного, кроме титульного
/// и макетов без заголовка и тела — тогда «Заголовок и пункты» (как «Добавить слайд»).
fn promoted_layout(p: &Presentation, src: &Slide) -> Result<LayoutId, CoreError> {
    let fits = |l: &Layout| {
        let has = |kind| l.placeholders().any(|o| o.placeholder == Some(kind));
        has(PlaceholderKind::Title) && has(PlaceholderKind::Body)
    };
    let own = p.theme.layout(&src.layout).filter(|l| l.id.0 != "title" && fits(l));
    own.or_else(|| p.theme.layout(&LayoutId("title-body".into())).filter(|l| fits(l)))
        .or_else(|| p.theme.layouts.iter().skip(1).find(|l| fits(l)))
        .or_else(|| p.theme.layouts.iter().find(|l| fits(l)))
        .map(|l| l.id.clone())
        .ok_or_else(|| invalid("в теме нет макета с заголовком и пунктами"))
}

/// ⇧Tab на пункте: на уровень выше; пункт верхнего уровня становится новым слайдом
/// сразу за этим, а пункты под ним переходят на новый слайд.
pub(crate) fn promote_item(p: &mut Presentation, slide: &SlideId, paragraph: u32, out: &mut CommandResult) -> Result<(), CoreError> {
    let i = slide_index(p, slide)?;
    let layout = promoted_layout(p, &p.slides[i])?;
    let src = Arc::make_mut(&mut p.slides[i]);
    let indent = src.indent;
    let body = body_mut(src)?;
    let k = paragraph_index(body, paragraph)?;
    let paragraphs = &mut body.body.paragraphs;
    if paragraphs[k].level > 0 {
        paragraphs[k].level -= 1;
        return Ok(());
    }
    let mut tail = paragraphs.split_off(k);
    let item = tail.remove(0);
    if paragraphs.is_empty() {
        let mut keep = item.clone();
        keep.runs.truncate(1);
        keep.runs.iter_mut().for_each(|r| r.text.clear());
        paragraphs.push(keep);
    }
    // Подпункты этого пункта поднимаются вместе с ним, следующие пункты — как были.
    let mut nested = true;
    for q in tail.iter_mut() {
        nested = nested && q.level > 0;
        if nested {
            q.level -= 1;
        }
    }

    let l = p.theme.layout(&layout).ok_or_else(|| CoreError::LayoutNotFound(layout.clone()))?;
    let mut created = Slide::from_layout(l);
    created.indent = indent;
    if let Some(t) = placeholder(&created, PlaceholderKind::Title) {
        let text = created.objects[t].text_content_mut().expect("заполнитель с текстом");
        let template = text.body.paragraphs.first().cloned();
        text.body.paragraphs = vec![styled_like(template.as_ref(), item.text(), 0)];
    }
    if !tail.is_empty() {
        let b = placeholder(&created, PlaceholderKind::Body).expect("макет с телом");
        created.objects[b].text_content_mut().expect("заполнитель с текстом").body.paragraphs = tail;
    }
    out.created_slides.push(created.id.clone());
    p.slides.insert(i + 1, Arc::new(created));
    Ok(())
}

/// Сколько абзацев занимает пункт `k` вместе с подпунктами (идущими за ним глубже него).
fn item_block_len(paragraphs: &[Paragraph], k: usize) -> usize {
    1 + paragraphs[k + 1..].iter().take_while(|q| q.level > paragraphs[k].level).count()
}

/// Перетаскивание пункта в «Структуре»: пункт с подпунктами встаёт в тело слайда `to_slide`
/// перед абзацем `before` (номер до переноса; число абзацев — в конец). Пункт получает уровень
/// `level` (иначе свой), но не глубже шага от пункта над местом; подпункты сдвигаются вместе с ним.
/// Возвращает номер абзаца, где пункт оказался.
pub(crate) fn move_items(p: &mut Presentation, slide: &SlideId, paragraph: u32, to_slide: &SlideId, before: u32, level: Option<u8>) -> Result<u32, CoreError> {
    let from = slide_index(p, slide)?;
    let to = slide_index(p, to_slide)?;
    let (k, n) = {
        let body = body_mut(Arc::make_mut(&mut p.slides[from]))?;
        let k = paragraph_index(body, paragraph)?;
        (k, item_block_len(&body.body.paragraphs, k))
    };
    let mut before = before as usize;
    if from == to {
        if before > k && before < k + n {
            return Err(invalid("пункт нельзя перенести внутрь его же подпунктов"));
        }
        if before >= k + n {
            before -= n;
        }
    }
    ensure_body(p, to)?;
    // Проверка места до любых правок: запертое или неверное место — без изменений.
    {
        let target = body_mut(Arc::make_mut(&mut p.slides[to]))?;
        let len = target.body.paragraphs.len() - if from == to { n } else { 0 };
        let empty = from != to && target.body.paragraphs.iter().all(|q| q.text().is_empty());
        if !empty && before > len {
            return Err(CoreError::InvalidIndex { index: before as u32, max: len as u32 });
        }
    }

    let src = body_mut(Arc::make_mut(&mut p.slides[from]))?;
    let paragraphs = &mut src.body.paragraphs;
    let mut block: Vec<Paragraph> = paragraphs.drain(k..k + n).collect();
    if paragraphs.is_empty() && from != to {
        let mut keep = block[0].clone();
        keep.runs.truncate(1);
        keep.runs.iter_mut().for_each(|r| r.text.clear());
        keep.level = 0;
        paragraphs.push(keep);
    }

    let target = body_mut(Arc::make_mut(&mut p.slides[to]))?;
    let paragraphs = &mut target.body.paragraphs;
    if paragraphs.iter().all(|q| q.text().is_empty()) {
        paragraphs.clear();
        before = 0;
    }
    let before = before.min(paragraphs.len());
    let max = if before == 0 { 0 } else { (paragraphs[before - 1].level + 1).min(MAX_ITEM_LEVEL) };
    let top = level.unwrap_or(block[0].level).min(max);
    let shift = top as i16 - block[0].level as i16;
    for q in block.iter_mut() {
        q.level = (q.level as i16 + shift).clamp(0, MAX_ITEM_LEVEL as i16) as u8;
    }
    paragraphs.splice(before..before, block);
    Ok(before as u32)
}
