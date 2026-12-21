#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod book;
mod diagrams;
mod explain;
mod export;
mod field;
mod history;
mod icons;
mod library;
mod math_view;
mod model;
mod pdf;
mod phone;
mod paper_sync;
mod providers;
mod selection;
mod system;
mod tutor;
mod view;
mod vision;
#[cfg(windows)]
mod windows_icon;

use book::Book;
use model::*;
use rune::{AppSpec, Key, KeyEvent, Tx};
use std::{cell::Cell, path::PathBuf, process::Child, time::Duration};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    More,
    Explain,
    Providers,
    Models,
    Read,
    Library,
    Recall,
    Split,
    Settings,
    Contents,
    Map,
    Find,
    Note,
    Notes,
    Help,
    Recap,
    Source,
    Challenge,
    Password,
    Pace,
    Export,
    Recent,
}
#[derive(Clone)]
enum Action {
    Annotate(view::MarkAction),
    Tutor(tutor::Command),
    ResumeOrigin,
    Home,
    Browse(usize),
    SortLibrary(library::Sort),
    Folder,
    Phone(phone::Control),
    Library,
    Restart,
    Continue,
    Open,
    File(PathBuf),
    Show(Panel),
    Next(i32),
    Jump(usize),
    Return,
    Page(i32),
    Bookmark,
    GotIt,
    Pin,
    Go,
    Zoom(i32),
    Set(&'static str, i32),
    TogglePrev,
    Speak,
    Play,
    Answer(bool),
    Reveal,
    Section(&'static str),
    Export,
    Ocr(bool),
    UndoOcr,
    Forget,
    RemoveRecent(PathBuf),
    UndoRecent,
    SavePlace,
    Reset,
}
enum Work {
    Open(Book),
    Preview(PathBuf, u32, u32),
    Ocr(Vec<(usize, String)>),
    Export,
}
struct Reader {
    phone: phone::Phone,
    sync_tick: Option<std::time::Instant>,
    pending_remove: Option<usize>,
    annotation_draft: Option<(Option<usize>, Annotation)>,
    pub passage_selection: selection::PassageSelection,
    pub diagram_cache: view::DiagramCache,
    tutor: explain::Session,
    tutor_origin: Panel,
    recall_draft: String,
    work: Option<async_channel::Receiver<anyhow::Result<Work>>>,
    tutor_pending: Option<tutor::Pending>,
    started: bool,
    #[cfg(windows)]
    window_icon: windows_icon::WindowIcon,
    offset: usize,
    papers: Vec<library::Paper>,
    removed: Option<history::Removed>,
    book: Option<Book>,
    s: Settings,
    panel: Panel,
    edit: String,
    field: field::Selection,
    status: String,
    busy: bool,
    pending: Option<PathBuf>,
    preview: Option<(PathBuf, u32, u32)>,
    zoom: i32,
    return_at: Option<(usize, usize)>,
    visible: bool,
    section: Option<&'static str>,
    deadline: Option<std::time::Instant>,
    word: usize,
    running: bool,
    speech: Option<Child>,
    serial: Cell<usize>,
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.stop()
    }
}
use view::recall_group;

#[test]
fn front_matter_is_readable_but_does_not_count_toward_recall() {
    let ps: Vec<_> = [
        "Title", "Authors", "Abstract", "First.", "Second.", "Third.",
    ]
    .into_iter()
    .map(|s| Passage {
        text: s.into(),
        heading: String::new(),
        page: 0,
        blank: false,
    })
    .collect();
    let mut j = Journal::default();
    for i in 0..3 {
        j.at = i;
        assert_eq!(recall_group(&ps, &j, 1), None);
        assert_eq!(recall_group(&ps, &j, 3), None);
    }
    j.start = 2;
    j.at = 3;
    assert_eq!(recall_group(&ps, &j, 3), Some((vec![3], 3)));
    assert_eq!(recall_group(&ps, &j, 0), None);
    j.start = 3;
    j.at = 5;
    assert_eq!(recall_group(&ps, &j, 3), Some((vec![3, 4, 5], 3)));
    assert_eq!(
        recall_group(&ps[..2], &Journal::default(), 3),
        Some((vec![0], 2))
    );
}

impl Reader {
    fn new() -> Self {
        let mut s: Settings = system::load(&system::home().join("preferences.json"));
        s.explainer.normalize();
        s.font %= FONTS.len();
        if s.theme >= PALETTES.len() {
            s.theme = DEFAULT_THEME;
        }
        s.mode %= 4;
        s.size = s.size.clamp(16, 44);
        s.space = s.space.clamp(14, 24);
        s.goal = s.goal.clamp(1, 20);
        if !matches!(s.interval, 0 | 1 | 3 | 5) {
            s.interval = 0;
        }
        s.wpm = s.wpm.clamp(50, 500);
        s.width = s.width.clamp(460, 1050);
        Self {
            phone: Default::default(),
            sync_tick: None,
            pending_remove: None,
            annotation_draft: None,
            passage_selection: Default::default(),
            diagram_cache: Default::default(),
            tutor: Default::default(),
            tutor_origin: Panel::Read,
            recall_draft: String::new(),
            work: None,
            tutor_pending: None,
            started: false,
            #[cfg(windows)]
            window_icon: Default::default(),
            offset: 0,
            papers: vec![],
            removed: None,
            book: None,
            s,
            panel: Panel::Read,
            edit: String::new(),
            field: Default::default(),
            status: String::new(),
            busy: false,
            pending: None,
            preview: None,
            zoom: 800,
            return_at: None,
            visible: false,
            section: None,
            deadline: None,
            word: 0,
            running: false,
            speech: None,
            serial: Cell::new(0),
        }
    }
    fn stop(&mut self) {
        self.deadline = None;
        self.running = false;
        if let Some(mut child) = self.speech.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    fn persist(&mut self) -> bool {
        if let Some(b) = self.book.as_mut() {
            let allow_incoming = self.panel == Panel::Read && self.passage_selection.range.is_empty();
            if let Err(e) = b.sync_state(false, allow_incoming) {
                b.sync.error = Some(e.to_string());
                self.status = "Paper sync unavailable. Your reading place is saved locally.".into();
            }
        }
        let doc = self
            .book
            .as_mut()
            .map(|b| b.save_place(&mut self.s, self.zoom, self.return_at));
        let prefs = system::store(&system::home().join("preferences.json"), &self.s);
        if matches!(doc, Some(Err(_))) {
            self.status = "Unable to save progress. Check your local app data folder.".into();
            false
        } else if prefs.is_err() {
            self.status = "Could not save recent papers or preferences.".into();
            false
        } else {
            true
        }
    }
    fn task(
        &mut self,
        cx: &mut Tx,
        msg: &str,
        job: impl FnOnce() -> anyhow::Result<Work> + Send + 'static,
    ) {
        self.busy = true;
        self.status = msg.into();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(job());
        });
        self.work = Some(rx);
        cx.wake_after(Duration::from_millis(16));
    }
    fn poll(&mut self, _dt: f64, cx: &mut Tx) -> bool {
        #[cfg(windows)]
        self.window_icon.sync(self.s.theme);
        let mut changed = false;
        if !self.started {
            self.started = true;
            if let Some(path) = std::env::args_os()
                .nth(1)
                .map(PathBuf::from)
                .filter(|p| !p.to_string_lossy().starts_with("--"))
            {
                if path.is_dir() {
                    self.library(path, cx);
                    self.persist();
                } else {
                    self.open(path, String::new(), cx);
                }
                self.sync_field(cx);
                changed = true;
            }
        }
        changed |= self.phone.poll(cx);
        changed |= self.poll_sync();
        #[cfg(windows)]
        {
            let active = self.phone.session.as_ref().is_some_and(|s| !s.stopping);
            self.window_icon.sync_sharing(active);
            if windows_icon::sharing_tray::take_closed() {
                self.phone_control(phone::Control::Close, cx);
                changed = true;
            }
        }
        changed |= self.poll_work(cx);
        changed |= self.poll_clock(cx);
        changed |= self.poll_tutor(cx);
        changed |= self.prepare_diagram(cx);
        changed
    }
    fn poll_work(&mut self, cx: &mut Tx) -> bool {
        let Some(rx) = &self.work else { return false };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(async_channel::TryRecvError::Closed) => {
                Err(anyhow::anyhow!("Background operation stopped."))
            }
            Err(async_channel::TryRecvError::Empty) => {
                cx.wake_after(Duration::from_millis(16));
                return false;
            }
        };
        self.work = None;
        let r = self;
        r.busy = false;
        r.status.clear();
        match result {
            Ok(Work::Open(mut b)) => {
                r.passage_selection = Default::default();
                if r.s.mode == 3 && !b.save_path.exists() {
                    b.journal.at = abstract_start(&b.ps).unwrap_or(0);
                    b.journal.start = b.journal.at;
                }
                b.start_sync();
                r.s.opened(&b.path);
                r.removed = None;
                let missing = b.ps.iter().filter(|p| p.blank).count();
                if missing > 0 && !b.current().blank {
                    r.status = format!("{missing} page(s) without text. Use More → Source for OCR.")
                }
                (r.zoom, r.return_at) = b.journal.resume_view(b.ps.len());
                r.word = 0;
                r.visible = false;
                r.recall_draft.clear();
                r.book = Some(b);
                r.panel = Panel::Read;
                r.preview = None;
                r.edit.clear();
                r.pending = None;
            }
            Ok(Work::Preview(path, w, h)) => {
                r.preview = Some((path, w, h));
                r.panel = Panel::Source;
            }
            Ok(Work::Ocr(rows)) => {
                r.passage_selection = Default::default();
                let len = rows.len();
                if let Some(b) = &mut r.book {
                    let page = b.current().page;
                    for (n, t) in rows {
                        b.update_ocr(n, Some(t));
                    }
                    b.journal.at = b.page_start(page);
                }
                r.return_at = None;
                r.panel = Panel::Read;
                r.status = format!(
                    "OCR added to {len} page(s). Check names, numbers and equations against Source."
                );
            }
            Ok(Work::Export) => {
                r.panel = Panel::Read;
                r.status = "HTML reading edition saved. Open it to read or print to PDF.".into();
            }
            Err(e) if e.to_string() == "PASSWORD" => {
                r.panel = Panel::Password;
                r.edit.clear();
                r.field = Default::default();
                r.status = "Password required or incorrect.".into();
            }
            Err(e) => {
                r.status = shorten(&format!("{e:#}"), 320);
            }
        }
        r.persist();
        r.sync_field(cx);
        true
    }
    fn library(&mut self, dir: PathBuf, cx: &mut Tx) {
        match library::papers(&dir) {
            Ok(paths) => {
                self.offset = 0;
                self.papers = paths;
                self.s.library = Some(dir);
                self.change(Panel::Library, cx);
            }
            Err(e) => {
                // A moved library must not hide its own Change folder control.
                if self.s.library.as_ref() == Some(&dir) {
                    self.papers.clear();
                    self.offset = 0;
                    self.change(Panel::Library, cx);
                }
                self.status = format!("Cannot read {}. Choose another folder. {e}", dir.display());
            }
        }
    }
    fn open(&mut self, path: PathBuf, pass: String, cx: &mut Tx) {
        if self.book.is_some() && !self.persist() {
            return;
        }
        self.tutor.reset();
        self.pending = Some(path.clone());
        self.stop();
        self.task(cx, "Preparing your paper…", move || {
            Ok(Work::Open(Book::open(path, pass)?))
        })
    }
    fn page_job(&mut self, ocr: Option<bool>, cx: &mut Tx) {
        let Some(b) = &self.book else { return };
        let (bytes, pass, dir, page) = (
            b.data.clone(),
            b.password.clone(),
            b.temp.path().to_owned(),
            b.current().page,
        );
        let pages = if ocr == Some(true) {
            b.ps.iter()
                .filter(|p| p.blank)
                .map(|p| p.page)
                .collect::<Vec<_>>()
        } else {
            vec![page]
        };
        self.task(
            cx,
            if ocr.is_none() {
                "Rendering source…"
            } else {
                "Recognizing pages locally…"
            },
            move || {
                let mut rows = vec![];
                let mut err = None;
                for n in pages {
                    let dest = dir.join(format!("page-{n}.png"));
                    let (w, h) = pdf::raster(&bytes, &pass, n, &dest)?;
                    if ocr.is_none() {
                        return Ok(Work::Preview(dest, w, h));
                    }
                    match system::ocr(&dest) {
                        Ok(t) => rows.push((n, t)),
                        Err(e) => err = Some(e),
                    }
                }
                if rows.is_empty() {
                    return Err(err.unwrap_or_else(|| anyhow::anyhow!("No pages without text.")));
                }
                Ok(Work::Ocr(rows))
            },
        );
    }
    fn change(&mut self, p: Panel, cx: &mut Tx) {
        self.annotation_draft = None;
        self.section = None;
        self.recall_draft.clear();
        self.field = Default::default();
        self.tutor.reset();
        self.stop();
        self.visible = false;
        self.word = 0;
        self.edit.clear();
        if p == Panel::Source {
            self.page_job(None, cx);
            return;
        }
        self.panel = p;
        if p == Panel::Recap && !self.s.explainer.model().is_empty() {
            self.tutor_action(tutor::Command::Send, cx);
        }
        if p == Panel::Map {
            self.offset = self
                .book
                .as_ref()
                .map_or(0, |b| b.current().page.saturating_sub(2));
        }
        if p == Panel::Note {
            if let Some(b) = &self.book {
                self.edit = b
                    .journal
                    .notes
                    .get(&b.journal.at)
                    .cloned()
                    .unwrap_or_default()
            }
        }
    }
    fn position(&mut self, n: usize, remember: bool) {
        self.passage_selection = Default::default();
        self.recall_draft.clear();
        self.edit.clear();
        self.tutor.reset();
        self.stop();
        self.word = 0;
        self.visible = false;
        if let Some(b) = &mut self.book {
            let target = n.min(b.ps.len() - 1);
            let remember = remember && target != b.journal.at;
            if remember
                && (self.return_at.is_none() || !matches!(self.panel, Panel::Contents | Panel::Map))
            {
                self.return_at = Some((b.journal.at, b.journal.start))
            }
            let start = b.journal.start;
            b.journal.at = target;
            b.journal.start = if remember {
                b.journal.at
            } else {
                start.min(b.journal.at)
            };
            if let Some((indices, _)) = recall_group(&b.ps, &b.journal, self.s.interval) {
                b.journal.start = indices[0];
            }
            self.panel = Panel::Read;
        }
    }
    fn return_to_passage(&mut self) {
        if let Some((i, start)) = self.return_at.take() {
            self.position(i, false);
            if let Some(b) = &mut self.book {
                b.journal.start = start
            }
        }
    }
    fn clock(&mut self, cx: &mut Tx) {
        let delay = Duration::from_millis(if self.running {
            60_000 / self.s.wpm
        } else {
            200
        });
        self.deadline = Some(std::time::Instant::now() + delay);
        cx.wake_after(delay);
    }
    fn poll_clock(&mut self, cx: &mut Tx) -> bool {
        let Some(deadline) = self.deadline else {
            return false;
        };
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if !remaining.is_zero() {
            cx.wake_after(remaining);
            return false;
        }
        self.deadline = None;
        if self.running {
            let count = self
                .book
                .as_ref()
                .map_or(0, |b| b.current().text.split_whitespace().count());
            if self.word + 1 >= count {
                self.running = false
            } else {
                self.word += 1;
                self.clock(cx)
            }
        } else if let Some(child) = &mut self.speech {
            match child.try_wait() {
                Ok(None) => {
                    self.clock(cx);
                    return false;
                }
                Ok(Some(s)) if s.success() => {}
                _ => self.status = "Speech unavailable. Check installed Windows voices.".into(),
            }
            self.speech = None;
        }
        true
    }
    fn reading_position(&self) -> (Panel, usize, usize) {
        (
            self.panel,
            self.book.as_ref().map_or(0, |b| b.journal.at),
            match self.panel {
                Panel::Split => self.word,
                Panel::Explain => self.tutor.shown,
                _ => 0,
            },
        )
    }
    fn action(&mut self, a: Action, cx: &mut Tx) {
        let selected = self.selected_passage().is_some();
        let before = self.reading_position();
        if !matches!(&a, Action::Annotate(view::MarkAction::Delete(_))) {
            self.pending_remove = None;
        }
        self.apply_action(a, cx);
        self.transition_reading(before, cx);
        if selected && self.selected_passage().is_none() {
            cx.clear_text_selection();
        }
        self.sync_field(cx);
    }
    fn transition_reading(&self, before: (Panel, usize, usize), cx: &mut Tx) {
        if self.panel == Panel::Read
            && before.0 != Panel::Read
            && before.1 != self.reading_position().1
        {
            cx.scroll_to_instant(self.scroll_key(), 0., 0.);
        }
        if before != self.reading_position() && before.0 == self.panel {
            match self.panel {
                Panel::Read | Panel::Split | Panel::Explain => {
                    cx.scroll_to_instant(self.scroll_key(), 0., 0.);
                    cx.animated();
                }
                _ => {}
            }
        }
    }
    fn apply_action(&mut self, a: Action, cx: &mut Tx) {
        use Action::*;
        if self.busy {
            return;
        }
        self.status.clear();
        // Never use the missing-text placeholder as a passage for a model or speech.
        let a = if self.book.as_ref().is_some_and(|b| b.current().printed())
            && matches!(
                &a,
                Tutor(crate::tutor::Command::Open | crate::tutor::Command::Check)
                    | Show(Panel::Help | Panel::Pace | Panel::Split | Panel::Challenge)
                    | Speak
            ) {
            Show(Panel::Source)
        } else {
            a
        };
        match a {
            Annotate(command) => self.annotate(command, cx),
            Go if self.panel == Panel::Note && self.annotation_draft.is_some() => self.save_annotation(cx),
            Tutor(cmd) => {
                if matches!(
                    &cmd,
                    tutor::Command::Open
                        | tutor::Command::Check
                        | tutor::Command::Diagram
                        | tutor::Command::Selection
                ) && matches!(
                    self.panel,
                    Panel::Read | Panel::More | Panel::Help | Panel::Recall | Panel::Split
                ) {
                    self.tutor_origin = self.panel;
                    if self.panel == Panel::Recall {
                        // Keep the private draft out of all tutor inputs.
                        self.recall_draft = std::mem::take(&mut self.edit);
                    }
                }
                let drafting = self.panel == Panel::Explain && self.tutor.editing_selection();
                if drafting {
                    self.tutor.question.clone_from(&self.edit);
                }
                let old_editor = (self.panel, self.tutor.field);
                self.tutor_action(cmd, cx);
                if self.panel == Panel::Explain && self.tutor.editing_selection() && !drafting {
                    self.edit.clone_from(&self.tutor.question);
                    self.field = Default::default();
                }
                if old_editor != (self.panel, self.tutor.field) {
                    self.field = Default::default();
                }
            }
            ResumeOrigin => {
                // Entering the tutor leaves the underlying phrase and reveal state intact.
                self.tutor.reset();
                self.edit.clear();
                self.panel = self.tutor_origin;
                self.field = Default::default();
                if self.panel == Panel::Recall {
                    self.edit = std::mem::take(&mut self.recall_draft);
                }
            }
            Home => {
                // Keep the reader available if its journal cannot be saved.
                if self.persist() {
                    self.change(Panel::Read, cx);
                    self.book = None;
                    self.pending = None;
                    self.preview = None;
                    self.return_at = None;
                    self.passage_selection = Default::default();
                    self.diagram_cache = Default::default();
                    self.offset = 0;
                }

                return;
            }
            Browse(offset) => {
                if self.panel == Panel::Library {
                    self.section = None;
                }
                self.offset = offset;
            }
            SortLibrary(sort) => {
                if self.edit.trim().is_empty() {
                    self.s.library_sort = sort;
                } else {
                    self.s.search_sort = sort;
                }
                self.section = None;
                self.offset = 0;
            }
            Library => {
                if let Some(dir) = self.s.library.clone() {
                    self.library(dir, cx)
                } else if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.library(dir, cx)
                }
            }
            Phone(control) => {
                self.phone_control(control, cx);
                return;
            }
            Folder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.library(dir, cx)
                }
            }
            Open => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF document", &["pdf"])
                    .pick_file()
                {
                    self.open(path, String::new(), cx)
                }
            }
            File(path) => self.open(path, String::new(), cx),
            Show(p) => self.change(p, cx),
            Section(key) => {
                self.section = (self.section != Some(key)).then_some(key);
            }
            Forget => {
                self.removed = None;
                self.s.forget_history();
                self.status =
                    "Recent list cleared. Your saved places and notes are still available.".into();
            }
            RemoveRecent(path) => self.removed = self.s.remove_recent(&path),
            UndoRecent => {
                if let Some(item) = self.removed.take() {
                    self.s.restore_recent(item);
                }
            }
            SavePlace => {
                if let Some(b) = &self.book {
                    self.status = format!("Place saved   ·   {}", b.place().label());
                }
            }
            Reset => reset_appearance(&mut self.s),
            Set(name, v) => match name {
                "font" => self.s.font = v as usize,
                "theme" => self.s.theme = v as usize,
                "mode" => self.s.mode = v as usize,
                "size" => self.s.size = (self.s.size + v).clamp(16, 44),
                "line" => self.s.space = (self.s.space + v).clamp(14, 24),
                "width" => self.s.width = (self.s.width + v).clamp(460, 1050),
                "goal" => self.s.goal = v as usize,
                "interval" => {
                    self.s.interval = v as usize;
                    if let Some(b) = &mut self.book {
                        b.journal.start = b.journal.at;
                    }
                }
                "speed" => self.s.speed = (self.s.speed + v).clamp(-8, 8),
                "wpm" => self.s.wpm = (self.s.wpm as i32 + v).clamp(50, 500) as u64,
                _ => {}
            },
            TogglePrev => self.s.prev = !self.s.prev,
            Go if self.panel == Panel::Password => {
                if let Some(p) = self.pending.clone() {
                    let pass = std::mem::take(&mut self.edit);
                    self.open(p, pass, cx)
                }
            }
            _ if self.book.is_none() => return,
            Restart if self.panel == Panel::Recall && self.s.interval == 0 => {
                self.change(Panel::Read, cx)
            }
            Restart => {
                let b = self.book.as_ref().unwrap();
                let start = recall_group(&b.ps, &b.journal, self.s.interval)
                    .map(|(indices, _)| indices[0])
                    .unwrap_or_else(|| b.journal.block_start(self.s.interval));
                self.position(start, false)
            }
            Continue => {
                let b = self.book.as_ref().unwrap();
                if let Some(n) = view::focus_neighbor(&b.ps, &b.journal, 1) {
                    self.position(n, false)
                } else {
                    self.change(Panel::Read, cx);
                    self.status = "End of paper".into()
                }
            }
            Next(delta) => {
                let b = self.book.as_ref().unwrap();
                let i = b.journal.at;
                let next = if self.s.mode == 3 && matches!(self.panel, Panel::Read | Panel::Recall)
                {
                    view::focus_neighbor(&b.ps, &b.journal, delta)
                } else {
                    i.checked_add_signed(delta as isize)
                        .filter(|&n| n < b.ps.len())
                };
                if delta > 0
                    && self.panel == Panel::Split
                    && self.word + 1 < phrases(&b.current().text).len()
                {
                    self.word += 1
                } else if delta < 0 && self.panel == Panel::Split && self.word > 0 {
                    self.word -= 1
                } else if self.panel == Panel::Split {
                    self.change(Panel::Read, cx)
                } else if self.panel == Panel::Recall && delta > 0 {
                    self.action(Continue, cx);
                    return;
                } else if self.s.mode == 3
                    && !b.current().printed()
                    && delta > 0
                    && self.panel == Panel::Read
                    && let Some((indices, total)) = recall_group(&b.ps, &b.journal, self.s.interval)
                    && indices.len() == total
                {
                    self.book.as_mut().unwrap().journal.start = indices[0];
                    self.change(Panel::Recall, cx)
                } else if self.panel == Panel::Read && delta > 0 && next.is_none() {
                    self.status = "End of paper".into();
                } else {
                    let reset_group = b.current().blank && delta > 0;
                    self.position(next.unwrap_or(i), false);
                    if reset_group && let Some(b) = &mut self.book {
                        b.journal.start = b.journal.at;
                    }
                }
            }
            Jump(i) => self.position(i, true),
            Return => self.return_to_passage(),
            Page(delta) => {
                let b = self.book.as_ref().unwrap();
                let n = b
                    .current()
                    .page
                    .saturating_add_signed(delta as isize)
                    .min(b.raw.len() - 1);
                if n == b.current().page {
                    return;
                }
                let dest = b.page_start(n);
                let src = self.panel == Panel::Source;
                self.position(dest, false);
                if src {
                    self.page_job(None, cx)
                }
            }
            GotIt => {
                if let Some(b) = &mut self.book && self.panel == Panel::Read && !b.current().printed() {
                    b.journal.toggle_understood();
                }
            }
            Bookmark => {
                let j = &mut self.book.as_mut().unwrap().journal;
                let i = j.at;
                if !j.marks.remove(&i) {
                    j.marks.insert(i);
                }
            }
            Pin => {
                let j = &mut self.book.as_mut().unwrap().journal;
                j.pin = if j.pin.is_some() { None } else { Some(j.at) }
            }
            Go => {
                let b = self.book.as_mut().unwrap();
                if self.panel == Panel::Note {
                    let i = b.journal.at;
                    if self.edit.trim().is_empty() {
                        self.status = if b.journal.notes.remove(&i).is_some() {
                            "Note removed."
                        } else {
                            "No note added."
                        }
                        .into();
                    } else {
                        b.journal.notes.insert(i, std::mem::take(&mut self.edit));
                        self.status = "Note saved.".into();
                    }
                    self.panel = Panel::Read;
                } else if self.panel == Panel::Find {
                    let q = self.edit.trim().to_lowercase();
                    let loc = if q.is_empty() {
                        None
                    } else if let Some(num) = q.strip_prefix('#') {
                        num.parse::<usize>()
                            .ok()
                            .filter(|n| *n > 0 && *n <= b.raw.len())
                            .map(|n| b.page_start(n - 1))
                    } else {
                        b.ps.iter().position(|p| p.text.to_lowercase().contains(&q))
                    };
                    if let Some(i) = loc {
                        self.position(i, true)
                    } else if q.is_empty() {
                        self.status = "Enter words or a page number such as #3.".into()
                    } else {
                        self.status = "No match.".into()
                    }
                }
            }
            Zoom(delta) => self.zoom = (self.zoom + delta).clamp(400, 1800),
            Ocr(all) => self.page_job(Some(all), cx),
            UndoOcr => {
                let b = self.book.as_mut().unwrap();
                let n = b.current().page;
                b.update_ocr(n, None);
                self.passage_selection = Default::default();
                self.panel = Panel::Read;
                self.return_at = None
            }
            Speak => {
                let playing = self.speech.is_some();
                self.stop();
                if !playing {
                    let b = self.book.as_ref().unwrap();
                    let text = if self.s.mode == 3 {
                        b.current().text.clone()
                    } else {
                        b.ps[b.journal.at..]
                            .iter()
                            .take_while(|p| p.page == b.current().page)
                            .map(|p| p.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    match system::speak(text, self.s.speed) {
                        Ok(child) => {
                            self.speech = Some(child);
                            self.clock(cx)
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            Play => {
                let was = self.running;
                self.stop();
                if !was {
                    if self.word + 1
                        >= self
                            .book
                            .as_ref()
                            .unwrap()
                            .current()
                            .text
                            .split_whitespace()
                            .count()
                    {
                        self.word = 0
                    }
                    self.running = true;
                    self.clock(cx)
                }
            }
            Answer(right) => {
                if right {
                    let j = &mut self.book.as_mut().unwrap().journal;
                    self.status = if j.found.insert(j.at) {
                        format!("Found!  {} clues collected.", j.found.len())
                    } else {
                        "Already collected.".into()
                    };
                    self.visible = true;
                } else {
                    self.status = "Try the other word or reveal the source sentence.".into()
                }
            }
            Reveal if matches!(self.panel, Panel::More | Panel::Settings) => {
                self.visible = !self.visible
            }
            Reveal => self.visible = true,
            Export => {
                let b = self.book.as_ref().unwrap();
                if let Some(dest) = rfd::FileDialog::new()
                    .add_filter("Reading edition", &["html"])
                    .set_file_name("Reading-edition.html")
                    .save_file()
                {
                    if dest
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("html"))
                        && dest != b.path
                    {
                        let (name, ps, s, bytes, j) = (
                            b.title.clone(),
                            b.ps.clone(),
                            self.s.clone(),
                            b.data.clone(),
                            b.journal.clone(),
                        );
                        self.task(cx, "Saving edition…", move || {
                            export::export(&dest, &name, &ps, &s, &bytes, &j)?;
                            Ok(Work::Export)
                        })
                    } else {
                        self.status = "Choose a new file ending in .html.".into()
                    }
                }
            }
        }
        self.persist();
    }
    pub(crate) fn submit_field(&mut self, cx: &mut Tx) {
        self.key(
            &KeyEvent {
                key: Key::Enter,
                mods: Default::default(),
            },
            cx,
        );
    }
    fn key(&mut self, e: &KeyEvent, cx: &mut Tx) -> bool {
        let key = match &e.key {
            Key::Command(c) => c.to_ascii_lowercase().to_string(),
            Key::Text(t) if t == " " => "space".into(),
            Key::Text(t) => t.to_ascii_lowercase(),
            other => format!("{other:?}").to_ascii_lowercase(),
        };
        if self.phone.open {
            if e.key == Key::Escape {
                self.phone_control(phone::Control::Close, cx);
            }
            return true;
        }
        if self.lightbox_key(&key, cx) || self.busy {
            return true;
        }
        if self.panel == Panel::Read && self.selection_key(e, cx) {
            return true;
        }
        if self.panel == Panel::Explain && self.tutor.editing_selection() && key != "escape" {
            if key != "enter" {
                self.field_key(e, cx);
            }
            return true;
        }
        let editing = matches!(
            self.panel,
            Panel::Find | Panel::Note | Panel::Password | Panel::Library | Panel::Models
        ) || self.tutor.field.is_some()
            || (self.panel == Panel::Recall && !self.visible);
        let a = match key.as_str() {
            "escape" if self.tutor.cancel.is_some() && self.panel != Panel::Recap => Action::Tutor(tutor::Command::Cancel),
            "escape"
                if matches!(self.panel, Panel::Providers | Panel::Models)
                    || self.tutor.field.is_some() =>
            {
                Action::Tutor(tutor::Command::Back)
            }
            "escape" if self.panel == Panel::Explain => self.explanation_back().1,
            "escape"
                if matches!(self.panel, Panel::Settings | Panel::More | Panel::Library)
                    && self.section.is_some() =>
            {
                Action::Section(self.section.unwrap())
            }
            "escape" => Action::Show(Panel::Read),
            "enter" if self.panel == Panel::Recall => Action::Reveal,
            "s" if e.mods.cmd && self.panel == Panel::Note => Action::Go,
            "s" if e.mods.cmd && !editing && self.book.is_some() => Action::SavePlace,
            "enter" if self.tutor.field.is_some() || self.panel == Panel::Models => {
                Action::Tutor(tutor::Command::Save)
            }
            "e" if matches!(self.panel, Panel::Read | Panel::Split | Panel::More) => Action::Tutor(
                if self.panel != Panel::Split
                    && self.book.as_ref().is_some_and(|b| b.diagram().is_some())
                {
                    tutor::Command::Diagram
                } else {
                    tutor::Command::Open
                },
            ),
            "m" if self.panel == Panel::Read && self.book.is_some() => Action::Show(Panel::More),
            "t" if self.panel == Panel::Read && self.book.is_some() => {
                Action::Show(Panel::Contents)
            }
            "q" if !editing
                && matches!(
                    self.panel,
                    Panel::Read | Panel::Recall | Panel::Help | Panel::More
                ) =>
            {
                Action::Tutor(tutor::Command::Check)
            }
            "right" | "enter"
                if self.panel == Panel::Explain
                    && !editing
                    && !self.tutor.options
                    && self.s.explainer.task == 0
                    && !self.tutor.answer.is_empty() =>
            {
                Action::Tutor(tutor::Command::More)
            }
            "left" if self.panel == Panel::Explain && !editing => {
                if self.s.explainer.task == 0 && self.tutor.shown > 0 && !self.tutor.options {
                    Action::Tutor(tutor::Command::Less)
                } else {
                    self.explanation_back().1
                }
            }
            "pageup" if self.panel == Panel::Library => {
                Action::Browse(self.offset.saturating_sub(library::PAGE))
            }
            "pagedown" if self.panel == Panel::Library => {
                let next = self.offset + library::PAGE;
                if next >= self.library_results().len() {
                    return true;
                }
                Action::Browse(next)
            }
            "enter" if self.panel == Panel::Library => {
                let Some(paper) = self.library_results().get(self.offset).copied() else {
                    return true;
                };
                Action::File(paper.path.clone())
            }
            "enter" if editing => Action::Go,
            _ if editing => {
                self.field_key(e, cx);
                return true;
            }
            "1" | "2" | "3"
                if self.panel == Panel::Explain
                    && !self.tutor.options
                    && self.s.explainer.task == 5
                    && explain::sections(&self.tutor.answer, 5).len() == 5 =>
            {
                Action::Tutor(tutor::Command::Pick((key.as_bytes()[0] - b'0') as usize))
            }
            _ if matches!(
                self.panel,
                Panel::Explain | Panel::Providers | Panel::Models
            ) =>
            {
                return true;
            }
            "home"
                if e.mods.cmd
                    && self.book.is_some()
                    && matches!(self.panel, Panel::Read | Panel::More) =>
            {
                Action::Home
            }
            "o" if e.mods.cmd => Action::Open,
            _ if self.book.is_none() => return false,
            _ if !reading_shortcut(self.panel, &key) => return false,
            "f" if e.mods.cmd => Action::Show(Panel::Find),
            "d" if matches!(self.panel, Panel::Read | Panel::More) => Action::Show(Panel::Split),
            "r" if matches!(self.panel, Panel::Read | Panel::Recall | Panel::More) => {
                Action::Restart
            }
            "enter"
                if self.panel == Panel::Read
                    && self.book.as_ref().is_some_and(|b| b.current().blank) =>
            {
                Action::Show(Panel::Source)
            }
            "left" if self.panel == Panel::Source => Action::Page(-1),
            "right" if self.panel == Panel::Source => Action::Page(1),
            "left" => Action::Next(-1),
            "right" => Action::Next(1),
            "pageup" => Action::Page(-1),
            "pagedown" => Action::Page(1),
            "space" if self.panel == Panel::Pace => Action::Play,
            "space" => Action::Speak,
            "b" => Action::Bookmark,
            "h" => Action::Show(Panel::Help),
            "n" => Action::Show(Panel::Note),
            _ => return false,
        };
        self.action(a, cx);
        true
    }
    fn explanation_back(&self) -> (String, Action) {
        use tutor::Command;
        if self.tutor.options {
            if let Some(section) = self.tutor.section {
                return (
                    "Back to options".into(),
                    Action::Tutor(Command::Section(section)),
                );
            }
            return ("Close options".into(), Action::Tutor(Command::Options));
        }
        if let Some(label) = self.tutor.previous_label() {
            return (format!("Back to {label}"), Action::Tutor(Command::Previous));
        }
        let label = match self.tutor_origin {
            Panel::Split => format!("Back to part {}", self.word + 1),
            Panel::More => "Back to More".into(),
            Panel::Recall => "Back to recall".into(),
            Panel::Help => "Back to recap".into(),
            _ => return ("Back to reading".into(), Action::Show(Panel::Read)),
        };
        (label, Action::ResumeOrigin)
    }
}
fn reading_shortcut(panel: Panel, key: &str) -> bool {
    match panel {
        Panel::Read => true,
        Panel::More => matches!(key, "f" | "d" | "r" | "b" | "h" | "n" | "space"),
        Panel::Source => matches!(key, "left" | "right" | "pageup" | "pagedown"),
        Panel::Map | Panel::Contents => key == "f",
        Panel::Split => matches!(key, "left" | "right" | "f"),
        Panel::Recall => matches!(key, "left" | "right" | "r"),
        Panel::Pace | Panel::Challenge => matches!(key, "left" | "right" | "space"),
        _ => false,
    }
}

#[test]
fn secondary_panels_do_not_move_or_edit_the_underlying_passage() {
    for panel in [
        Panel::Settings,
        Panel::Export,
        Panel::Notes,
        Panel::Recent,
        Panel::Map,
        Panel::Contents,
    ] {
        for key in ["left", "right", "pageup", "pagedown", "b", "h", "n"] {
            assert!(!reading_shortcut(panel, key));
        }
    }
    assert!(!reading_shortcut(Panel::More, "right"));
    assert!(reading_shortcut(Panel::More, "n"));
    assert!(reading_shortcut(Panel::Source, "pageup"));
    assert!(reading_shortcut(Panel::Read, "b"));
}

fn reset_appearance(s: &mut Settings) {
    let defaults = Settings::default();
    s.font = defaults.font;
    s.theme = defaults.theme;
    s.size = defaults.size;
    s.space = defaults.space;
    s.width = defaults.width;
}

#[test]
fn appearance_reset_preserves_reading_preferences() {
    let mut s = Settings {
        mode: 1,
        interval: 5,
        wpm: 200,
        speed: 2,
        prev: false,
        goal: 8,
        theme: 4,
        font: 2,
        size: 36,
        space: 20,
        width: 500,
        ..Default::default()
    };
    reset_appearance(&mut s);
    let d = Settings::default();
    assert_eq!(
        (s.font, s.theme, s.size, s.space, s.width),
        (d.font, d.theme, d.size, d.space, d.width)
    );
    assert_eq!(
        (s.mode, s.interval, s.wpm, s.speed, s.prev, s.goal),
        (1, 5, 200, 2, false, 8)
    );
}

fn main() {
    #[cfg(windows)]
    if std::env::args_os().len() == 1 && windows_icon::sharing_tray::restore_existing() {
        return;
    }
    rune::run(AppSpec::<Reader> {
        min_size: Some((760., 560.)),
        fonts: &[
            include_bytes!("../assets/google-sans.ttf"),
            include_bytes!("../assets/google-sans-mono.ttf"),
        ],
        families: ("Google Sans", "Google Sans Mono"),
        poll: Some(Reader::poll),
        on_key: Some(Reader::key),
        ..AppSpec::new("FolioQuest", (1100., 790.), Reader::new, Reader::view)
    });
}

#[test]
fn rune_layout_keeps_reader_and_library_inside_window() {
    use rune::{Env, Runtime};
    for (width, height) in [(760., 560.), (1100., 790.)] {
        let reader = sample_reader();
        let mut rt = Runtime::new(
            reader,
            Reader::view,
            (width, height),
            Env {
                scale: 1.5,
                system_dark: false,
            },
        );
        for theme in 0..PALETTES.len() {
            for (panel, key) in [
                (Panel::Read, "passage-text"),
                (Panel::More, "content"),
                (Panel::Library, "pair-phone"),
                (Panel::Settings, "content"),
                (Panel::Explain, "content"),
            ] {
                rt.update(|r, _| {
                    r.s.theme = theme;
                    r.panel = panel;
                });
                rt.frame(1. / 60.);
                let [x, y, w, h] = rt
                    .presented(key)
                    .unwrap_or_else(|| panic!("Missing {key} in {panel:?}"))
                    .0;
                assert!(
                    w > 0. && h > 0. && x >= -1. && x + w <= width + 1. && y >= 0. && y < height,
                    "{panel:?} {key} {theme} at {width}: {x} {y} {w} {h}"
                );
            }
        }
    }
}

#[cfg(test)]
#[test]
fn home_pairing_opens_without_starting_a_session() {
    use rune::{Env, Runtime};
    for w in [620., 760., 1100.] {
        let mut reader = sample_reader();
        reader.book = None;
        let mut rt = Runtime::new(reader, Reader::view, (w,560.), Env {scale:1.5,system_dark:false});
        rt.frame(0.);
        let ([x,y,width,h],_) = rt.presented("pair-phone").unwrap();
        assert!(x>=0. && x+width<=w+1. && y>=0. && y+h<=560.);
        rt.update(|r,tx|r.phone_control(phone::Control::Open,tx));
        rt.frame(0.1);
        assert!(rt.presented("phone-dialog").is_some());
        assert!(rt.state.phone.session.is_none());
    }
}

#[cfg(test)]
fn sample_reader() -> Reader {
    let mut reader = Reader::new();
    reader.s = Settings::default();
    let temp = tempfile::tempdir().unwrap();
    let title = "Exercise and sustained attention ".repeat(8);
    let path = temp.path().join("sample.pdf");
    std::fs::write(&path, b"").unwrap();
    reader.papers = library::papers(temp.path()).unwrap();
    reader.book = Some(Book {
        sync: Default::default(),
        title,
        path,
        diagrams: vec![],
        guides: vec![],
        data: Default::default(),
        password: String::new(),
        raw: vec![String::new()],
        ps: vec![Passage {
            text: "An exercise game adjusts the feedback as the rider changes cadence.".into(),
            heading: "Abstract".into(),
            page: 0,
            blank: false,
        }],
        journal: Default::default(),
        save_path: temp.path().join("sample.json"),
        temp,
    });

    reader
}

#[test]
fn passage_animation_respects_motion_preferences() {
    use rune::{Env, Runtime};
    for reduced in [false, true] {
        let mut reader = sample_reader();
        reader.book.as_mut().unwrap().ps.push(Passage {
            text: "A second idea. ".repeat(28),
            heading: "Abstract".into(),
            page: 0,
            blank: false,
        });
        let mut rt = Runtime::new(
            reader,
            Reader::view,
            (1100., 790.),
            Env {
                scale: 1.,
                system_dark: false,
            },
        );
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.);
        let first = rt.presented("content").unwrap().0;
        rt.update(|r, tx| {
            let before = r.reading_position();
            r.position(1, false);
            r.transition_reading(before, tx);
        });
        for _ in 0..5 {
            rt.frame(0.016);
        }
        let middle = rt.presented("passage-1").unwrap().1;
        let height = rt.presented("content").unwrap().0[3];
        for _ in 0..30 {
            rt.frame(0.016);
        }
        let last = rt.presented("content").unwrap().0;
        assert_eq!(rt.presented("passage-1").unwrap().1, 1.);
        if reduced {
            assert_eq!(middle, 1.);
        } else {
            assert!(middle > 0. && middle < 1., "opacity {middle}");
            assert!(
                first[3] < height && height < last[3],
                "height {} -> {} -> {}",
                first[3],
                height,
                last[3]
            );
        }
        // A quick reversal must settle on the most recent passage.
        for index in [0, 1, 0, 1, 0] {
            rt.update(|r, tx| {
                let before = r.reading_position();
                r.position(index, false);
                r.transition_reading(before, tx);
            });
            rt.frame(0.016);
        }
        for _ in 0..30 {
            rt.frame(0.016);
        }
        assert_eq!(rt.presented("passage-0").unwrap().1, 1.);
        assert!(rt.presented("passage-1").is_none());
        assert_eq!(rt.presented("content").unwrap().0, first);
    }
}
