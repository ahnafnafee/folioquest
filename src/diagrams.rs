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
}
fn label(s: &str) -> Option<(String, &str)> {
    let (kind, remainder) = [
        ("figure", "Figure"),
        ("fig", "Figure"),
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
    let num = remainder.trim_start_matches('.').trim_start();
    let end = num.bytes().take_while(|b| b.is_ascii_digit()).count();
    if end == 0 || end > 5 || num[end..].starts_with(char::is_alphanumeric) {
        return None;
    }
    Some((format!("{kind} {}", &num[..end]), &num[end..]))
}
fn mentions(s: &str, tag: &str) -> bool {
    s.split_whitespace().any(|word| {
        let pos = word.as_ptr() as usize - s.as_ptr() as usize;
        label(s[pos..].trim_start_matches(['(', '['])).is_some_and(|(id, _)| id == tag)
    })
}
pub fn index(raw: &[String], ps: &[Passage], journal: &Journal) -> Vec<Diagram> {
    let mut out = vec![];
    for (page, text) in raw.iter().enumerate() {
        let start = ps.partition_point(|p| p.page < page);
        let end = ps.partition_point(|p| p.page <= page);
        for row in journal
            .ocr
            .get(&page)
            .unwrap_or(text)
            .lines()
            .map(str::trim)
        {
            let Some((tag, tail)) = label(row) else {
                continue;
            };
            let tail = tail.trim_start();
            if !tail.starts_with(['.', ':', '-', '–', '—']) && !tail.starts_with(char::is_uppercase)
            {
                continue;
            }
            if tail.starts_with('.') && tail[1..].starts_with(|x: char| x.is_ascii_digit()) {
                continue;
            }
            let clean = row.split_whitespace().collect::<Vec<_>>().join(" ");
            let first = clean.split_whitespace().next().unwrap_or("");
            let Some(i) = (start..end)
                .find(|&i| {
                    let t = &ps[i].text;
                    t.contains(&clean)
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
                    page,
                    at: i,
                    label: tag,
                    caption: clean,
                });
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
                self.diagrams
                    .iter()
                    .filter(|d| mentions(&p.text, &d.label))
                    .min_by_key(|d| d.page.abs_diff(p.page))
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
            Some((&self.caption, self.label.starts_with("Table"))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn references() {
        assert!(mentions("Shown in (Fig. 2).", "Figure 2"));
        assert!(!mentions("Figure 21 lists features.", "Figure 2"));
        assert!(mentions("Table 1. A table", "Table 1"));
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
