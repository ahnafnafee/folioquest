use crate::{
    book::Book,
    model::{Journal, Passage},
    pdf,
};
use std::path::Path;
#[derive(Clone, Debug)]
pub struct Diagram {
    pub page: usize,
    pub at: usize,
    pub label: String,
    pub caption: String,
    full_page: bool,
}
fn label(s: &str) -> Option<(String, &str)> {
    let (kind, remainder) = [
        ("figures", "Figure"),
        ("figure", "Figure"),
        ("figs", "Figure"),
        ("fig", "Figure"),
        ("ﬁgures", "Figure"),
        ("ﬁgure", "Figure"),
        ("ﬁg", "Figure"),
        ("tables", "Table"),
        ("table", "Table"),
        ("diagram", "Diagram"),
        ("chart", "Chart"),
    ]
    .into_iter()
    .find_map(|(k, v)| {
        s.get(..k.len())
            .filter(|p| p.eq_ignore_ascii_case(k))
            .map(|_| (v, &s[k.len()..]))
    })?;
    let num = remainder
        .strip_prefix('.')
        .unwrap_or(remainder)
        .trim_start();
    let bytes = num.as_bytes();
    let mut end = 0;
    // "Table A1", "Fig. 2.1a" and "TABLE IV" are distinct identifiers.
    // Never attach a dotted reference to the first number alone.
    if bytes.first()?.is_ascii_alphabetic() && bytes.get(1).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if bytes[end].is_ascii_digit() {
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    } else if num.len() < remainder.len() {
        while matches!(bytes.get(end), Some(b'I' | b'V' | b'X')) {
            end += 1;
        }
    }
    if end == 0 {
        return None;
    }
    while bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
        end += 1;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    if bytes[end - 1].is_ascii_digit() && bytes.get(end).is_some_and(u8::is_ascii_alphabetic) {
        end += 1;
    }
    if end > 16 || num[end..].starts_with(char::is_alphanumeric) {
        return None;
    }
    Some((format!("{kind} {}", &num[..end]), &num[end..]))
}
fn references(s: &str) -> impl Iterator<Item = String> + '_ {
    s.char_indices().filter_map(move |(pos, c)| {
        if !matches!(c, 'f' | 'F' | 'ﬁ' | 't' | 'T' | 'd' | 'D' | 'c' | 'C')
            || s[..pos].ends_with(char::is_alphanumeric)
        {
            return None;
        }
        label(&s[pos..]).map(|(id, _)| id)
    })
}
fn mentions(s: &str, tag: &str) -> bool {
    references(s).any(|id| id.eq_ignore_ascii_case(tag))
}
fn unnumbered(row: &str) -> &str {
    let prefix = row.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=3).contains(&prefix) && row[prefix..].starts_with(char::is_whitespace) {
        row[prefix..].trim_start()
    } else {
        row
    }
}
fn numeric_row(row: &str) -> bool {
    row.split_whitespace()
        .filter(|word| {
            word.trim_matches(['(', ')', '%', ',', '*'])
                .parse::<f64>()
                .is_ok()
        })
        .take(2)
        .count()
        == 2
}
pub fn index(raw: &[String], ps: &[Passage], journal: &Journal) -> Vec<Diagram> {
    let mut out = vec![];
    for (page, text) in raw.iter().enumerate() {
        let first_figure = out.len();
        let start = ps.partition_point(|p| p.page < page);
        let end = ps.partition_point(|p| p.page <= page);
        let source = journal.ocr.get(&page).unwrap_or(text);
        let rows: Vec<_> = source.lines().map(str::trim).collect();
        let reading_copy = rows.iter().take(2).any(|s| s.ends_with("Reading copy"));
        let mut lines = rows.iter().copied().enumerate().peekable();
        while let Some((line, raw_row)) = lines.next() {
            let row = unnumbered(raw_row);
            let Some((tag, tail)) = label(row) else {
                continue;
            };
            if raw_row != row
                && !tail
                    .trim_start()
                    .starts_with(['.', ':', '-', '–', '—', '|'])
            {
                continue;
            }
            let tail = tail.trim_start();
            let separator = ['.', ':', '-', '–', '—', '|'];
            let standalone = tail.trim_start_matches(separator).trim().is_empty()
                && rows
                    .iter()
                    .enumerate()
                    .all(|(index, s)| index == line || !s.contains(char::is_alphabetic));
            let continuation =
                if !standalone && tail.trim_start_matches(separator).trim().is_empty() {
                    while matches!(lines.peek(), Some((_, ""))) {
                        lines.next();
                    }
                    let Some(&(_, next)) = lines.peek() else {
                        continue;
                    };
                    if label(next).is_some() || !next.starts_with(char::is_uppercase) {
                        continue;
                    }
                    Some(next)
                } else {
                    None
                };
            if !standalone
                && continuation.is_none()
                && !tail.starts_with(separator)
                && !tail.starts_with(char::is_uppercase)
                && !(tail.starts_with('(') && tail.as_bytes().get(2) == Some(&b')'))
            {
                continue;
            }
            let clean = row.split_whitespace().collect::<Vec<_>>().join(" ");
            let first = clean.split_whitespace().next().unwrap_or("");
            let mut caption = clean.clone();
            if let Some(next) = continuation {
                caption.push(' ');
                caption.push_str(next);
                lines.next();
            }
            // A narrow figure may have only one caption word per printed line.
            // Keep scanning non-heading continuations without swallowing the next label.
            // A lower-case line after an already substantial title may instead
            // belong to the adjacent column. Only extend short caption starts.
            let limit = if caption.chars().count() < 32 { 12 } else { 0 };
            for _ in 0..limit {
                if caption.ends_with(['.', '!', '?', ':', ';']) {
                    break;
                }
                let Some(&(_, next)) = lines.peek() else {
                    break;
                };
                if !next.starts_with(char::is_lowercase)
                    || label(next).is_some()
                    || caption.len() + next.len() > 450
                {
                    break;
                }
                caption.push(' ');
                caption.push_str(next);
                lines.next();
            }
            caption = caption.replace(['\u{2}', '\u{ad}'], "");
            let Some(i) = (start..end)
                .find(|&i| {
                    let t = &ps[i].text;
                    t.contains(&caption)
                        || (continuation.is_none() && t.contains(&clean))
                        || t.starts_with(first) && mentions(t, &tag) && clean.starts_with(t)
                })
                .or_else(|| (start..end).find(|&i| mentions(&ps[i].text, &tag)))
            else {
                continue;
            };
            if !out
                .iter()
                .any(|x: &Diagram| x.label == tag && x.page == page)
            {
                out.push(Diagram {
                    // Reading copies place a table image above its caption. The
                    // normal below-caption crop would show only unrelated prose.
                    full_page: standalone
                        || (tag.starts_with("Table")
                            && (reading_copy
                                || rows[..line]
                                    .iter()
                                    .rev()
                                    .take(7)
                                    .filter(|s| numeric_row(s))
                                    .count()
                                    >= 3)),
                    page,
                    at: i,
                    label: tag,
                    caption,
                });
            }
        }
        // Multiple captions can be merged into a single passage. The reader
        // can show only one preview at this position, so include all visuals.
        let figures = &mut out[first_figure..];
        for i in 0..figures.len() {
            for j in 0..i {
                if figures[i].at == figures[j].at {
                    figures[i].full_page = true;
                    figures[j].full_page = true;
                }
            }
        }
    }
    out
}
impl Book {
    pub fn diagram(&self) -> Option<&Diagram> {
        let p = self.current();
        self.diagrams
            .iter()
            .find(|d| d.at == self.journal.at)
            .or_else(|| {
                references(&p.text).find_map(|id| {
                    self.diagrams
                        .iter()
                        .filter(|d| id.eq_ignore_ascii_case(&d.label))
                        .min_by_key(|d| d.page.abs_diff(p.page))
                })
            })
    }
}
impl Diagram {
    pub fn render(&self, data: &[u8], password: &str, path: &Path) -> anyhow::Result<(u32, u32)> {
        pdf::render_figure(
            data,
            password,
            self.page,
            path,
            (!self.full_page).then_some((&self.caption, self.label.starts_with("Table"))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_labels_and_table_direction() {
        let raw = vec![
            "26\nFig 1.".to_owned(),
            "1 Tables\n2 Table 1: Participant demographics\nAge Duration".to_owned(),
            "Cadence Reading copy\nTable 2: Measured time".to_owned(),
            "Rider 23 33\nRider 12 42\nRider 17 44\nTable 3. Measurements".to_owned(),
            "Fig. 8 Elevation map\nFig. 9 Slope gradient map".to_owned(),
        ];
        let j = Journal::default();
        let mut ps = crate::model::parse(&raw, &j);
        ps.retain(|p| p.page != 4);
        ps.push(Passage {
            page: 4,
            heading: String::new(),
            text: raw[4].replace('\n', " "),
            blank: false,
        });
        let figures = index(&raw, &ps, &j);
        assert_eq!(figures.len(), 6);
        assert_eq!(figures[0].label, "Figure 1");
        assert_eq!(figures[1].caption, "Table 1: Participant demographics");
        assert!(!figures[1].full_page);
        assert!(figures[2..].iter().all(|d| d.full_page));
    }
    #[test]
    fn long_caption_does_not_take_the_next_column() {
        let title = "Fig. 10 Slip ratio function for each of the two locomotion models";
        let raw = vec![format!(
            "{title}\ntwo different simulations were performed."
        )];
        let j = Journal::default();
        let figures = index(&raw, &crate::model::parse(&raw, &j), &j);
        assert_eq!(figures[0].caption, title);
    }
    #[test]
    fn wraps_without_absorbing_following_text() {
        let raw=vec!["Figure 1. A\nstandard\ncycling\nsystem with\nfeedback.\nnext paragraph\nFig. 2. Another test\nTable 1. Cadence".to_owned()];
        let j = Journal::default();
        let figures = index(&raw, &crate::model::parse(&raw, &j), &j);
        assert_eq!(figures.len(), 3);
        assert_eq!(
            figures[0].caption,
            "Figure 1. A standard cycling system with feedback."
        );
        assert_eq!(figures[1].caption, "Fig. 2. Another test");
    }
    #[test]
    fn references() {
        assert!(mentions("Shown in (Fig. 2).", "Figure 2"));
        assert!(!mentions("Figure 21 lists features.", "Figure 2"));
        assert!(mentions("Table 1. A table", "Table 1"));
        assert!(!mentions("See Fig. 2.1 for details.", "Figure 2"));
        assert!(mentions("Results (ﬁg. 2.1a)", "Figure 2.1a"));
        assert!(mentions("See Table IV.", "Table IV"));
        assert!(mentions("See Tables A1 and A2.", "Table A1"));
        assert!(!mentions("unﬁgured stable 1", "Table 1"));
        assert!(mentions("Also see Figure I.14.", "Figure I.14"));
        assert!(!mentions("a Table 12months", "Table 12"));
        assert!(!mentions("a chart", "Chart 1"));
    }
    #[test]
    fn distinct_figure_identifiers_and_titles() {
        let pages=vec!["Figure 2 shows the variation.\nFig. 2.1a. Power\nTABLE IV\nRider characteristics\nTable A1. Questionnaire\nTable 1\u{2002}Descriptive statistics\nFigure 2. Cadence".to_string()];
        let journal = Journal::default();
        let ps = crate::model::parse(&pages, &journal);
        let figs = index(&pages, &ps, &journal);
        assert_eq!(
            figs.iter().map(|f| f.label.as_str()).collect::<Vec<_>>(),
            ["Figure 2.1a", "Table IV", "Table A1", "Table 1", "Figure 2"]
        );
        assert_eq!(figs[1].caption, "TABLE IV Rider characteristics");
        assert_ne!(figs[4].at, 0);
    }
    #[test]
    #[ignore = "Requires synthetic paper fixtures and FOLIO_TEST_DLL"]
    fn diagram_matrix() -> anyhow::Result<()> {
        let mut paths = vec![std::path::PathBuf::from("target/papers/04-figures.pdf")];
        if let Some(real) = std::env::var_os("FOLIO_TEST_GAME") {
            paths.push(real.into())
        }
        let dir = tempfile::tempdir()?;
        for (i, path) in paths.into_iter().enumerate() {
            let b = Book::open(path, String::new())?;
            assert_eq!(b.diagrams.len(), if i == 0 { 2 } else { 4 });
            for (n, d) in b.diagrams.iter().enumerate() {
                let path = dir.path().join(format!("{i}-{n}.png"));
                let (x, y) = d.render(&b.data, &b.password, &path)?;
                println!(
                    "case {i}-{n} page {} {} at {} {x}x{y}",
                    d.page + 1,
                    d.label,
                    d.at
                );
                if let Some(dest) = std::env::var_os("FOLIO_CROP_INSPECT") {
                    std::fs::copy(&path, Path::new(&dest).join(path.file_name().unwrap()))?;
                }
                assert!(x > y);
            }
        }
        Ok(())
    }
}
