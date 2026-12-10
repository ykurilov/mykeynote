//! Смена размера слайда, как у Keynote 14.5 в «Документ» › «Размер слайда»: тема получает
//! свои макеты нового размера, а всё на слайдах — ×k по центру. Кегли заполнителей,
//! равные кеглю макета, берут кегль нового макета; прочие — ×k.
use mk_model::*;

/// `p` со слайдами размера `size`.
pub fn resized(p: &Presentation, size: Size) -> Presentation {
    let from = p.slide_size;
    let mut next = p.clone();
    if from == size || from.width <= 0.0 || from.height <= 0.0 {
        next.slide_size = size;
        return next;
    }
    let theme = mk_themes::theme_for_size(&p.theme, from, size);
    let (k, dx, dy) = mk_themes::fit(from, size);
    for slide in &mut next.slides {
        let old = std::sync::Arc::clone(slide);
        let s = std::sync::Arc::make_mut(slide);
        for o in &mut s.objects {
            let bases = (p.theme.placeholder_text_base(&old, &o.id), theme.placeholder_text_base(&old, &o.id));
            let layout_size = match bases {
                (Some(a), Some(b)) => a.char_style.font_size.zip(b.char_style.font_size),
                _ => None,
            };
            scale_object(o, k, dx, dy, layout_size);
        }
    }
    next.theme = theme.into();
    next.slide_size = size;
    next
}

/// Объект ×k со сдвигом; `layout_size` — кегль макета до и после.
fn scale_object(o: &mut SlideObject, k: f64, dx: f64, dy: f64, layout_size: Option<(f64, f64)>) {
    o.frame = mk_themes::scale_frame(o.frame, k, dx, dy);
    let size = |x: f64| match layout_size {
        Some((a, b)) if (x - a).abs() < 1e-9 => b,
        _ => x * k,
    };
    match &mut o.content {
        ObjectContent::Text(t) => t.text.map_sizes(size, k),
        ObjectContent::Shape(s) => {
            if let Some(t) = &mut s.text {
                t.map_sizes(size, k);
            }
            if let Some(st) = &mut s.stroke {
                st.width *= k;
            }
        }
        ObjectContent::Image(i) => {
            if let Some(st) = &mut i.stroke {
                st.width *= k;
            }
        }
        ObjectContent::Table(t) => {
            t.columns.iter_mut().for_each(|w| *w *= k);
            for row in &mut t.rows {
                row.height *= k;
                for cell in &mut row.cells {
                    cell.text.scale_sizes(k, false);
                }
            }
        }
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|c| scale_object(c, k, dx, dy, None)),
        _ => {}
    }
}
