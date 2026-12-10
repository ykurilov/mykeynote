//! Чей переход играет при входе в слайд. У нас переход — у слайда, с которого уходим (как у Keynote);
//! в PPTX `p:transition` слайда — эффект входа в него. Пропущенные слайды в показе не участвуют.

/// Для каждого слайда — номер слайда, с которого в него приходят в показе:
/// предыдущий показываемый, у первого — последний показываемый при повторе показа.
pub(crate) fn entered_from(skipped: &[bool], loop_show: bool) -> Vec<Option<usize>> {
    let shown: Vec<usize> = (0..skipped.len()).filter(|&i| !skipped[i]).collect();
    let mut from = vec![None; skipped.len()];
    for (k, &i) in shown.iter().enumerate() {
        from[i] = match k {
            0 if loop_show => shown.last().copied(),
            0 => None,
            _ => Some(shown[k - 1]),
        };
    }
    from
}

/// Обратное: для каждого слайда — слайд, в который с него уходят (если уходят).
pub(crate) fn left_to(skipped: &[bool], loop_show: bool) -> Vec<Option<usize>> {
    let mut to = vec![None; skipped.len()];
    for (j, from) in entered_from(skipped, loop_show).into_iter().enumerate() {
        if let Some(i) = from {
            to[i] = Some(j);
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_slides_are_passed_and_loop_closes_the_ring() {
        let skipped = [false, true, false, false];
        assert_eq!(entered_from(&skipped, false), vec![None, None, Some(0), Some(2)]);
        assert_eq!(entered_from(&skipped, true), vec![Some(3), None, Some(0), Some(2)]);
        assert_eq!(left_to(&skipped, false), vec![Some(2), None, Some(3), None]);
        assert_eq!(left_to(&skipped, true), vec![Some(2), None, Some(3), Some(0)]);
        assert_eq!(entered_from(&[false], true), vec![Some(0)], "один слайд при повторе входит сам в себя");
    }
}
