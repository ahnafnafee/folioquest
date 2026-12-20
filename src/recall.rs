use super::*;

fn page_number(ps: &[Passage], j: &Journal, n: usize) -> bool {
    let p = &ps[n];
    let line = p.text.trim();
    if !line.starts_with(|c: char| c.is_ascii_digit())
        || line != (p.page + 1).to_string()
        || j.marks.contains(&n)
        || j.notes.contains_key(&n)
        || j.pin == Some(n)
        || j.found.contains(&n)
    {
        return false;
    }
    let prose = |q: &Passage| {
        !q.blank
            && q.heading != q.text
            && q.text
                .split_whitespace()
                .filter(|word| word.contains(char::is_alphabetic))
                .count()
                >= 3
    };
    if n == 0 || ps[n - 1].page != p.page {
        ps[n + 1..]
            .iter()
            .take_while(|q| q.page == p.page)
            .any(prose)
    } else if ps.get(n + 1).is_none_or(|q| q.page != p.page) {
        ps[..n]
            .iter()
            .rev()
            .take_while(|q| q.page == p.page)
            .any(prose)
    } else {
        false
    }
}

pub(crate) fn focus_neighbor(ps: &[Passage], j: &Journal, delta: i32) -> Option<usize> {
    let step = delta.signum() as isize;
    if step == 0 {
        return None;
    }
    let mut n = j.at;
    loop {
        n = n.checked_add_signed(step)?;
        ps.get(n)?;
        if !page_number(ps, j, n) {
            return Some(n);
        }
    }
}

// Journal positions remain raw PDF passage indices. Only the recall counter
// and reveal list use the filtered sequence.
pub(crate) fn recall_group(
    ps: &[Passage],
    j: &Journal,
    interval: usize,
) -> Option<(Vec<usize>, usize)> {
    let first = abstract_start(ps).unwrap_or(0);
    if interval == 0 || j.at < first || ps.get(j.at)?.printed() {
        return None;
    }
    let repeated = pages::running_titles(ps);
    let counts = |&n: &usize| {
        let p = &ps[n];
        let opening = n < 2 || ps[n - 2].page != p.page;
        !p.text.trim().eq_ignore_ascii_case(p.heading.trim())
            && !page_number(ps, j, n)
            && !(opening
                && !p.text.trim().ends_with(['.', '!', '?'])
                && !repeated.is_empty()
                && repeated.contains(&pages::header_key(&p.text)))
    };
    if !counts(&j.at) {
        return None;
    }
    let start = j.start.min(j.at).max(first);
    let mut indices: Vec<_> = (start..=j.at)
        .rev()
        .take_while(|&n| !ps[n].printed())
        .filter(counts)
        .take(interval + 1)
        .collect();
    if indices.len() > interval {
        indices.truncate(1);
    }
    indices.reverse();
    let remaining = (j.at + 1..ps.len())
        .take_while(|&n| !ps[n].printed())
        .filter(counts)
        .take(interval - indices.len())
        .count();
    let total = indices.len() + remaining;
    Some((indices, total))
}

fn recall_span(first: usize, last: usize, count: usize) -> String {
    let pages = if first == last {
        format!("Page {}", first + 1)
    } else {
        format!("Pages {}–{}", first + 1, last + 1)
    };
    let unit = if count == 1 { "passage" } else { "passages" };
    format!("{pages}   ·   {count} {unit}")
}

impl Reader {
    pub(super) fn recall_view(&self, cx: &rune::Cx<Self>, width: f32) -> rune::El {
        let book = self.book.as_ref().unwrap();
        let (_, _, surface, ink, muted, accent, _) = PALETTES[self.s.theme];
        let j = &book.journal;
        let passages: Vec<_> = recall_group(&book.ps, j, self.s.interval)
            .map(|(indices, _)| indices.into_iter().map(|i| &book.ps[i]).collect())
            .unwrap_or_else(|| vec![book.current()]);
        let current = book.current();
        let first = passages.first().copied().unwrap_or(current);
        let heading = first.heading.trim();
        let key = pages::header_key(heading);
        let show_section = !key.is_empty()
            && heading != "Opening"
            && heading.chars().count() <= 42
            && passages.iter().all(|p| p.heading.trim() == heading)
            && key != pages::header_key(&book.title)
            && !pages::running_titles(&book.ps).contains(&key);
        let mut context = row().w_full().flex_wrap().justify_between();
        if show_section {
            context =
                context.child(text(heading, 16., accent).font(rune::TextStyle::new(16., 600.)));
        }
        context = context.child(super::metadata(
            recall_span(first.page, current.page, passages.len()),
            15.,
            muted,
        ));
        let mut body = col().w(width).child(context);
        let check = self.btn(
            cx,
            "Quick check",
            Cmd::Tutor(crate::tutor::Command::Check),
            false,
        );
        if !self.visible {
            let show = if passages.len() == 1 {
                "Show passage"
            } else {
                "Show passages"
            };
            return body
                .child(text("What was the main idea?", 27., ink))
                .child(text(
                    "Say it aloud or type a few words here. Both are optional.",
                    16.,
                    muted,
                ))
                .child(self.edit_field(cx))
                .child(
                    row()
                        .child(self.btn(cx, format!("{show}   Enter"), Cmd::Reveal, true))
                        .child(check),
                );
        }
        if !self.edit.trim().is_empty() {
            body = body.child(
                col()
                    .gap(4.)
                    .fill(rgb(surface))
                    .radius(18.)
                    .padding(16.)
                    .child(text("Your words", 16., accent).font(rune::TextStyle::new(16., 600.)))
                    .child(self.passage(&self.edit, ink)),
            );
        }
        body = body.child(text("From the paper", 24., ink));
        for p in passages {
            body = body.child(
                self.passage(&p.text, ink)
                    .border_sides([0., 0., 0., 2.], rgb(accent))
                    .pl(12.),
            );
        }
        body.child(row().child(check))
    }
}

