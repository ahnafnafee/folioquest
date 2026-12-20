use super::*;

#[derive(Debug, PartialEq)]
struct Section<'a> {
    name: &'a str,
    start: usize,
    target: usize,
}

// The outline is a view of the journal's passage indices. A heading may be
// separate from its paragraph or attached to it by the PDF text layer.
fn sections<'a>(ps: &'a [Passage], title: &str) -> Vec<Section<'a>> {
    let repeated = pages::running_titles(ps);
    let title = pages::header_key(title);
    let first = abstract_start(ps).map_or(0, |at| at - 1);
    let mut headings: Vec<Section<'a>> = Vec::new();
    for (i, p) in ps.iter().enumerate().skip(first) {
        if p.blank {
            continue;
        }
        let label = p.heading.trim();
        let line = p.text.trim();
        let transition = i == 0 || ps[i - 1].heading != p.heading;
        let name = if transition && label != "Opening" && outline_heading(label) {
            label
        } else if outline_heading(line) {
            line
        } else {
            continue;
        };
        let key = pages::header_key(name);
        if key.is_empty()
            || key == title
            || repeated.contains(&key)
            || headings
                .last()
                .is_some_and(|h| h.name.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let mut target = i;
        if name.eq_ignore_ascii_case(line)
            && let Some(next) = ps.get(i + 1)
            && next.page == p.page
            && !next.blank
            && next.heading == p.heading
            && !outline_heading(&next.text)
        {
            target += 1;
        }
        headings.push(Section {
            name,
            start: i,
            target,
        });
    }
    headings
}

