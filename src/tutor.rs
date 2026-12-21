use crate::{Panel, Reader, explain::*, providers};
use rune::Tx;
use std::time::Duration;

pub(crate) struct Pending {
    generation: u64,
    results: async_channel::Receiver<anyhow::Result<Reply>>,
}

const POLL_INTERVAL: Duration = Duration::from_millis(60);

#[derive(Clone)]
pub enum Command {
    Selection,
    SelectionScope(Option<usize>),
    Diagram,
    SendImage,
    AskQuestion,
    Original,
    Details,
    Options,
    Section(usize),
    Open,
    Check,
    Pick(usize),
    Providers,
    Select(usize),
    Models,
    Model(String),
    Refresh,
    Edit(&'static str),
    Save,
    Back,
    Scope(usize),
    Task(usize),
    Send,
    Cancel,
    More,
    Less,
    Full,
    Previous,
}
fn select_task(t: &mut Session, cfg: &mut Config, n: usize, has_guide: bool) -> bool {
    t.set_options(false);
    if n == cfg.task {
        return false;
    }
    t.remember(
        cfg,
        t.selection.is_none() && !t.diagram && cfg.task == 0 && t.fragment.is_none() && has_guide,
    );
    cfg.task = n;
    true
}

#[test]
fn options_return_to_answer_after_task_change_or_reselection() {
    for n in [0, 4, 5] {
        let mut cfg = Config::default();
        let mut t = Session {
            answer: "first|||second".into(),
            options: true,
            section: Some(0),
            shown: 1,
            ..Default::default()
        };
        let changed = select_task(&mut t, &mut cfg, n, false);
        assert_eq!(changed, n != 0);
        assert!(!t.options && t.section.is_none());
        if changed {
            t.answer = "new answer".into();
            t.previous(&mut cfg);
        }
        assert_eq!(cfg.task, 0);
        assert_eq!(t.answer, "first|||second");
        assert_eq!(t.shown, 1);
        assert!(!t.options && t.history.is_empty());
    }
}

#[test]
fn progressive_sections_keep_the_answer_and_never_push_history() {
    let mut t = Session {
        answer: "one|||two".into(),
        shown: 1,
        models: vec!["example".into()],
        ..Default::default()
    };
    t.set_options(true);
    for section in 0..4 {
        t.details = true;
        t.toggle_section(section);
        assert_eq!(t.section, Some(section));
        assert!(!t.details);
        t.toggle_section(section);
        assert!(t.options && t.section.is_none());
    }
    t.toggle_section(3);
    t.set_options(false);
    assert!(!t.options && t.section.is_none());
    assert_eq!(t.answer, "one|||two");
    assert_eq!(t.shown, 1);
    assert_eq!(t.models, ["example"]);
    assert!(t.history.is_empty());
}

// The endpoint and credentials are deliberately absent from saved preferences.
fn selected_route(cfg: &Config, routes: &[providers::Route]) -> Option<providers::Route> {
    routes
        .iter()
        .find(|route| !cfg.imported.is_empty() && route.id == cfg.imported)
        .cloned()
}

fn recap_prompt(book: &crate::book::Book) -> String {
    let at = book.journal.at;
    let earlier = book.journal.prior_idea(&book.ps).or_else(|| {
        (0..at).rev().find(|&i| {
            let p = &book.ps[i];
            !p.printed() && !p.blank && !p.text.trim().is_empty()
        })
    });
    let context = earlier
        .map(|i| {
            let p = &book.ps[i];
            format!("Page {}: {}", p.page + 1, p.text)
        })
        .unwrap_or_default();
    let p = book.current();
    format!(
        "Resume reading after a distraction. Return exactly two short sentences separated by |||, at most 36 words total. First, summarize the earlier idea in everyday words. Second, show what the current passage adds, using one concrete detail. If the topic changes, name the shift without inventing a link. If earlier text is missing, give only the current idea. Preserve uncertainty. No headings, quiz, preamble or copied sentences.\nEarlier excerpt: {context}\nCurrent excerpt on page {}: {}",
        p.page + 1,
        p.text
    )
}

impl Reader {
    pub fn tutor_action(&mut self, c: Command, tx: &mut Tx) {
        use Command::*;
        let book = self.book.as_ref();
        let selection = if matches!(c, Selection) {
            let Some(text) = self
                .selected_passage()
                .filter(|s| !s.trim().is_empty() && book.is_some_and(|b| !b.current().blank))
            else {
                return;
            };
            Some(text.to_owned())
        } else {
            None
        };
        let image_path = if matches!(c, SendImage) {
            self.diagram_path()
        } else {
            None
        };
        let cfg = &mut self.s.explainer;
        let t = &mut self.tutor;
        if t.cancel.is_some() && !matches!(c, Cancel) {
            return;
        }
        t.error.clear();
        match c {
            Original => {
                t.original = !t.original;
                return;
            }
            Details => {
                t.details = !t.details;
                return;
            }
            Options => {
                t.set_options(!t.options);
                return;
            }
            Section(n) => {
                t.toggle_section(n);
                return;
            }
            Pick(n) => {
                t.choice = Some(n);
                t.reason.clear();
                t.shown = 0;
                self.edit.clear();
                t.field = Some("reason");
                return;
            }
            Open | Check | Diagram | Selection => {
                let Some(book) = book else { return };
                let check = matches!(c, Check);
                let diagram = matches!(c, Diagram);
                if diagram && book.diagram().is_none() {
                    self.status = "No diagram detected here. Check the source page.".into();
                    return;
                }
                if self.panel == Panel::Explain {
                    if check {
                        self.tutor_action(Task(5), tx);
                        return;
                    }
                    t.remember(cfg, false);
                    t.selection = None;
                    t.selection_scope = None;
                    t.diagram = diagram;
                    t.set_options(false);
                    t.fragment = None;
                    cfg.task = 0;
                    return;
                }
                let card = book.guide().map(|g| g.check.clone());
                let fragment = (self.panel == Panel::Split).then_some(self.word);
                self.stop();
                self.tutor.reset();
                self.tutor.selection = selection;
                self.tutor.diagram = diagram;
                self.tutor.fragment = fragment;
                self.panel = Panel::Explain;
                self.edit.clear();
                self.tutor.routes = providers::routes();
                let cfg = &mut self.s.explainer;
                if check {
                    cfg.task = 5;
                    if let Some(card) = card {
                        self.tutor.answer = card;
                        self.tutor.offline = true;
                    }
                } else {
                    cfg.task = 0
                }
                cfg.route = selected_route(cfg, &self.tutor.routes);
                if let Some(r) = &cfg.route {
                    self.tutor.models = r.models.clone()
                }
                return;
            }
            Providers => {
                self.panel = Panel::Providers;
                return;
            }
            Select(n) => {
                if (n < PROVIDERS.len() && cfg.imported.is_empty() && cfg.provider == n)
                    || n.checked_sub(PROVIDERS.len())
                        .and_then(|i| t.routes.get(i))
                        .is_some_and(|r| r.id == cfg.imported)
                {
                    self.panel = Panel::Models;
                    self.edit.clear();
                    return;
                }
                t.remember(cfg, false);
                cfg.route = n
                    .checked_sub(PROVIDERS.len())
                    .and_then(|i| t.routes.get(i))
                    .cloned();
                cfg.imported = cfg.route.as_ref().map(|r| r.id.clone()).unwrap_or_default();
                cfg.provider = if cfg.route.is_some() { 0 } else { n.min(3) };
                t.models = cfg
                    .route
                    .as_ref()
                    .map(|r| r.models.clone())
                    .unwrap_or_default();
                self.panel = Panel::Models;
                self.edit.clear();
            }
            Models => {
                t.reset();
                t.routes = providers::routes();
                cfg.route = t.routes.iter().find(|r| r.id == cfg.imported).cloned();
                t.models = cfg
                    .route
                    .as_ref()
                    .map(|r| r.models.clone())
                    .unwrap_or_default();
                self.panel = Panel::Models;
                self.edit.clear();
                return;
            }
            Model(id) => {
                t.set_options(false);
                if cfg.imported.is_empty() {
                    cfg.models[cfg.provider] = id
                } else {
                    cfg.chosen.insert(cfg.imported.clone(), id);
                }
                self.change(Panel::Settings, tx);
            }
            Edit(field) => {
                t.field = Some(field);
                self.edit = match field {
                    "port" => cfg.ports[cfg.provider].to_string(),
                    "research" => cfg.research.clone(),
                    _ => t.question.clone(),
                };
                return;
            }
            AskQuestion => {
                self.tutor_action(Save, tx);
                self.tutor_action(Send, tx);
                return;
            }
            Save => {
                if t.field == Some("reason") {
                    t.reason = std::mem::take(&mut self.edit);
                    t.field = None;
                    t.shown = 1;
                    return;
                }
                if self.panel == Panel::Models && t.field.is_none() {
                    let q = self.edit.trim();
                    let id = t
                        .models
                        .iter()
                        .find(|m| m.eq_ignore_ascii_case(q))
                        .or_else(|| {
                            t.models
                                .iter()
                                .find(|m| m.to_lowercase().contains(&q.to_lowercase()))
                        })
                        .cloned()
                        .unwrap_or_else(|| q.into());
                    if !id.is_empty() {
                        self.tutor_action(Model(id), tx)
                    }
                    return;
                }
                match t.field {
                    Some("port") => {
                        if let Ok(n @ 1..) = self.edit.trim().parse::<u16>() {
                            t.remember(cfg, false);
                            cfg.ports[cfg.provider] = n;
                            t.models.clear();
                            cfg.models[cfg.provider].clear()
                        } else {
                            t.error = "Use a port from 1 to 65535.".into();
                            return;
                        }
                    }
                    Some("research") => {
                        if cfg.research != self.edit.trim() {
                            t.remember(cfg, false);
                            cfg.research = self.edit.trim().to_owned()
                        }
                        t.set_options(false)
                    }
                    _ => {
                        if t.question != self.edit.trim() {
                            t.remember(cfg, false);
                            t.question = self.edit.trim().to_owned()
                        }
                        t.set_options(false)
                    }
                }
                t.field = None;
                self.edit.clear();
            }
            Back => {
                if t.field.take().is_none() {
                    self.panel = match self.panel {
                        Panel::Providers => Panel::Models,
                        Panel::Models => Panel::Settings,
                        _ => Panel::Explain,
                    };
                }
                self.edit.clear();
                return;
            }
            SelectionScope(scope) => {
                t.set_options(false);
                if t.selection.is_some() && t.selection_scope != scope {
                    t.remember(cfg, false);
                    t.selection_scope = scope;
                }
                return;
            }
            Scope(n) => {
                t.set_options(false);
                if cfg.scope == n {
                    return;
                }
                t.remember(cfg, false);
                cfg.scope = n
            }
            Task(n) => {
                let Some(book) = book else { return };
                if !select_task(t, cfg, n, book.guide().is_some()) {
                    return;
                }
                if t.selection.is_none() && !t.diagram && n == 5 && t.fragment.is_none() {
                    if let Some(g) = book.guide() {
                        t.answer = g.check.clone();
                        t.offline = true;
                    }
                }
                t.shown = 0;
                return;
            }
            Full => {
                t.set_options(false);
                t.remember(cfg, false);
                t.fragment = None
            }
            More => {
                t.advance(cfg.task);
                return;
            }
            Less => {
                t.shown = t.shown.saturating_sub(1);
                return;
            }
            Previous => {
                t.previous(cfg);
                self.edit.clear();
                return;
            }
            Cancel => {
                self.tutor_pending = None;
                t.cancel.take();
                t.generation += 1;
                return;
            }
            Refresh | Send | SendImage => {
                let with_image = matches!(c, SendImage);
                if with_image && (!t.diagram || image_path.is_none()) {
                    t.error =
                        "The diagram preview is unavailable. Reopen it or choose text only.".into();
                    return;
                }
                let prompt = if matches!(c, Send | SendImage) {
                    if cfg.model().is_empty() {
                        t.error = "Choose a model in Settings first.".into();
                        return;
                    }
                    let Some(book) = book else { return };
                    if self.panel == Panel::Recap {
                        Some(recap_prompt(book))
                    } else {
                        let input = Input::for_book(book, cfg, t);
                        if t.diagram {
                            let Some(d) = book.diagram() else {
                                t.error = "Diagram unavailable. Reopen it.".into();
                                return;
                            };
                            Some(diagram_prompt(
                                cfg,
                                &input,
                                &t.question,
                                d.page,
                                &d.label,
                                &d.caption,
                                with_image,
                            ))
                        } else {
                            Some(input.prompt(cfg, &t.question))
                        }
                    }
                } else {
                    None
                };
                if self.panel == Panel::Recap && !cfg.imported.is_empty() {
                    cfg.route = selected_route(cfg, &providers::routes());
                }
                let cfg = cfg.clone();
                t.generation += 1;
                let generation = t.generation;
                let (stop, rx) = async_channel::bounded(1);
                t.cancel = Some(stop);
                let (send, results) = async_channel::bounded(1);
                std::thread::spawn(move || {
                    let result = if let Some(path) = image_path {
                        crate::explain::run_image(cfg, prompt, rx, &path)
                    } else {
                        crate::explain::run(cfg, prompt, rx)
                    };
                    let _ = send.send_blocking(result);
                });
                self.tutor_pending = Some(Pending {
                    generation,
                    results,
                });
                tx.wake_after(POLL_INTERVAL);
            }
        }
    }

