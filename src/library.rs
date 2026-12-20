use crate::Reader;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const PAGE: usize = 24;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Field {
    #[default]
    Number,
    Title,
    Author,
    Year,
    Venue,
    Relevance,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default)]
pub struct Sort {
    pub field: Field,
    pub ascending: bool,
}
impl Field {
    pub const ALL: [Field; 6] = [
        Self::Number,
        Self::Title,
        Self::Author,
        Self::Year,
        Self::Venue,
        Self::Relevance,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Number => "Paper number",
            Self::Title => "Title",
            Self::Author => "First author",
            Self::Year => "Publication year",
            Self::Venue => "Venue",
            Self::Relevance => "Relevance",
        }
    }
    pub fn initial(self) -> Sort {
        Sort {
            field: self,
            ascending: matches!(self, Self::Title | Self::Author | Self::Venue),
        }
    }
}

pub struct Paper {
    pub path: PathBuf,
    pub number: Option<u64>,
    pub title: String,
    pub author: Option<String>,
    pub year: Option<u64>,
    pub venue: Option<String>,
    title_key: String,
    author_key: Option<String>,
    venue_key: Option<String>,
    search: String,
}
impl Paper {
    fn new(path: PathBuf, citation: &Value) -> Self {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let rest = stem.trim_start_matches(|c: char| c.is_ascii_digit());
        let number = stem[..stem.len() - rest.len()].parse().ok();
        let plain = rest.trim_start_matches([' ', '.', '-', '_']);
        let string = |key: &str| {
            citation[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 1024)
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        };
        let title = string("title").unwrap_or_else(|| {
            if plain.is_empty() || number.is_none() {
                stem.to_string()
            } else {
                plain.to_owned()
            }
        });
        let author = string("author");
        let year = citation["year"]
            .as_u64()
            .or_else(|| string("year")?.parse().ok())
            .filter(|y| (1000..=9999).contains(y));
        let venue = string("venue");
        let title_key = title.to_lowercase();
        let search = format!(
            "{}\n{}\n{}\n{}\n{}",
            stem,
            title,
            author.as_deref().unwrap_or(""),
            year.map(|y| y.to_string()).unwrap_or_default(),
            venue.as_deref().unwrap_or("")
        )
        .to_lowercase();
        Self {
            path,
            number,
            title,
            author_key: author.as_deref().map(str::to_lowercase),
            venue_key: venue.as_deref().map(str::to_lowercase),
            author,
            year,
            venue,
            title_key,
            search,
        }
    }
    fn relevance(&self, q: &str) -> u8 {
        if self.title_key == q {
            3
        } else if self.title_key.starts_with(q) {
            2
        } else if self.title_key.contains(q) {
            1
        } else {
            0
        }
    }
}

// Paper Library keys the per-user cache by the SHA-256 prefix of Python's
// json.dumps({"root": str(root.resolve())}), including ASCII escaping.
fn cache_id(path: &str) -> String {
    use std::fmt::Write;
    let encoded = serde_json::to_string(path).unwrap();
    let mut ascii = String::new();
    for unit in encoded.encode_utf16() {
        if unit < 127 {
            ascii.push(unit as u8 as char)
        } else {
            write!(ascii, "\\u{unit:04x}").unwrap()
        }
    }
    format!("{:x}", Sha256::digest(format!("{{\"root\": {ascii}}}")))[..12].to_owned()
}
fn read_index(path: &Path, wrapped: bool) -> Option<Value> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    if !path.is_file()
        || fs::File::open(path)
            .ok()?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .ok()? as u64
            > LIMIT
    {
        return None;
    }
    let mut data: Value =
        serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)).ok()?;
    if wrapped {
        data = data.get_mut("papers")?.take();
    }
    data.is_object().then_some(data)
}
fn citations(dir: &Path) -> Value {
    let shared = dir.join("_kb_build/paper_library");
    let local = directories::BaseDirs::new().and_then(|base| {
        let resolved = dir.canonicalize().ok()?;
        let name = resolved.to_str()?;
        let id = cache_id(name.strip_prefix(r"\\?\").unwrap_or(name));
        read_index(
            &base
                .data_local_dir()
                .join("Paper Library Preview")
                .join(id)
                .join("index/citations.json"),
            true,
        )
    });
    let mut merged = serde_json::json!({});
    for source in [
        read_index(&shared.join("verified-citations.json"), false),
        read_index(&shared.join("index/citations.json"), true),
        local,
    ]
    .into_iter()
    .flatten()
    {
        if let Value::Object(records) = source {
            for (name, record) in records {
                if let Value::Object(fields) = record {
                    for (key, field) in fields {
                        if matches!(key.as_str(), "title" | "author" | "year" | "venue")
                            && (field.is_number()
                                || field.as_str().is_some_and(|s| !s.trim().is_empty()))
                        {
                            merged[&name][&key] = field;
                        }
                    }
                }
            }
        }
    }
    merged
}
pub fn papers(dir: &Path) -> std::io::Result<Vec<Paper>> {
    let entries = fs::read_dir(dir)?;
    let citations = citations(dir);
    Ok(entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) && p.is_file())
        .map(|p| {
            let record = &citations[p.file_name().unwrap_or_default().to_string_lossy().as_ref()];
            Paper::new(p, record)
        })
        .collect())
}

