//! One snapshot per device. The bridge only reads the PC snapshot and writes
//! the phone snapshot. Both are keyed by the PDF bytes, never a client path.
use crate::{Panel, Reader, book::Book, model::*, system};
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn dir() -> PathBuf {
    system::home().join("sync")
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
struct Place {
    at: u64,
    page: usize,
    pos: usize,
    text: String,
}
impl Place {
    fn capture(ps: &[Passage], i: usize, at: u64) -> Self {
        let p = &ps[i];
        Self {
            at,
            page: p.page,
            pos: i - ps.partition_point(|q| q.page < p.page),
            text: p.text.clone(),
        }
    }
    fn locate(&self, ps: &[Passage], quote: &str) -> Option<usize> {
        let first = ps.partition_point(|p| p.page < self.page);
        let end = ps.partition_point(|p| p.page <= self.page);
        if first == end {
            return None;
        }
        let target = first + self.pos.min(end - first - 1);
        // Windows and Android use different PDF extractors and passage boundaries.
        let candidates = first..end;
        for needle in [self.text.as_str(), quote] {
            if needle.is_empty() {
                continue;
            }
            if let Some(i) = candidates
                .clone()
                .filter(|&i| ps[i].text.contains(needle))
                .min_by_key(|i| i.abs_diff(target))
            {
                return Some(i);
            }
        }
        if !self.text.is_empty() {
            let words = keys(&self.text);
            if let Some((score, i)) = candidates
                .map(|i| {
                    (
                        keys(&ps[i].text)
                            .iter()
                            .filter(|s| words.contains(*s))
                            .count(),
                        i,
                    )
                })
                .max_by_key(|(n, i)| (*n, std::cmp::Reverse(i.abs_diff(target))))
                && score >= 2
            {
                return Some(i);
            }
        }
        Some(target)
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Mark {
    #[serde(flatten)]
    place: Place,
    kind: String,
    start: usize,
    quote: String,
    body: String,
    deleted: bool,
}
#[derive(Default, Serialize, Deserialize)]
struct State {
    key: String,
    name: String,
    progress: Place,
    marks: BTreeMap<String, Mark>,
}

#[derive(PartialEq, Eq, Clone)]
enum Local {
    Idea(usize),
    Bookmark(usize),
    Note(usize, String),
    Selection(Annotation),
}
impl Local {
    fn all(j: &Journal) -> Vec<Self> {
        j.understood
            .iter()
            .copied()
            .map(Self::Idea)
            .chain(j.marks.iter().copied().map(Self::Bookmark))
            .chain(j.notes.iter().map(|(&i, s)| Self::Note(i, s.clone())))
            .chain(j.annotations.iter().cloned().map(Self::Selection))
            .collect()
    }
    fn capture(&self, ps: &[Passage], at: u64) -> Option<Mark> {
        let (i, kind, body) = match self {
            Self::Idea(i) => (*i, "idea", String::new()),
            Self::Bookmark(i) => (*i, "bookmark", String::new()),
            Self::Note(i, s) => (*i, "note", s.clone()),
            Self::Selection(a) => (
                a.passage,
                match a.kind {
                    AnnotationKind::Sticky => "sticky",
                    AnnotationKind::Comment => "comment",
                    AnnotationKind::Highlight => "highlight",
                    AnnotationKind::Bookmark => "bookmark",
                },
                a.body.clone(),
            ),
        };
        let p = ps.get(i)?;
        let (start, quote) = if let Self::Selection(a) = self {
            let start = a
                .anchored(&p.text)
                .map_or(0, |r| p.text[..r.start].encode_utf16().count());
            (start, a.quote.clone())
        } else {
            (0, p.text.clone())
        };
        Some(Mark {
            place: Place::capture(ps, i, at),
            kind: kind.into(),
            start,
            quote,
            body,
            deleted: false,
        })
    }
    fn same_anchor(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Note(i, _), Self::Note(j, _)) => i == j,
            (Self::Selection(a), Self::Selection(b)) => {
                a.passage == b.passage
                    && a.kind == b.kind
                    && a.quote == b.quote
                    && a.range == b.range
            }
            _ => self == other,
        }
    }
}
impl Mark {
    fn local(&self, ps: &[Passage]) -> Option<Local> {
        let i = self.place.locate(ps, &self.quote)?;
        let text = &ps[i].text;
        let kind = match self.kind.as_str() {
            "idea" => return Some(Local::Idea(i)),
            "note" => return Some(Local::Note(i, self.body.clone())),
            "bookmark" if self.quote == self.place.text && self.start == 0 => {
                return Some(Local::Bookmark(i));
            }
            "bookmark" => AnnotationKind::Bookmark,
            "comment" => AnnotationKind::Comment,
            "sticky" => AnnotationKind::Sticky,
            "highlight" => AnnotationKind::Highlight,
            _ => return None,
        };
        let start = self
            .place
            .text
            .encode_utf16()
            .take(self.start)
            .collect::<Vec<_>>();
        let offset = String::from_utf16_lossy(&start).len();
        let base = if self.place.text.is_empty() {
            0
        } else {
            text.find(&self.place.text).unwrap_or(0)
        };
        let byte = base + offset;
        let mut a = Annotation {
            passage: i,
            range: byte..byte + self.quote.len(),
            quote: self.quote.clone(),
            kind,
            body: self.body.clone(),
        };
        a.range = a.anchored(text).unwrap_or(0..0);
        Some(Local::Selection(a))
    }
}

#[derive(Default)]
pub(crate) struct Replica {
    folder: PathBuf,
    pub error: Option<String>,
    state: State,
    last: usize,
    stamp: Option<SystemTime>,
    pub jump: Option<usize>,
}
impl Replica {
    pub fn new(bytes: &[u8]) -> Self {
        let key = URL_SAFE_NO_PAD.encode(Sha256::digest(bytes));
        Self {
            folder: dir(),
            state: State {
                key,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    // Match existing records before creating IDs. Changes to a note retain its
    // identity. Absence becomes a tombstone so an offline peer cannot revive it.
    fn collect(&mut self, ps: &[Passage], j: &Journal, now: u64) -> bool {
        let mut local = Local::all(j);
        let mut changed = false;
        for mark in self.state.marks.values_mut().filter(|m| !m.deleted) {
            let Some(old) = mark.local(ps) else { continue };
            let found = local
                .iter()
                .position(|m| m == &old)
                .or_else(|| local.iter().position(|m| m.same_anchor(&old)));
            let at = now.max(mark.place.at.saturating_add(1));
            if let Some(index) = found {
                let item = local.remove(index);
                if item != old
                    && let Some(new) = item.capture(ps, at)
                {
                    *mark = new;
                    changed = true;
                }
            } else {
                mark.deleted = true;
                mark.place.at = at;
                changed = true;
            }
        }
        for item in local {
            if let Some(mark) = item.capture(ps, now) {
                // Include the local sequence so re-adding a removed note cannot
                // collide with its tombstone, even within one millisecond.
                let mut n = self.state.marks.len();
                while self.state.marks.contains_key(&format!("pc-{now}-{n}")) {
                    n += 1;
                }
                let id = format!("pc-{now}-{n}");
                self.state.marks.insert(id, mark);
                changed = true;
            }
        }
        changed
    }
    fn receive(&mut self, remote: State, ps: &[Passage], j: &mut Journal) -> bool {
        if self.state.key != remote.key {
            return false;
        }
        let mut changed = false;
        if remote.progress.at > self.state.progress.at {
            self.state.progress = remote.progress;
            changed = true;
        }
        let mut update = false;
        for (id, m) in remote.marks {
            if self
                .state
                .marks
                .get(&id)
                .is_none_or(|v| v.place.at < m.place.at)
            {
                self.state.marks.insert(id, m);
                update = true;
            }
        }
        if update {
            let mut marks: Vec<_> = self.state.marks.values().filter(|m| !m.deleted).collect();
            marks.sort_by_key(|m| m.place.at);
            j.marks.clear();
            j.notes.clear();
            j.annotations.clear();
            j.understood.clear();
            for mark in marks {
                match mark.local(ps) {
                    Some(Local::Selection(a)) => j.annotations.push(a),
                    Some(Local::Note(i, text)) => {
                        j.notes.insert(i, text);
                    }
                    Some(Local::Bookmark(i)) => {
                        j.marks.insert(i);
                    }
                    Some(Local::Idea(i)) => {
                        if !j.understood.contains(&i) {
                            j.understood.push(i)
                        }
                    }
                    None => {}
                }
            }
        }
        changed || update
    }
}
impl Book {
    pub(crate) fn start_sync(&mut self) {
        if !self.password.is_empty() {
            self.sync = Replica::default();
            return;
        }
        let path = self
            .sync
            .folder
            .join(format!("{}.pc.json", self.sync.state.key));
        let old: Option<State> = system::load(&path);
        if let Some(state) = old.filter(|s| s.key == self.sync.state.key) {
            self.sync.state = state;
        }
        self.sync.last = self.journal.at;
        if let Err(e) = self.sync_state(true, true) {
            // Keep local reading available even when the companion state is unavailable.
            self.sync.error = Some(e.to_string());
        }
    }
    pub(crate) fn sync_state(&mut self, opening: bool, allow_incoming: bool) -> Result<bool> {
        let sync = &mut self.sync;
        if sync.state.key.is_empty() || !self.password.is_empty() {
            return Ok(false);
        }
        let folder = sync.folder.clone();
        let phone = folder.join(format!("{}.phone.json", sync.state.key));
        let pc = folder.join(format!("{}.pc.json", sync.state.key));
        let stamp = phone.metadata().and_then(|m| m.modified()).ok();
        let now = millis(SystemTime::now());
        let mut changed = false;
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        if sync.state.name != name {
            sync.state.name = name.into_owned();
            changed = true;
        }
        let first = sync.state.progress.at == 0;
        let local_time = if first {
            self.save_path
                .metadata()
                .and_then(|m| m.modified())
                .map(millis)
                .unwrap_or(if stamp.is_some() { 1 } else { now })
        } else {
            now
        };
        if first || sync.last != self.journal.at {
            let at = local_time.max(sync.state.progress.at.saturating_add(1));
            sync.state.progress = Place::capture(&self.ps, self.journal.at, at);
            sync.last = self.journal.at;
            sync.jump = None;
            changed = true;
        }
        changed |= sync.collect(&self.ps, &self.journal, local_time);
        let mut incoming = false;
        if allow_incoming && stamp.is_some() && stamp != sync.stamp {
            let remote: State = serde_json::from_slice(&fs::read(phone)?)?;
            ensure!(sync.state.key == remote.key, "Mismatched paper");
            incoming = sync.receive(remote, &self.ps, &mut self.journal);
            sync.stamp = stamp;
            changed |= incoming;
        }
        if opening || incoming {
            let progress = &sync.state.progress;
            if let Some(i) = progress.locate(&self.ps, "")
                && i != self.journal.at
            {
                if opening {
                    self.journal.at = i;
                    self.journal.start = i;
                    self.journal.return_at = None;
                    sync.last = i;
                } else {
                    sync.jump = Some(i)
                }
            } else {
                sync.jump = None
            }
        }
        if changed || sync.error.is_some() {
            fs::create_dir_all(folder)?;
            system::store(&pc, &sync.state)?;
            sync.error = None;
        }
        Ok(incoming)
    }
}

#[derive(Deserialize)]
struct Recent {
    name: String,
    at: u64,
    page: usize,
}

impl Reader {
    pub(crate) fn poll_sync(&mut self) -> bool {
        if self.busy
            || self.phone.session.is_none()
            || self
                .sync_tick
                .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
        {
            return false;
        }
        self.sync_tick = Some(Instant::now());
        let mut changed = false;
        if let Some(session) = &self.phone.session {
            let items: Vec<Recent> = system::load(&dir().join("phone-recent.json"));
            let previous = self.s.phone_seen;
            for item in items.into_iter().rev().filter(|i| i.at > previous) {
                let name = Path::new(&item.name);
                if name.file_name() != Some(name.as_os_str())
                    || !item.name.to_ascii_lowercase().ends_with(".pdf")
                {
                    continue;
                }
                let path = session.folder.join(name);
                if !path.is_file() || path.is_symlink() {
                    continue;
                }
                self.s.phone_seen = self.s.phone_seen.max(item.at);
                if self.book.as_ref().is_none_or(|b| b.path != path) {
                    self.s.opened(&path);
                    self.s.recent_places.insert(
                        path,
                        SavedPlace {
                            page: item.page + 1,
                            pages: 0,
                            passage: 0,
                            passages: 0,
                        },
                    );
                }
                changed = true;
            }
        }
        // An open editor holds an annotation index. Apply incoming changes only
        // when reading, never while editing text, dragging, or confirming removal.
        if self.panel == Panel::Read
            && self.selected_passage().is_none()
            && let Some(b) = self.book.as_mut()
        {
            let path = dir().join(format!("{}.phone.json", b.sync.state.key));
            if let Ok(stamp) = path.metadata().and_then(|m| m.modified())
                && b.sync.stamp != Some(stamp)
            {
                changed = true;
            }
        }
        if changed {
            self.persist();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pages() -> Vec<Passage> {
        ["Opening", "🚲 flow and flow", "Last point"]
            .map(|s| Passage {
                text: s.into(),
                page: 0,
                heading: String::new(),
                blank: false,
            })
            .to_vec()
    }
    #[test]
    fn android_offsets_edits_and_tombstones_round_trip() {
        let ps = pages();
        let mut j = Journal::default();
        j.understood.push(0);
        j.notes.insert(0, "My note".into());
        let mut rep = Replica::new(b"test");
        assert!(rep.collect(&ps, &j, 9));
        let key = rep.state.key.clone();
        let wire = serde_json::json!({"key":key,"name":"test.pdf",
          "progress":{"at":10,"page":0,"pos":0,"text":"Last point"},
          "marks":{"a":{"at":11,"page":0,"pos":0,"text":"🚲 flow and flow","kind":"comment","quote":"flow","start":12,"body":"Second occurrence","deleted":false}}});
        let read = || serde_json::from_value(wire.clone()).unwrap();
        assert!(!Replica::new(b"different").receive(read(), &ps, &mut j));
        assert!(rep.receive(read(), &ps, &mut j));
        assert_eq!(rep.state.progress.locate(&ps, ""), Some(2));
        assert_eq!(j.annotations[0].range, 14..18);
        assert!(!rep.collect(&ps, &j, 12));
        j.annotations[0].body = "Changed".into();
        assert!(rep.collect(&ps, &j, 13));
        assert_eq!(rep.state.marks["a"].start, 12);
        assert_eq!(rep.state.marks["a"].body, "Changed");
        assert!(!rep.receive(read(), &ps, &mut j));
        j.annotations.clear();
        assert!(rep.collect(&ps, &j, 14));
        assert!(rep.state.marks["a"].deleted);
        assert!(!rep.receive(read(), &ps, &mut j));
        assert_eq!(j.notes[&0], "My note");
        assert_eq!(j.understood, [0]);
    }
    #[test]
    fn phone_progress_is_offered_while_reading_then_restored_on_reopen() {
        let mut b = crate::sample_reader().book.take().unwrap();
        b.ps = pages();
        let tmp = tempfile::tempdir().unwrap();
        let setup = || Replica {
            folder: tmp.path().to_owned(),
            ..Replica::new(b"sample")
        };
        b.sync = setup();
        b.start_sync();
        assert!(b.sync.error.is_none());
        let mut phone = State {
            key: b.sync.state.key.clone(),
            ..Default::default()
        };
        phone.progress = Place::capture(&b.ps, 2, b.sync.state.progress.at + 10);
        let file = tmp.path().join(format!("{}.phone.json", phone.key));
        fs::write(file, serde_json::to_vec(&phone).unwrap()).unwrap();
        assert!(b.sync_state(false, true).unwrap());
        assert_eq!(b.sync.jump, Some(2));
        assert_eq!(b.journal.at, 0);
        b.sync = setup();
        b.start_sync();
        assert_eq!(b.journal.at, 2);
        b.journal.at = 1;
        b.sync_state(false, true).unwrap();
        assert!(b.sync.state.progress.at > phone.progress.at);
        assert_eq!(b.sync.state.progress.pos, 1);
    }
}
