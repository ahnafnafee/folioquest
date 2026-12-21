use crate::{book::Book, model::*, system};
use std::path::{Path, PathBuf};

pub(crate) struct Removed {
    index: usize,
    path: PathBuf,
    place: Option<SavedPlace>,
}

impl Settings {
    pub(crate) fn remove_recent(&mut self, path: &Path) -> Option<Removed> {
        let index = self.recent.iter().position(|p| p == path)?;
        Some(Removed {
            index,
            path: self.recent.remove(index),
            place: self.recent_places.remove(path),
        })
    }

    pub(crate) fn restore_recent(&mut self, item: Removed) {
        if let Some(place) = item.place {
            self.recent_places.insert(item.path.clone(), place);
        }
        self.recent
            .insert(item.index.min(self.recent.len()), item.path);
    }

    pub(crate) fn opened(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(10);
        self.recent_places.retain(|p, _| self.recent.contains(p));
    }

    pub(crate) fn forget_history(&mut self) {
        self.recent.clear();
        self.recent_places.clear();
    }

    fn update_place(&mut self, path: &Path, place: SavedPlace) {
        // Clearing history must stick even if the open paper keeps autosaving.
        if self.recent.iter().any(|p| p == path) {
            self.recent_places.insert(path.to_owned(), place);
        }
    }
}

impl SavedPlace {
    pub(crate) fn label(&self) -> String {
        if self.pages == 0 {
            return format!("From phone   ·   Page {}", self.page);
        }
        format!(
            "Page {} of {}   ·   Passage {} of {}",
            self.page, self.pages, self.passage, self.passages
        )
    }
}

impl Journal {
    pub(crate) fn resume_view(&self, count: usize) -> (i32, Option<(usize, usize)>) {
        let zoom = self.source_zoom.unwrap_or(800).clamp(400, 1800);
        let back = self
            .return_at
            .filter(|&(at, start)| at < count && start <= at);
        (zoom, back)
    }
}

impl Book {
    pub(crate) fn place(&self) -> SavedPlace {
        SavedPlace {
            page: self.current().page + 1,
            pages: self.raw.len(),
            passage: self.journal.at + 1,
            passages: self.ps.len(),
        }
    }

    pub(crate) fn save_place(
        &mut self,
        settings: &mut Settings,
        zoom: i32,
        return_at: Option<(usize, usize)>,
    ) -> anyhow::Result<()> {
        self.journal.source_zoom = Some(zoom);
        self.journal.return_at = return_at;
        system::store(&self.save_path, &self.journal)?;
        // Only advertise positions that reached the per-document journal.
        settings.update_place(&self.path, self.place());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(page: usize) -> SavedPlace {
        SavedPlace {
            page,
            pages: 32,
            passage: 42,
            passages: 300,
        }
    }

    #[test]
    fn remove_and_undo_retains_order_and_suppresses_autosave() {
        let mut s = Settings::default();
        let first = Path::new("first.pdf");
        let second = Path::new("second.pdf");
        s.opened(first);
        s.opened(second);
        s.update_place(second, sample(7));
        let item = s.remove_recent(second).unwrap();
        s.update_place(second, sample(8));
        assert_eq!(s.recent, [first.to_owned()]);
        assert!(!s.recent_places.contains_key(second));
        s.restore_recent(item);
        assert_eq!(s.recent, [second.to_owned(), first.to_owned()]);
        assert_eq!(s.recent_places[second], sample(7));
    }

    #[test]
    fn history_keeps_each_position_across_reordering_restart_and_clear() {
        let mut s: Settings = serde_json::from_str(r#"{"recent":["first.pdf"]}"#).unwrap();
        let first = Path::new("first.pdf");
        let second = Path::new("second.pdf");
        s.update_place(first, sample(3));
        s.opened(second);
        s.update_place(second, sample(7));
        s.opened(first);
        let mut saved: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(saved.recent, [first.to_owned(), second.to_owned()]);
        assert_eq!(saved.recent_places[first], sample(3));
        assert_eq!(saved.recent_places[second], sample(7));
        saved.forget_history();
        saved.update_place(first, sample(8));
        assert!(saved.recent.is_empty() && saved.recent_places.is_empty());
        for n in 0..12 {
            let path = std::path::PathBuf::from(format!("{n}.pdf"));
            saved.opened(&path);
            saved.update_place(&path, sample(n));
        }
        assert_eq!(saved.recent.len(), 10);
        assert_eq!(saved.recent_places.len(), 10);
        assert!(!saved.recent_places.contains_key(Path::new("1.pdf")));
    }

    #[test]
    fn journal_restores_zoom_return_target_and_legacy_progress() {
        let mut j: Journal = serde_json::from_str(r#"{"at":7,"start":5,"marks":[2]}"#).unwrap();
        assert_eq!(j.resume_view(12), (800, None));
        j.source_zoom = Some(1250);
        j.return_at = Some((11, 9));
        let saved: Journal = serde_json::from_slice(&serde_json::to_vec(&j).unwrap()).unwrap();
        assert_eq!(saved.resume_view(12), (1250, Some((11, 9))));
        assert_eq!(saved.resume_view(10), (1250, None));
        assert_eq!((saved.at, saved.start), (7, 5));
        assert!(saved.marks.contains(&2));
    }
}