pub fn available(field: Field, papers: &[Paper], searching: bool) -> bool {
    match field {
        Field::Number | Field::Title => true,
        Field::Author => papers.iter().any(|p| p.author.is_some()),
        Field::Venue => papers.iter().any(|p| p.venue.is_some()),
        Field::Year => papers.iter().any(|p| p.year.is_some()),
        Field::Relevance => searching,
    }
}

fn compare<T: Ord>(a: Option<T>, b: Option<T>, ascending: bool) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            if ascending {
                a.cmp(&b)
            } else {
                b.cmp(&a)
            }
        }
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        _ => Ordering::Equal,
    }
}
fn results<'a>(papers: &'a [Paper], query: &str, sort: Sort) -> Vec<&'a Paper> {
    let q = query.trim().to_lowercase();
    let mut rows: Vec<_> = papers
        .iter()
        .filter(|p| q.split_whitespace().all(|term| p.search.contains(term)))
        .collect();
    let asc = sort.ascending;
    rows.sort_by(|a, b| {
        match sort.field {
            Field::Number => compare(a.number, b.number, asc),
            Field::Title => compare(Some(&a.title_key), Some(&b.title_key), asc),
            Field::Year => compare(a.year, b.year, asc),
            Field::Author => compare(a.author_key.as_ref(), b.author_key.as_ref(), asc),
            Field::Venue => compare(a.venue_key.as_ref(), b.venue_key.as_ref(), asc),
            Field::Relevance => b.relevance(&q).cmp(&a.relevance(&q)),
        }
        .then_with(|| compare(a.number, b.number, true))
        .then_with(|| a.title_key.cmp(&b.title_key))
        .then_with(|| a.path.cmp(&b.path))
    });
    rows
}

impl Reader {
    pub fn library_sort(&self) -> Sort {
        let searching = !self.edit.trim().is_empty();
        let sort = if searching {
            self.s.search_sort
        } else {
            self.s.library_sort
        };
        if available(sort.field, &self.papers, searching) {
            sort
        } else {
            Sort::default()
        }
    }
    pub fn library_results(&self) -> Vec<&Paper> {
        results(&self.papers, &self.edit, self.library_sort())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paging_and_metadata_order() {
        let mut rows: Vec<_> = (1..=302)
            .map(|n| Paper::new(format!("{n}. Study.pdf").into(), &Value::Null))
            .collect();
        let sorted = results(&rows, "", Sort::default());
        assert_eq!(sorted.chunks(PAGE).len(), 13);
        assert_eq!(sorted[PAGE].number, Some(278));
        assert_eq!(sorted.chunks(PAGE).last().unwrap().len(), 14);
        rows.truncate(1);
        rows.push(Paper::new(
            "10. Zoo.pdf".into(),
            &json!({"author":"Zee","year":2019,"venue":"ICEC"}),
        ));
        rows.push(Paper::new(
            "2. Test.pdf".into(),
            &json!({"author":"Able","year":2022,"venue":"CHI","title":"Zoo"}),
        ));
        for field in [Field::Author, Field::Year, Field::Venue] {
            for ascending in [false, true] {
                let sorted = results(&rows, "", Sort { field, ascending });
                assert_eq!(sorted[2].number, Some(1));
                let first = if ascending == (field == Field::Year) {
                    10
                } else {
                    2
                };
                assert_eq!(sorted[0].number, Some(first));
            }
        }
        assert_eq!(
            results(&rows, " able  2022 ", Field::Relevance.initial())[0].number,
            Some(2)
        );
        assert!(results(&rows, "absent", Sort::default()).is_empty());
    }

    #[test]
    fn citation_fallback_and_relevance() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("_kb_build/paper_library");
        fs::create_dir_all(dir.join("index")).unwrap();
        fs::write(root.join("1. Old.PDF"), b"").unwrap();
        fs::write(root.join("2. Measurement study.pdf"), b"").unwrap();
        fs::write(
            dir.join("verified-citations.json"),
            r#"{"1. Old.PDF":{"author":"J. Smith","title":"Study"}}"#,
        )
        .unwrap();
        fs::write(
            dir.join("index/citations.json"),
            r#"{"papers":{"1. Old.PDF":{"year":2022}}}"#,
        )
        .unwrap();
        let rows = papers(root).unwrap();
        let found = results(&rows, "study", Field::Relevance.initial());
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].year, Some(2022));
        assert_eq!(found[0].author.as_deref(), Some("J. Smith"));
        fs::write(dir.join("index/citations.json"), b"malformed").unwrap();
        assert_eq!(papers(root).unwrap().len(), 2);
    }
}
