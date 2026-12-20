use super::*;
use std::collections::HashSet;

const PAGE_BATCH: usize = 6;

// Running titles often include a changing page number, especially after OCR.
pub(super) fn header_key(line: &str) -> String {
    line.trim_matches(|c: char| !c.is_alphabetic())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub(super) fn running_titles(ps: &[Passage]) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut repeated = HashSet::new();
    // Sample the opening pages rather than scanning a whole book on every paint.
    for page in ps.chunk_by(|a, b| a.page == b.page).take(32) {
        let mut local = HashSet::new();
        for p in page.iter().take(2) {
            if p.blank || p.text.len() > 220 {
                continue;
            }
            let key = header_key(&p.text);
            if key.len() > 5 && local.insert(key.clone()) && !seen.insert(key.clone()) {
                repeated.insert(key);
            }
        }
    }
    repeated
}

// Return the passage to open and a short, identifiable preview of the page.
fn preview(page: &[Passage], repeated: &HashSet<String>) -> (usize, String) {
    if page.first().is_none_or(|p| p.blank) {
        return (0, "Original PDF page".into());
    }
    let start = page
        .iter()
        .position(|p| p.text.eq_ignore_ascii_case("abstract"))
        .unwrap_or(0);
    let mut section = None;
    let mut first = None;
    for (n, p) in page.iter().enumerate().skip(start) {
        let line = p.text.trim();
        let key = header_key(line);
        if key.is_empty()
            || repeated.contains(&key)
            || line.contains('@')
            || key.starts_with("published by ")
            || key.starts_with("doi ")
            || key.starts_with("https")
            || (line.contains(',')
                && line
                    .split_whitespace()
                    .filter(|s| s.starts_with(char::is_lowercase))
                    .count()
                    <= 1)
        {
            continue;
        }
        first.get_or_insert(n);
        // Some PDF text layers join a numbered running title and the first sentence.
        if n == 0 {
            let content = line.trim_start_matches(|c: char| !c.is_alphabetic());
            if let Some(title) = repeated
                .iter()
                .filter(|t| content.to_lowercase().starts_with(t.as_str()))
                .max_by_key(|t| t.len())
            {
                let rest = content
                    .split_whitespace()
                    .skip(title.split_whitespace().count())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !rest.is_empty() {
                    return (n, rest);
                }
            }
        }
        if p.text == p.heading {
            section.get_or_insert((n, line));
            continue;
        }
        if line.split_whitespace().count() >= 4 {
            return (
                n,
                section.map_or_else(|| line.to_string(), |(_, title)| title.to_string()),
            );
        }
    }
    if let Some((n, title)) = section {
        return (n, title.to_string());
    }
    first.map_or_else(
        || (0, "Original PDF page".into()),
        |n| (n, page[n].text.clone()),
    )
}

impl Reader {
    pub(super) fn page_picker(&self, cx: &rune::Cx<Self>, width: f32) -> rune::El {
        let book = self.book.as_ref().unwrap();
        let count = book.raw.len();
        let current = book.current().page;
        let start = self.offset.min(count.saturating_sub(PAGE_BATCH));
        let end = (start + PAGE_BATCH).min(count);
        let (_, _, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let tint = TINT[self.s.theme];
        let mut repeated = running_titles(&book.ps);
        let mut seen = HashSet::new();
        for raw in book.raw.iter().take(32) {
            if let Some(line) = raw.lines().find(|l| !l.trim().is_empty()) {
                let key = header_key(line);
                if key.len() > 5 && !seen.insert(key.clone()) {
                    repeated.insert(key);
                }
            }
        }
        let mut header = row()
            .w_full()
            .flex_wrap()
            .justify_between()
            .mb(8.)
            .child(text("Choose a page", 25., ink))
            .child(super::metadata(
                format!("Reading page {} of {count}", current + 1),
                15.,
                muted,
            ));
        if start > 0 {
            header = header.child(self.btn(
                cx,
                "← Earlier pages",
                Cmd::Browse(start.saturating_sub(PAGE_BATCH)),
                false,
            ));
        }
        if end < count {
            header = header.child(self.btn(cx, "Later pages →", Cmd::Browse(end), false));
        }
        let mut body = col().w(width).gap(4.).child(header);
        for page in start..end {
            let at = book.page_start(page);
            let stop = book.ps.partition_point(|p| p.page <= page);
            let (skip, label) = preview(&book.ps[at..stop], &repeated);
            let illustrations = book
                .diagrams
                .iter()
                .filter(|d| d.page == page)
                .take(2)
                .map(|d| d.label.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            let selected = page == current;
            let first_line = book.raw[page]
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !repeated.contains(&header_key(l)));
            let label = first_line
                .filter(|l| {
                    label.starts_with(*l) && (2..=6).contains(&l.split_whitespace().count())
                })
                .unwrap_or(&label);
            let target = at + skip;
            let blank = book.ps[at].blank;
            let mut entry = rune::row()
                .items_center()
                .gap(8.)
                .key(format!("page-preview-{page}"))
                .label(format!("Page {}. {label}", page + 1))
                .w_full()
                .cursor(rune::Cursor::Pointer)
                .radius(14.)
                .py(8.)
                .px(12.)
                .fill(rgb(if selected { tint } else { surface }))
                .border(1., rgb(if selected { accent } else { soft }))
                .hover_fill(rgb(soft))
                .hover_border(rgb(accent))
                .press_fill(rgb(tint))
                .child(super::metadata(format!("Page {}", page + 1), 16., accent).min_w(82.))
                .child(text(label, 16., ink).min_w(0.).grow(1.).truncate());
            if !illustrations.is_empty() {
                entry = entry.child(
                    text(shorten(&illustrations, 23), 14., muted)
                        .max_w(width * 0.30)
                        .truncate(),
                );
            }
            if selected {
                entry = entry.child(text("Current", 14., accent));
            }
            body = body.child(entry.on_press(move |r: &mut Self, tx: &mut rune::Tx| {
                r.action(Cmd::Jump(target), tx);
                if blank {
                    r.action(Cmd::Show(Panel::Source), tx);
                }
            }));
        }
        if count > 24 {
            body = body.child(text(
                "To jump to page 12, press Ctrl+F and enter #12.",
                14.,
                muted,
            ));
        }
        body
    }
}

#[test]
fn page_previews_skip_repeated_titles_and_authors() {
    let pages = [
        "Cycling And Attention\nJane Adams, Tom Smith\nAbstract\nWe compared two cycling games.",
        "2 Cycling And Attention\nThe riders kept a steady pace.",
        "Cycling And Attention 3\nMethods\nEveryone rode for ten minutes.",
        "",
        "Cycling And Attention Study design A cycling game adapts.",
    ]
    .map(String::from);
    let ps = parse(&pages, &Journal::default());
    let repeated = running_titles(&ps);
    let shown: Vec<_> = ps
        .chunk_by(|a, b| a.page == b.page)
        .map(|page| {
            let (i, label) = preview(page, &repeated);
            (page[i].text.clone(), label)
        })
        .collect();
    assert_eq!(
        shown[0],
        ("We compared two cycling games.".into(), "Abstract".into())
    );
    assert_eq!(shown[1].1, "The riders kept a steady pace.");
    assert_eq!(shown[2].1, "Methods");
    assert_eq!(shown[3].1, "Original PDF page");
    assert_eq!(shown[4].1, "Study design A cycling game adapts.");
}
