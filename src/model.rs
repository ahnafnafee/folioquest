use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::PathBuf,
};
#[derive(Clone, Debug)]
pub struct Passage {
    pub page: usize,
    pub text: String,
    pub heading: String,
    pub blank: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Highlight,
    Bookmark,
    Comment,
    Sticky,
}

impl AnnotationKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Highlight => "Highlight",
            Self::Bookmark => "Bookmark",
            Self::Comment => "Comment",
            Self::Sticky => "Sticky note",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    pub passage: usize,
    /// UTF-8 byte offsets in the extracted passage.
    pub range: Range<usize>,
    pub quote: String,
    pub kind: AnnotationKind,
    pub body: String,
}

impl Annotation {
    pub fn anchored(&self, text: &str) -> Option<Range<usize>> {
        if self.quote.trim().is_empty() {
            return None;
        }
        if text.get(self.range.clone()) == Some(self.quote.as_str()) {
            return Some(self.range.clone());
        }
        // A change in extraction can move the quote. Avoid guessing when it
        // appears more than once, including overlapping occurrences.
        let start = text.find(&self.quote)?;
        (text.rfind(&self.quote) == Some(start)).then_some(start..start + self.quote.len())
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub layout: u8,
    pub rotation_corrected: bool,
    pub source_zoom: Option<i32>,
    pub return_at: Option<(usize, usize)>,
    pub start: usize,
    pub at: usize,
    pub pin: Option<usize>,
    pub marks: BTreeSet<usize>,
    pub understood: Vec<usize>,
    pub notes: BTreeMap<usize, String>,
    pub annotations: Vec<Annotation>,
    pub found: BTreeSet<usize>,
    pub ocr: BTreeMap<usize, String>,
    pub path: PathBuf,
}
impl Journal {
    pub fn toggle_understood(&mut self) {
        if self.understood.contains(&self.at) {
            self.understood.retain(|i| *i != self.at);
        } else {
            self.understood.push(self.at);
        }
    }

    pub fn prior_idea(&self, passages: &[Passage]) -> Option<usize> {
        self.understood
            .iter()
            .rev()
            .copied()
            .find(|&i| i < self.at && passages.get(i).is_some_and(|p| !p.printed()))
    }

