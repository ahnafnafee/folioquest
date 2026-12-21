use crate::{model::*, pdf, system};
use anyhow::{Result, ensure};
use std::{fs, path::PathBuf, sync::Arc};
pub struct Book {
    pub(crate) sync: crate::paper_sync::Replica,
    pub diagrams: Vec<crate::diagrams::Diagram>,
    pub guides: Vec<Guide>,
    pub path: PathBuf,
    pub title: String,
    pub data: Arc<Vec<u8>>,
    pub password: String,
    pub raw: Vec<String>,
    pub ps: Vec<Passage>,
    pub journal: Journal,
    pub save_path: PathBuf,
    pub temp: tempfile::TempDir,
}
#[derive(serde::Deserialize)]
pub struct Guide {
    pub starts: String,
    pub gist: String,
    pub map: String,
    pub check: String,
}
impl Book {
    pub fn open(path: PathBuf, password: String) -> Result<Self> {
        let data = Arc::new(fs::read(&path)?);
        let save_path = system::home().join(format!("{}.json", blake3::hash(&data)));
        let mut journal: Journal = system::load(&save_path);
        // Existing notes, pins and progress are indexed by the original extraction order.
        if !save_path.exists() {
            journal.layout = 1;
        }
        let mut old_pages = Vec::new();
        let migrate = save_path.exists() && !journal.rotation_corrected;
        let mut raw = pdf::extract_for_book(
            &data,
            &password,
            journal.layout >= 1,
            migrate.then_some(&mut old_pages),
        )?;
        journal.rotation_corrected = true;
        journal.path = path.clone();
        let ps = parse(&raw, &journal);
        ensure!(!ps.is_empty(), "Empty PDF");
        if !old_pages.is_empty() {
            // Reconstruct the previous indices once, without reopening the file.
            for (page, prior) in &mut old_pages {
                std::mem::swap(&mut raw[*page], prior);
            }
            let old = parse(&raw, &journal);
            for (page, fixed) in old_pages {
                raw[page] = fixed;
            }
            if !old.is_empty() {
                remap(&mut journal, &old, &ps);
            }
        }
        journal.at = journal.at.min(ps.len() - 1);
        journal.pin = journal.pin.filter(|&n| n < ps.len());
        let title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        Ok(Self {
            sync: crate::paper_sync::Replica::new(&data),
            diagrams: crate::diagrams::index(&raw, &ps, &journal),
            guides: system::load(&save_path.with_extension("guide.json")),
            path,
            title,
            data,
            password,
            raw,
            ps,
            journal,
            save_path,
            temp: tempfile::tempdir()?,
        })
    }
    pub fn current(&self) -> &Passage {
        &self.ps[self.journal.at]
    }
    pub fn guide(&self) -> Option<&Guide> {
        self.guides
            .iter()
            .find(|g| !g.starts.is_empty() && self.current().text.starts_with(&g.starts))
    }
    pub fn page_start(&self, p: usize) -> usize {
        self.ps
            .partition_point(|s| s.page < p)
            .min(self.ps.len() - 1)
    }
    pub fn update_ocr(&mut self, page: usize, text: Option<String>) {
        if let Some(text) = text {
            self.journal.ocr.insert(page, text);
        } else {
            self.journal.ocr.remove(&page);
        }
        let new = parse(&self.raw, &self.journal);
        remap(&mut self.journal, &self.ps, &new);
        self.diagrams = crate::diagrams::index(&self.raw, &new, &self.journal);
        self.ps = new;
        self.journal.at = self.page_start(page);
    }
}