#[test]
fn focus_skips_only_unmarked_matching_boundary_numbers_on_prose_pages() {
    let ps: Vec<_> = [
        (0, "A real sentence."),
        (0, "1"),
        (1, "2"),
        (1, "Another real sentence."),
        (1, "2"),
        (1, "An extra sentence."),
        (1, "7"),
        (2, "3"),
        (3, "Last real sentence."),
        (3, "4"),
    ]
    .into_iter()
    .map(|(page, text)| Passage {
        page,
        text: text.into(),
        heading: String::new(),
        blank: false,
    })
    .collect();
    let mut j = Journal::default();
    assert_eq!(focus_neighbor(&ps, &j, 1), Some(3));
    j.at = 3;
    assert_eq!(focus_neighbor(&ps, &j, -1), Some(0));
    assert_eq!(recall_group(&ps, &j, 3), Some((vec![0, 3], 3)));
    assert_eq!(focus_neighbor(&ps, &j, 1), Some(4));
    j.marks.insert(2);
    assert_eq!(focus_neighbor(&ps, &j, -1), Some(2));
    j.at = 5;
    assert_eq!(focus_neighbor(&ps, &j, 1), Some(6));
    j.at = 6;
    assert_eq!(focus_neighbor(&ps, &j, 1), Some(7));
    j.at = 8;
    assert_eq!(focus_neighbor(&ps, &j, 1), None);
    j.notes.insert(9, "Keep".into());
    assert_eq!(focus_neighbor(&ps, &j, 1), Some(9));
}

#[test]
fn headings_do_not_trigger_or_fill_a_recall_group() {
    let ps: Vec<_> = [
        (0, "First.", ""),
        (1, "Title / subtitle", ""),
        (1, "Introduction", "Introduction"),
        (1, "Second.", "Introduction"),
        (2, "Title / subtitle", ""),
        (2, "Third.", "Introduction"),
        (2, "Methods", "Methods"),
    ]
    .into_iter()
    .map(|(page, text, heading)| Passage {
        page,
        text: text.into(),
        heading: heading.into(),
        blank: false,
    })
    .collect();
    let group = |at, interval| {
        recall_group(
            &ps,
            &Journal {
                at,
                ..Default::default()
            },
            interval,
        )
    };
    assert_eq!(group(0, 3), Some((vec![0], 3)));
    for n in [1, 2, 4, 6] {
        assert_eq!(group(n, 1), None);
        assert_eq!(group(n, 3), None);
    }
    assert_eq!(group(3, 3), Some((vec![0, 3], 3)));
    assert_eq!(group(5, 3), Some((vec![0, 3, 5], 3)));
    assert_eq!(group(5, 5), Some((vec![0, 3, 5], 3)));
    assert_eq!(group(5, 2), Some((vec![5], 1)));
}

#[test]
fn reading_does_not_pause_by_default() {
    let s = Settings::default();
    assert_eq!(s.interval, 0);
    let ps = parse(
        &["First. Second. Third. Fourth.".into()],
        &Journal::default(),
    );
    assert!(ps.len() >= 4);
    for at in 0..ps.len() {
        let journal = Journal {
            at,
            ..Default::default()
        };
        assert!(recall_group(&ps, &journal, s.interval).is_none());
    }
}

#[test]
fn recall_context_uses_printed_page_numbers() {
    assert_eq!(recall_span(0, 0, 1), "Page 1   ·   1 passage");
    assert_eq!(recall_span(1, 3, 5), "Pages 2–4   ·   5 passages");
}