    pub(crate) fn poll_tutor(&mut self, tx: &mut Tx) -> bool {
        let Some(pending) = &self.tutor_pending else {
            return false;
        };
        let t = &mut self.tutor;
        if t.generation != pending.generation || t.cancel.is_none() {
            self.tutor_pending = None;
            return false;
        }
        let result = match pending.results.try_recv() {
            Ok(result) => result,
            Err(async_channel::TryRecvError::Empty) => {
                tx.wake_after(POLL_INTERVAL);
                return false;
            }
            Err(async_channel::TryRecvError::Closed) => {
                Err(anyhow::anyhow!("Provider worker stopped."))
            }
        };
        self.tutor_pending = None;
        t.cancel = None;
        match result {
            Ok(Reply::Models(names)) => {
                t.models.extend(names);
                t.models.sort();
                t.models.dedup();
            }
            Ok(Reply::Text(text)) => {
                // A failed or cancelled retry must leave the current step intact.
                t.remember(&self.s.explainer, false);
                t.set_options(false);
                t.answer = text;
            }
            Err(e) => t.error = e.to_string(),
        }
        // A failed selection request remounts its editor with the previous draft.
        self.sync_field(tx);
        true
    }
}

#[test]
fn model_settings_work_without_opening_a_paper() {
    use Command::*;
    use rune::{Env, Runtime};
    let mut reader = crate::sample_reader();
    reader.book = None;
    reader.panel = Panel::Settings;
    let mut rt = Runtime::new(
        reader,
        Reader::view,
        (760., 560.),
        Env {
            scale: 1.5,
            system_dark: false,
        },
    );
    rt.frame(0.);
    assert!(rt.presented("settings-models").is_some());
    rt.update(|r, tx| {
        r.tutor_action(Models, tx);
        r.sync_field(tx);
    });
    rt.frame(0.1);
    assert!(rt.presented("reader-input").is_some());
    rt.update(|r, tx| {
        r.tutor_action(Providers, tx);
        r.tutor_action(Select(1), tx);
        r.tutor_action(Model("fixture".into()), tx);
        assert!(r.panel == Panel::Settings);
        assert_eq!(r.s.explainer.model(), "fixture");
    });
}

#[test]
fn recap_keeps_the_current_reading_location() {
    use rune::{Env, Runtime};
    let mut reader = crate::sample_reader();
    let book = reader.book.as_mut().unwrap();
    book.ps.push(book.ps[0].clone());
    book.ps[1].text = "Current passage".into();
    book.journal.toggle_understood();
    book.journal.at = 1;
    let prompt = recap_prompt(book);
    assert!(prompt.contains("Current passage"));
    assert!(prompt.contains(&book.ps[0].text));
    reader.s.explainer = Config::default();
    reader.s.mode = 3;
    let mut rt = Runtime::new(
        reader,
        Reader::view,
        (760., 560.),
        Env {
            scale: 1.5,
            system_dark: false,
        },
    );
    rt.frame(0.);
    assert!(rt.presented("recap-button").is_some());
    assert!(rt.presented("got-it").is_some());
    assert!(rt.presented("idea-cue").is_some());
    rt.update(|r, tx| r.change(Panel::Recap, tx));
    rt.frame(0.1);
    assert!(rt.presented("recap-heading").is_some());
    rt.update(|r, tx| r.change(Panel::Read, tx));
    assert_eq!(rt.state.book.as_ref().unwrap().journal.at, 1);
    assert!(rt.state.tutor_pending.is_none());
}

#[test]
fn restored_model_resolves_only_the_selected_provider() {
    let mut cfg = Config::default();
    cfg.imported = "second".into();
    cfg.chosen.insert("second".into(), "demo".into());
    let mut first = providers::Route::default();
    first.id = "first".into();
    let mut second = providers::Route::default();
    second.id = cfg.imported.clone();
    second.base = "http://localhost:8000/v1".into();
    let routes = [first, second];
    cfg.route = Some(routes[0].clone());
    let mut restored: Config = serde_json::from_value(serde_json::to_value(cfg).unwrap()).unwrap();
    assert!(restored.route.is_none());
    assert!(selected_route(&restored, &routes[..1]).is_none());
    restored.route = selected_route(&restored, &routes);
    assert_eq!(restored.base(), "http://localhost:8000/v1");
    assert_eq!(restored.model(), "demo");
}

#[test]
#[ignore = "Sends two synthetic excerpts to the configured model"]
fn recap_on_cold_start() {
    use rune::{Env, Runtime};
    let mut reader = crate::sample_reader();
    let settings: crate::Settings =
        crate::system::load(&crate::system::home().join("preferences.json"));
    reader.s.explainer = settings.explainer;
    reader.s.explainer.normalize();
    assert!(reader.s.explainer.route.is_none());
    assert!(!reader.s.explainer.model().is_empty());
    let b = reader.book.as_mut().unwrap();
    b.ps.truncate(1);
    b.ps[0].text = "A cycling game tracks pedal speed.".into();
    b.ps.push(b.ps[0].clone());
    b.ps[1].text = "The game changes resistance based on pedal speed.".into();
    b.journal.at = 1;
    let mut rt = Runtime::new(
        reader,
        Reader::view,
        (760., 560.),
        Env {
            scale: 1.5,
            system_dark: false,
        },
    );
    rt.frame(0.);
    rt.update(|r, tx| r.change(Panel::Recap, tx));
    for _ in 0..1900 {
        if rt.state.tutor_pending.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        rt.update(|r, tx| {
            r.poll_tutor(tx);
        });
    }
    assert!(rt.state.tutor.error.is_empty(), "{}", rt.state.tutor.error);
    let answer = &rt.state.tutor.answer;
    assert!(answer.split("|||").filter(|s| !s.trim().is_empty()).count() == 2);
    assert_eq!(rt.state.book.as_ref().unwrap().journal.at, 1);
}