    pub fn block_start(&self, interval: usize) -> usize {
        if interval == 0 {
            return self.at.saturating_sub(2);
        }
        if self.start <= self.at && self.at - self.start < interval {
            self.start
        } else {
            self.at
        }
    }
}
pub fn abstract_start(ps: &[Passage]) -> Option<usize> {
    let n = ps
        .iter()
        .take(150)
        .position(|p| p.text.eq_ignore_ascii_case("abstract"))?;
    ps.get(n + 1).filter(|p| !p.blank).map(|_| n + 1)
}

pub fn phrases(t: &str) -> Vec<String> {
    let mut parts = vec![];
    let mut current = vec![];
    for w in t.split_whitespace() {
        if current.len() >= 6
            && matches!(
                w,
                "because"
                    | "while"
                    | "which"
                    | "although"
                    | "whereas"
                    | "that"
                    | "and"
                    | "but"
                    | "when"
                    | "to"
            )
        {
            parts.push(current.join(" "));
            current.clear();
        }
        current.push(w);
        if current.len() >= 14 || current.len() >= 4 && w.ends_with([',', ';', ':', '—']) {
            parts.push(current.join(" "));
            current.clear();
        }
    }
    if !current.is_empty() {
        parts.push(current.join(" "))
    }
    parts
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub explainer: crate::explain::Config,
    pub library: Option<PathBuf>,
    pub library_sort: crate::library::Sort,
    pub search_sort: crate::library::Sort,
    pub font: usize,
    pub size: i32,
    pub space: i32,
    pub theme: usize,
    pub mode: usize,
    pub speed: i32,
    pub wpm: u64,
    pub goal: usize,
    pub interval: usize,
    pub prev: bool,
    pub width: i32,
    #[serde(default)]
    pub phone_seen: u64,
    pub recent: Vec<PathBuf>,
    pub recent_places: BTreeMap<PathBuf, SavedPlace>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            explainer: Default::default(),
            library: None,
            library_sort: Default::default(),
            search_sort: crate::library::Field::Relevance.initial(),
            font: 0,
            size: 23,
            space: 16,
            theme: DEFAULT_THEME,
            mode: 3,
            speed: 0,
            wpm: 150,
            goal: 3,
            interval: 0,
            prev: true,
            width: 770,
            phone_seen: 0,
            recent: vec![],
            recent_places: BTreeMap::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPlace {
    pub page: usize,
    pub pages: usize,
    pub passage: usize,
    pub passages: usize,
}
// Slot zero follows the default. Preserve the stored indices of the other faces.
pub const FONTS: [&str; 6] = [
    "Google Sans",
    "Segoe UI",
    "Arial",
    "Tahoma",
    "Calibri",
    "Verdana",
];
// Keep the palette order stable for saved theme indices.
pub const DEFAULT_THEME: usize = 11;

#[test]
fn blue_is_the_default_without_remapping_paper() {
    assert_eq!(PALETTES[Settings::default().theme].0, "Blue Light");
    assert_eq!(PALETTES[0].0, "Paper");
}

pub const PALETTES: [(&str, u32, u32, u32, u32, u32, u32); 13] = [
    (
        "Paper", 0xf7faf4, 0xffffff, 0x172820, 0x485a50, 0x21523c, 0xe8f0e5,
    ),
    (
        "Glacier", 0xebf3ff, 0xfaffff, 0x1b2f49, 0x455d79, 0x185692, 0xd5e6fa,
    ),
    (
        "Apricot", 0xffefe1, 0xfffbf4, 0x39261d, 0x715746, 0x914025, 0xf7dfca,
    ),
    (
        "Orbit", 0x191927, 0x25263c, 0xf7f4ff, 0xbdbdd7, 0xc4b6ff, 0x454566,
    ),
    (
        "Forest", 0x111b16, 0x202c23, 0xe1eee3, 0xb6c9bb, 0xa9d9b6, 0x324c3c,
    ),
    (
        "Slack Light", 0xf9f5fa, 0xffffff, 0x221c24, 0x59475c, 0x611f69, 0xeee3f0,
    ),
    (
        "Slack Dark", 0x1a101d, 0x29152d, 0xfff5ff, 0xe1c8e5, 0xf3aff9, 0x462747,
    ),
    (
        "GitHub Light", 0xf6f8fa, 0xffffff, 0x1f2328, 0x424a53, 0x0550ae, 0xeaeef2,
    ),
    (
        "GitHub Dark", 0x0d1117, 0x161b22, 0xf0f6fc, 0xb1bac4, 0x79c0ff, 0x262c36,
    ),
    (
        "High Contrast Light", 0xffffff, 0xffffff, 0x000000, 0x161616, 0x000000, 0xeeeeee,
    ),
    (
        "High Contrast Dark", 0x000000, 0x000000, 0xffffff, 0xeeeeee, 0xffff66, 0x202020,
    ),
    (
        "Blue Light", 0xf3f8fc, 0xffffff, 0x051a2d, 0x30445a, 0x003f78, 0xe0edf7,
    ),
    (
        "Blue Dark", 0x071625, 0x102236, 0xf2f8ff, 0xc5dcf3, 0x95d5ff, 0x20374f,
    ),
];
pub fn shorten(s: &str, n: usize) -> String {
    let mut it = s.chars();
    let mut t = it.by_ref().take(n).collect::<String>();
    if it.next().is_some() {
        t.push('…')
    }
    t
}
fn heading(s: &str) -> bool {
    let n = s.split_whitespace().count();
    n <= 10
        && s.len() < 95
        && s.chars().next().is_some_and(char::is_uppercase)
        && !s.ends_with(['.', ',', ':', ';', '-'])
        && (s.chars().all(|c| !c.is_lowercase())
            || s.split_whitespace()
                .filter(|w| w.chars().next().is_some_and(char::is_uppercase))
                .count()
                * 2
                > n)
}
fn numbered_section(s: &str) -> bool {
    let Some((number, name)) = s.split_once(char::is_whitespace) else {
        return false;
    };
    let number = number.trim_end_matches('.');
    let decimal = number.split('.').all(|part| {
        !part.is_empty() && part.len() <= 2 && part.bytes().all(|b| b.is_ascii_digit())
    });
    let roman = matches!(
        number,
        "I" | "II" | "III" | "IV" | "V" | "VI" | "VII" | "VIII" | "IX" | "X"
    );
    (decimal || roman) && name.trim_start().starts_with(char::is_uppercase)
}

pub fn outline_heading(s: &str) -> bool {
    let s = s.trim();
    if s.len() >= 95
        || s.split_whitespace().count() > 10
        || s.ends_with(['.', ',', ':', ';', '-'])
        || s.contains(['@', '©', '=', '∗'])
        || s.contains("://")
    {
        return false;
    }
    let lower = s.to_lowercase();
    if [
        "digital object identifier",
        "doi:",
        "doi ",
        "issn",
        "isbn",
        "published by",
        "copyright",
        "manuscript received",
        "received ",
        "accepted ",
        "index terms",
        "keywords",
        "fig. ",
        "figure ",
        "table ",
        "ieee transactions",
        "vol. ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
        || lower.contains("et al.")
        || lower.contains("university of ")
        || lower.contains(" university")
        || lower.contains(", and ")
    {
        return false;
    }
    (heading(s) || numbered_section(s)) && s.chars().filter(|c| c.is_alphabetic()).count() >= 2
}

// Keep text for search and stable journal indices. Read ambiguous symbols
// from the typeset PDF instead of assigning them guessed Unicode values.
impl Passage {
    pub fn printed(&self) -> bool {
        self.blank || needs_original(&self.text) || flattened_formula(&self.text)
    }
}
// Text layers often reorder limits, radicals and fractions. A native
// operator without TeX markup is a cue to preserve the printed layout.
fn flattened_formula(text: &str) -> bool {
    text.contains('=')
        && text.contains(['∫', '∬', '∭', '∮', '∑', '∏', '√', '∂', '∇'])
        && !text.contains(['\\', '$'])
}

pub fn needs_original(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{fffd}' | '\u{ff00}' | '\u{e000}'..='\u{f8ff}')
            || c.is_control() && !c.is_whitespace()
    })
}

// Some PDF fonts map punctuation to unrelated Latin-1 characters. Repair
// after segmentation so notes and saved passage indices remain stable.
fn repair_punctuation(text: &mut String) {
    if !text.contains(['Ð', '±', 'ª']) || text.contains("://") {
        return;
    }
    let mut result = String::with_capacity(text.len());
    let mut in_quote = false;
    for (i, ch) in text.char_indices() {
        let before = &text[..i];
        let after = &text[i + ch.len_utf8()..];
        let left = before.as_bytes().last().copied().unwrap_or_default();
        let right = after.as_bytes().first().copied().unwrap_or_default();
        result.push(match ch {
            'Ð' if (left.is_ascii_alphabetic() || left == b']') && right.is_ascii_alphabetic() => {
                '—'
            }
            '±' if citation_range(before, after) => '–',
            'ª' if !in_quote
                && (i == 0 || left.is_ascii_whitespace())
                && right.is_ascii_alphabetic()
                && after.contains('º') =>
            {
                in_quote = true;
                '“'
            }
            'º' if in_quote
                && (after.is_empty()
                    || right.is_ascii_whitespace()
                    || b".,;:)".contains(&right)) =>
            {
                in_quote = false;
                '”'
            }
            _ => ch,
        });
    }
    *text = result;
}

fn citation_range(before: &str, after: &str) -> bool {
    let a = before.trim_end_matches(|c: char| c.is_ascii_digit());
    let b = after.trim_start_matches(|c: char| c.is_ascii_digit());
    let first = &before[a.len()..];
    let last = &after[..after.len() - b.len()];
    a.ends_with('[')
        && b.starts_with(']')
        && matches!((first.parse::<u32>(), last.parse::<u32>()), (Ok(x), Ok(y)) if x > 0 && x < y)
}

pub fn parse(pages: &[String], journal: &Journal) -> Vec<Passage> {
    let mut out = vec![];
    let mut title = "Opening".to_string();
    for (page, raw) in pages.iter().enumerate() {
        let input = journal.ocr.get(&page).unwrap_or(raw);
        let mut buf = String::new();

        let clean_input = input.replace(['\u{2}', '\u{ad}'], "");
        if clean_input.trim().is_empty() {
            out.push(Passage {
                page,
                text: "No text layer detected. View the source or run OCR.".into(),
                heading: title.clone(),
                blank: true,
            });
            continue;
        }
        let mut emit = |text: &mut String, section: &str| {
            if !text.is_empty() {
                out.push(Passage {
                    page,
                    text: std::mem::take(text),
                    heading: section.into(),
                    blank: false,
                })
            }
        };
        for mut l in clean_input.lines().map(str::trim) {
            if l.get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("abstract"))
                && !l[8..].starts_with(char::is_alphanumeric)
            {
                emit(&mut buf, &title);
                title = "Abstract".into();
                buf.push_str(&l[..8]);
                l = l[8..].trim_start_matches(['.', '—', '–', ':', '-', '�', ' ']);
                emit(&mut buf, &title);
            }
            if l.is_empty() {
                emit(&mut buf, &title);
                continue;
            }
            let link = (l.starts_with("https://") || l.starts_with("http://"))
                && !l.contains(char::is_whitespace);
            let equation = l.split_once('=').is_some_and(|(a, b)| {
                a.split_whitespace().count() == 1 && b.contains(['+', '*', '/', '^', '(', '√'])
            });
            if journal.layout >= 1 && (link || equation) {
                emit(&mut buf, &title);
                buf.push_str(l);
                emit(&mut buf, &title);
                continue;
            }
            if heading(l) {
                emit(&mut buf, &title);
                // Keep the original passage boundary so existing notes and pins stay put.
                if outline_heading(l) {
                    title = l.to_string();
                }
                buf.push_str(l);
                emit(&mut buf, &title);
                continue;
            }
            if buf.is_empty() && numbered_section(l) && outline_heading(l) {
                title = l.to_string();
            }
            for word in l.split_whitespace() {
                if !buf.is_empty() {
                    buf.push(' ')
                }
                buf.push_str(word);
                let clean = word.trim_end_matches(['”', '"', '’', ')']);
                let end = !(journal.layout >= 1
                    && matches!(clean, "Mrs." | "Ms." | "Figs." | "Eqs." | "."))
                    && clean.ends_with(['.', '?', '!', '。', '！', '？'])
                    && !matches!(
                        clean,
                        "Dr."
                            | "Mr."
                            | "Fig."
                            | "et al."
                            | "al."
                            | "vs."
                            | "e.g."
                            | "i.e."
                            | "Prof."
                            | "Eq."
                            | "No."
                    );
                if end || buf.len() > 900 {
                    emit(&mut buf, &title)
                }
            }
        }
        emit(&mut buf, &title);
    }
    for passage in &mut out {
        repair_punctuation(&mut passage.text);
        repair_punctuation(&mut passage.heading);
    }
    out
}
// Preserve references to other pages when OCR inserts new passages.
pub fn remap(j: &mut Journal, old: &[Passage], new: &[Passage]) {
    let map = |i: usize| {
        let p = old[i.min(old.len() - 1)].page;
        let start = old.partition_point(|x| x.page < p);
        let next = new.partition_point(|x| x.page < p);
        (next + i.saturating_sub(start)).min(new.partition_point(|x| x.page <= p) - 1)
    };
    j.return_at = j.return_at.map(|(at, start)| (map(at), map(start)));
    j.at = map(j.at);
    j.start = map(j.start);
    j.pin = j.pin.map(map);
    let mut seen = BTreeSet::new();
    j.understood = j
        .understood
        .iter()
        .rev()
        .copied()
        .filter(|i| *i < old.len())
        .map(map)
        .filter(|&i| !new[i].printed() && seen.insert(i))
        .collect();
    j.understood.reverse();
    j.marks = j.marks.iter().copied().map(map).collect();
    j.found = j.found.iter().copied().map(map).collect();
    let mut notes = BTreeMap::<usize, String>::new();
    for (i, v) in &j.notes {
        let s = notes.entry(map(*i)).or_default();
        if !s.is_empty() {
            s.push('\n')
        }
        s.push_str(v)
    }
    j.notes = notes;
    for annotation in &mut j.annotations {
        let prior = old.get(annotation.passage);
        annotation.passage = map(annotation.passage);
        let candidate = &new[annotation.passage];
        if prior.is_some_and(|p| p.text == candidate.text) {
            continue;
        }
        // OCR can split a passage. Only follow the quote within its page.
        // Keep the original quote and note even if the text disappeared.
        let start = new.partition_point(|p| p.page < candidate.page);
        let mut matches = new
            .iter()
            .enumerate()
            .skip(start)
            .take_while(|(_, p)| p.page == candidate.page)
            .filter(|(_, p)| p.text.contains(&annotation.quote));
        if let Some((index, passage)) = matches.next()
            && matches.next().is_none()
            && let Some(range) = annotation.anchored(&passage.text)
        {
            annotation.passage = index;
            annotation.range = range;
        }
    }
}
pub(crate) fn keys(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for w in s.split(|c: char| !c.is_alphanumeric() && c != '-') {
        let t = w.to_lowercase();
        if (w.len() >= 5 || w.len() >= 2 && w.chars().all(|x| x.is_uppercase()))
            && ![
                "their", "these", "which", "would", "those", "there", "about", "other", "between",
                "where", "using", "during", "through", "could", "should", "study", "while",
                "based", "results", "under", "above", "after", "these", "below", "before",
            ]
            .contains(&t.as_str())
            && !out.contains(&t)
        {
            out.push(t)
        }
    }
    out
}
pub fn shared_idea(previous: &str, current: &str) -> Option<String> {
    let earlier = keys(previous);
    keys(current)
        .into_iter()
        .filter(|s| {
            earlier.contains(s)
                && s.chars().any(char::is_alphabetic)
                && !matches!(
                    s.as_str(),
                    "paper"
                        | "figure"
                        | "table"
                        | "section"
                        | "example"
                        | "following"
                        | "therefore"
                        | "participants"
                        | "however"
                        | "because"
                        | "another"
                        | "shown"
                        | "whereas"
                )
        })
        .max_by_key(|s| s.len())
}
pub fn links(ps: &[Passage], i: usize) -> Vec<(usize, String)> {
    let terms = keys(&ps[i].text);
    let mut best = vec![];
    for n in (0..i).rev().take(800) {
        let prev = keys(&ps[n].text);
        let shared: Vec<_> = terms.iter().filter(|x| prev.contains(x)).cloned().collect();
        if !shared.is_empty() {
            best.push((shared.len(), n, shared.join(", ")))
        }
    }
    best.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    best.into_iter().take(4).map(|(_, n, k)| (n, k)).collect()
}
pub fn challenge(ps: &[Passage], i: usize) -> Option<(String, String, String)> {
    let s = &ps[i].text;
    if ps[i].blank || s.split_whitespace().count() < 5 {
        return None;
    }
    let words = keys(s);
    let answer = words
        .iter()
        .filter(|x| x.len() < 26)
        .max_by_key(|x| x.len())?;
    let choice = (1..=ps.len().min(20))
        .flat_map(|k| keys(&ps[(i + k) % ps.len()].text))
        .find(|x| !words.contains(x) && x.len() < 24)?;
    let mut mask = String::new();
    let mut part = String::new();
    for c in s.chars().chain([' ']) {
        if c.is_alphanumeric() || c == '-' {
            part.push(c)
        } else {
            if part.to_lowercase() == *answer {
                mask.push_str("_____")
            } else {
                mask.push_str(&part)
            }
            part.clear();
            mask.push(c)
        }
    }
    Some((mask, answer.clone(), choice))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolate_formula_and_link_preserving_existing_layout() {
        let raw = [
            "x = sqrt(a + ... + b)\ncos(t) = (x . y) / z\nhttps://example.org/path\nRead on."
                .to_owned(),
        ];
        let old: Journal = serde_json::from_str("{}").unwrap();
        assert_eq!(old.layout, 0);
        assert!(parse(&raw, &old)[0].text.ends_with("..."));
        let ps = parse(
            &raw,
            &Journal {
                layout: 1,
                ..Default::default()
            },
        );
        assert_eq!(
            ps.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(),
            raw[0].lines().collect::<Vec<_>>()
        );
    }
    #[test]
    fn publication_metadata_does_not_replace_section_titles() {
        let doi = "Digital Object Identifier: xx.xxxx/TVCG.201x.xxxxxxx";
        let input = format!(
            "Abstract\nOne idea.\n{doi}\nSecond idea.\n2.1 Study design\nWe measured speed."
        );
        let ps = parse(&[input], &Journal::default());
        assert_eq!(ps[2].text, doi);
        assert_eq!(ps[3].heading, "Abstract");
        assert_eq!(ps[4].heading, "2.1 Study design");
        assert!(!outline_heading(doi));
        assert!(outline_heading("III. RESULTS"));
        assert!(!outline_heading("Figure 2. System Architecture"));
    }
    #[test]
    fn source_shortcut_marks_damaged_text_only() {
        assert!(flattened_formula("I(l) = 1 |l| ∑ci I(ci)"));
        assert!(flattened_formula("L = ∫ 1 0 |p′(t)| dt"));
        assert!(!flattened_formula(r"\(L = ∫_0^1 x\,dx\)"));
        assert!(!flattened_formula("The √ symbol denotes a root."));
        assert!(needs_original("a � b"));
        assert!(needs_original("x\u{e064}"));
        assert!(needs_original("n \u{1} 3"));
        assert!(!needs_original("β ± σ\nΔv ≤ 3"));
    }

    #[test]
    fn pdf_punctuation_preserves_statistics_and_real_letters() {
        let input = "Most researchÐincluding studies [12±14]Ðfocuses on adaptation. Mean 146.13±17.64, [5±2], ±3. Ðorđe, 1ª and 2º. ªStudy title,º in Proc.";
        let ps = parse(&[input.into()], &Journal::default());
        assert_eq!(
            ps[0].text,
            "Most research—including studies [12–14]—focuses on adaptation."
        );
        assert_eq!(ps[1].text, "Mean 146.13±17.64, [5±2], ±3.");
        assert_eq!(ps[2].text, "Ðorđe, 1ª and 2º.");
        assert_eq!(ps[3].text, "“Study title,” in Proc.");
    }
    #[test]
    fn reading_blocks() {
        for label in ["Abstract.", "Abstract\n", "Abstract—", "Abstract�"] {
            let ps = parse(
                &[format!(
                    "Title\n{label} This is a sen\u{2}tence. Another one."
                )],
                &Journal::default(),
            );
            let start = abstract_start(&ps).unwrap();
            assert_eq!(ps[start].text, "This is a sentence.");
            assert_eq!(ps[start].heading, "Abstract");
        }
        let mut j = Journal {
            at: 6,
            start: 4,
            ..Default::default()
        };
        assert_eq!(j.block_start(3), 4);
        assert_eq!(j.block_start(1), 6);
        assert_eq!(j.block_start(0), 4);
        j.at = 3;
        assert_eq!(j.block_start(3), 3);
        j.at = 7;
        assert_eq!(j.block_start(3), 7);
        assert_eq!(j.block_start(5), 4);
        let s = "If this is a very long clause, the reader can pause and review the full sentence.";
        assert!(phrases(s).len() > 1);
        assert_eq!(phrases(s).join(" "), s);
    }
    #[test]
    fn preserve() {
        let t = "Abstract\nDr. Ray compared 7.5% with 8%. What happened?\nSame trend.";
        let v = parse(&[t.into(), "".into()], &Journal::default());
        assert_eq!(v.len(), 5);
        assert!(v[4].blank);
        assert_eq!(
            v[..4]
                .iter()
                .flat_map(|p| p.text.split_whitespace())
                .collect::<Vec<_>>(),
            t.split_whitespace().collect::<Vec<_>>()
        );
    }
    #[test]
    fn evidence() {
        let ps = parse(
            &["The experiment used dance movements. Which dance movements were counted?".into()],
            &Journal::default(),
        );
        assert_eq!(links(&ps, 1)[0].0, 0);
        assert!(challenge(&ps, 1).unwrap().0.contains("_____"))
    }
    #[test]
    fn annotation_offsets_survive_reopening_and_extraction_changes() {
        let mut j: Journal = serde_json::from_str(r#"{"at":1}"#).unwrap();
        assert!(j.annotations.is_empty());
        let a = Annotation {
            passage: 1,
            range: 3..5,
            quote: "β".into(),
            kind: AnnotationKind::Sticky,
            body: "Why this coefficient?".into(),
        };
        assert_eq!(a.anchored("β β"), Some(3..5));
        assert_eq!(a.anchored("new β"), Some(4..6));
        assert_eq!(a.anchored("ββ"), None);
        assert_eq!(a.anchored("missing"), None);
        j.annotations.push(a.clone());
        let mut saved: Journal = serde_json::from_str(&serde_json::to_string(&j).unwrap()).unwrap();
        assert_eq!(saved.annotations, [a]);
        let old = parse(&["β.".into(), "xx β.".into()], &saved);
        let new = parse(&["β. Added.".into(), "Intro. New β.".into()], &saved);
        remap(&mut saved, &old, &new);
        let mark = &saved.annotations[0];
        assert_eq!(mark.passage, 3);
        assert_eq!(mark.range, 4..6);
        assert_eq!(&new[mark.passage].text[mark.range.clone()], "β");
    }
    #[test]
    fn understood_marks_survive_restart_ocr_and_undo() {
        let mut j: Journal = serde_json::from_str("{}").unwrap();
        let raw = vec![
            "".into(),
            "Cadence predicts effort. Higher cadence increased effort.".into(),
        ];
        let ps = parse(&raw, &j);
        j.at = 1;
        j.toggle_understood();
        let mut j: Journal = serde_json::from_slice(&serde_json::to_vec(&j).unwrap()).unwrap();
        j.at = 2;
        assert_eq!(j.prior_idea(&ps), Some(1));
        assert_eq!(
            shared_idea(&ps[1].text, &ps[2].text).as_deref(),
            Some("cadence")
        );
        assert_eq!(
            shared_idea("Figure 1 shows practice.", "Figure 2 represents speed."),
            None
        );
        j.ocr.insert(0, "Word. Word.".into());
        let updated = parse(&raw, &j);
        remap(&mut j, &ps, &updated);
        assert_eq!(j.prior_idea(&updated), Some(2));
        j.at = 2;
        j.toggle_understood();
        assert!(j.understood.is_empty());
    }
    #[test]
    fn ocr_keeps_place() {
        let mut j = Journal::default();
        let raw = vec!["".into(), "Final page.".into()];
        let a = parse(&raw, &j);
        j.at = 1;
        j.return_at = Some((1, 0));
        j.ocr.insert(0, "Word. Word.".into());
        let b = parse(&raw, &j);
        remap(&mut j, &a, &b);
        assert_eq!(j.return_at, Some((2, 0)));
        assert_eq!(j.at, 2)
    }
}