fn active_section(outline: &[Section<'_>], at: usize) -> Option<usize> {
    outline.partition_point(|s| s.start <= at).checked_sub(1)
}

impl Reader {
    pub(super) fn contents(&self, width: f32) -> El {
        let book = self.book.as_ref().unwrap();
        let (_, _, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let tint = TINT[self.s.theme];
        let current = book.current().page;
        let outline = sections(&book.ps, &book.title);
        let active = active_section(&outline, book.journal.at);
        let mut body = col().w(width).gap(6.).child(
            row()
                .w_full()
                .justify_between()
                .mb(6.)
                .child(text("Contents", 27., ink))
                .child(metadata(
                    format!("Page {} of {}", current + 1, book.raw.len()),
                    15.,
                    muted,
                )),
        );
        if outline.is_empty() {
            let mut grid = row().w_full();
            for page in 0..book.raw.len() {
                let selected = page == current;
                let label = if selected {
                    format!("Current page {}", page + 1)
                } else {
                    format!("Page {}", page + 1)
                };
                grid = grid.child(control(
                    rune::row()
                        .key(format!("contents-page-{page}"))
                        .min_w(54.)
                        .min_h(46.)
                        .px(10.)
                        .center()
                        .radius(14.)
                        .fill(rgb(if selected { tint } else { surface }))
                        .border(1., rgb(if selected { accent } else { soft }))
                        .hover_fill(rgb(soft))
                        .hover_border(rgb(accent))
                        .child(metadata(
                            (page + 1).to_string(),
                            16.,
                            if selected { accent } else { ink },
                        )),
                    label,
                    Cmd::Jump(book.page_start(page)),
                ));
            }
            return body
                .child(text(
                    "No section headings found. Choose a page.",
                    16.,
                    muted,
                ))
                .child(grid);
        }
        if let Some(n) = active {
            body = body.child(text(format!("Reading · {}", outline[n].name), 16., accent).mb(6.));
        }
        for (n, section) in outline.iter().enumerate() {
            let page = book.ps[section.start].page + 1;
            let selected = active == Some(n);
            let inset = section.name.split_whitespace().next().unwrap_or_default();
            let level = if inset.starts_with(|c: char| c.is_ascii_digit()) {
                inset.trim_end_matches('.').matches('.').count().min(2)
            } else {
                0
            };
            let entry = rune::row()
                .key(format!("contents-section-{n}"))
                .w_full()
                .items_center()
                .gap(12.)
                .py(11.)
                .pr(14.)
                .pl(14. + 18. * level as f32)
                .radius(14.)
                .fill(rgb(if selected { tint } else { surface }))
                .border(1., rgb(if selected { accent } else { soft }))
                .hover_fill(rgb(soft))
                .hover_border(rgb(accent))
                .press_fill(rgb(tint))
                .child(text(section.name, 17., ink).min_w(0.).grow(1.))
                .child(metadata(format!("Page {page}"), 15., accent).shrink_by(0.))
                .child(icon("chevron-right", accent, 16.));
            body = body.child(control(
                entry,
                format!("{}, page {page}", section.name),
                Cmd::Jump(section.target),
            ));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn contents_tracks_sections_at_original_positions() {
        let raw = [
            "Research Group\nDigital Object Identifier 10.1234/abc\nAbstract\nParticipants rode for ten minutes.",
            "Cycling And Attention\nMethods\nWe measured cadence.",
            "Cycling And Attention\nResults\nCadence changed.",
        ].map(String::from);
        let mut ps = parse(&raw, &Journal::default());
        ps.push(Passage {
            page: 2,
            text: "2.3 Study design We compared sessions.".into(),
            heading: "2.3 Study design".into(),
            blank: false,
        });
        let outline = sections(&ps, "Sample");
        assert_eq!(
            outline.iter().map(|s| s.name).collect::<Vec<_>>(),
            ["Abstract", "Methods", "Results", "2.3 Study design"]
        );
        assert_eq!(active_section(&outline, 0), None);
        assert_eq!(active_section(&outline, outline[1].start), Some(1));
        assert_eq!(ps[outline[1].target].text, "We measured cadence.");
        assert_eq!(outline[3].target, ps.len() - 1);
    }

    #[test]
    fn jump_and_return_preserve_exact_passage_and_recall_start() {
        let mut reader = crate::sample_reader();
        let b = reader.book.as_mut().unwrap();
        b.raw = vec![
            "Abstract\nOne. Two. Three.".into(),
            "Results\nFour. Five.".into(),
        ];
        b.ps = parse(&b.raw, &b.journal);
        let target = sections(&b.ps, &b.title)[1].target;
        b.journal.at = 2;
        b.journal.start = 1;
        reader.position(target, true);
        reader.position(target, true);
        assert_eq!(reader.return_at, Some((2, 1)));
        reader.panel = Panel::Contents;
        reader.position(target + 1, true);
        reader.position(target, false);
        reader.return_to_passage();
        let b = reader.book.as_ref().unwrap();
        assert_eq!((b.journal.at, b.journal.start), (2, 1));
        assert!(reader.return_at.is_none());
    }

    #[test]
    fn contents_and_return_controls_fit_compact_and_wide_windows() {
        for (width, height) in [(760., 560.), (1100., 790.)] {
            let mut reader = crate::sample_reader();
            let b = reader.book.as_mut().unwrap();
            b.raw = vec!["No heading on this page.".into(), String::new()];
            b.ps = parse(&b.raw, &b.journal);
            assert!(sections(&b.ps, &b.title).is_empty());
            reader.return_at = Some((1, 1));
            let mut rt = Runtime::new(
                reader,
                Reader::view,
                (width, height),
                Env {
                    scale: 1.5,
                    system_dark: false,
                },
            );
            rt.set_system_reduced_motion(true);
            for (panel, key) in [
                (Panel::Read, "open-contents"),
                (Panel::Read, "return-to-place"),
                (Panel::Contents, "open-pages"),
                (Panel::Contents, "contents-page-1"),
                (Panel::Map, "page-preview-0"),
            ] {
                rt.update(|r, _| r.panel = panel);
                rt.frame(0.016);
                let [x, y, w, h] = rt
                    .presented(key)
                    .unwrap_or_else(|| panic!("Missing {key}"))
                    .0;
                assert!(
                    w > 0.
                        && h > 0.
                        && x >= 0.
                        && x + w <= width + 1.
                        && y >= 0.
                        && y + h <= height + 1.,
                    "{key} {x} {y} {w} {h}"
                );
            }
        }
    }
}
