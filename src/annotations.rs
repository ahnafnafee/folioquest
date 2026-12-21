use super::*;
use AnnotationKind::*;
use std::ops::Range;

#[derive(Clone)]
pub(crate) enum MarkAction {
    Add(AnnotationKind, Range<usize>),
    Edit(usize),
    Open(usize),
    Confirm(usize),
    Delete(usize),
}

impl Reader {
    pub(crate) fn mark_selection(&self, kind: AnnotationKind) -> Cmd {
        Cmd::Annotate(MarkAction::Add(kind, self.passage_selection.range.clone()))
    }

    pub(crate) fn annotate(&mut self, command: MarkAction, tx: &mut Tx) {
        let Some(book) = &mut self.book else { return };
        let j = &mut book.journal;
        let (index, mark) = match command {
            MarkAction::Add(kind, range) => {
                let Some(quote) = book.ps[j.at]
                    .text
                    .get(range.clone())
                    .filter(|s| !s.trim().is_empty())
                else {
                    return;
                };
                let mark = Annotation {
                    passage: j.at,
                    range,
                    quote: quote.into(),
                    kind,
                    body: String::new(),
                };
                self.passage_selection.range = 0..0;
                tx.clear_text_selection();
                if matches!(kind, Highlight | Bookmark) {
                    if !j.annotations.contains(&mark) {
                        j.annotations.push(mark);
                    }
                    self.status = format!("{} saved", kind.label());
                    return;
                }
                (None, mark)
            }
            MarkAction::Open(index) => {
                let Some(a) = j.annotations.get(index) else {
                    return;
                };
                let passage = a.passage;
                if let Some(p) = book.ps.get(passage) {
                    let anchor = a.anchored(&p.text);
                    self.position(passage, true);
                    if anchor.is_some() {
                        self.passage_selection.raw_math = true;
                    } else {
                        self.status="The original wording changed. Your quote is saved in Annotations & notes.".into();
                    }
                }
                return;
            }
            MarkAction::Confirm(index) => {
                self.pending_remove = Some(index);
                return;
            }
            MarkAction::Delete(index) => {
                if self.pending_remove.take() == Some(index) && index < j.annotations.len() {
                    j.annotations.remove(index);
                    self.status = "Annotation removed".into();
                }
                return;
            }
            MarkAction::Edit(index) => {
                let Some(a) = j.annotations.get(index) else {
                    return;
                };
                (Some(index), a.clone())
            }
        };
        self.change(Panel::Note, tx);
        self.edit = mark.body.clone();
        self.annotation_draft = Some((index, mark));
    }

    pub(crate) fn save_annotation(&mut self, tx: &mut Tx) {
        if self.edit.trim().is_empty() {
            self.status = "Write a few words or choose Cancel.".into();
            return;
        }
        let Some((index, mut a)) = self.annotation_draft.take() else {
            return;
        };
        let Some(book) = self.book.as_mut() else {
            return;
        };
        a.body = self.edit.trim().into();
        let label = a.kind.label();
        if let Some(i) = index {
            let Some(existing) = book.journal.annotations.get_mut(i) else {
                return;
            };
            *existing = a;
        } else {
            book.journal.annotations.push(a);
        }
        self.change(
            if index.is_some() {
                Panel::Notes
            } else {
                Panel::Read
            },
            tx,
        );
        self.status = format!("{label} saved");
    }

    pub(super) fn annotation_tools(&self, cx: &Cx<Self>, explain: El) -> El {
        let mut bar = row().w_full().justify_center().key("selection-tools");
        for kind in [Highlight, Bookmark, Comment, Sticky] {
            bar = bar.child(self.btn(
                cx,
                kind.label(),
                self.mark_selection(kind),
                kind == Highlight,
            ));
        }
        bar.child(explain)
    }

    pub(crate) fn highlight_annotations(&self, mut passage: El) -> El {
        let b = self.book.as_ref().unwrap();
        let mut ranges = Vec::new();
        let mut lines = Vec::new();
        for a in b
            .journal
            .annotations
            .iter()
            .filter(|a| a.passage == b.journal.at)
        {
            let Some(r) = a.anchored(&b.current().text) else {
                continue;
            };
            match a.kind {
                Highlight | Sticky => ranges.push(r),
                Comment | Bookmark => lines
                    .push(rune::Span::new(r.start, r.end).underline(rgb(PALETTES[self.s.theme].5))),
            }
        }
        if !lines.is_empty() {
            passage = passage.spans(lines);
        }
        ranges.sort_by_key(|r| r.start);
        // Paint a single continuous background where multiple notes overlap.
        let mut merged: Vec<Range<usize>> = Vec::new();
        for r in ranges {
            if let Some(prev) = merged.last_mut()
                && prev.end >= r.start
            {
                prev.end = prev.end.max(r.end);
            } else {
                merged.push(r)
            }
        }
        let fill = if light_theme(self.s.theme) {
            0xffdf79
        } else {
            0x64500e
        };
        for r in merged {
            passage = passage.span_box(r, rune::SpanBox::new().bg(rgb(fill)).pad(0.).radius(3.));
        }
        passage
    }

    pub(super) fn passage_annotations(&self, cx: &Cx<Self>, mut body: El) -> El {
        let b = self.book.as_ref().unwrap();
        let (_, _, surface, ink, _, accent, _) = PALETTES[self.s.theme];
        let mut count = 0;
        for a in b
            .journal
            .annotations
            .iter()
            .filter(|a| a.passage == b.journal.at)
        {
            count += 1;
            if a.kind == Sticky {
                body = body.child(
                    col()
                        .w_full()
                        .gap(4.)
                        .fill(rgb(surface))
                        .radius(14.)
                        .padding(14.)
                        .child(text(
                            format!("Sticky note   ·   “{}”", shorten(&a.quote, 60)),
                            14.,
                            accent,
                        ))
                        .child(text(&a.body, 17., ink)),
                );
            }
        }
        if count > 0 {
            body = body.child(row().justify_center().child(self.btn(
                cx,
                format!("Annotations · {count}"),
                Cmd::Show(Panel::Notes),
                false,
            )));
        }
        body
    }

    pub(super) fn annotation_editor(&self, cx: &Cx<Self>) -> El {
        let (_, a) = self.annotation_draft.as_ref().unwrap();
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        col()
            .key("annotation-editor")
            .w_full()
            .child(text(a.kind.label(), 25., ink))
            .child(
                text(format!("“{}”", a.quote), 18., accent)
                    .padding(14.)
                    .fill(rgb(soft))
                    .radius(12.),
            )
            .child(text(
                if a.kind == Sticky {
                    "Stays visible below this passage."
                } else {
                    "Saved with this quote in Annotations & notes."
                },
                15.,
                muted,
            ))
            .child(self.edit_field(cx))
            .child(
                row()
                    .child(self.btn(cx, "Save", Cmd::Go, true))
                    .child(self.btn(
                        cx,
                        "Cancel",
                        Cmd::Show(if self.annotation_draft.as_ref().unwrap().0.is_some() {
                            Panel::Notes
                        } else {
                            Panel::Read
                        }),
                        false,
                    )),
            )
    }

    pub(super) fn annotation_list(&self, cx: &Cx<Self>) -> El {
        let b = self.book.as_ref().unwrap();
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let mut list = col().w_full().key("annotation-list");
        let mut items: Vec<_> = b.journal.annotations.iter().enumerate().collect();
        items.sort_by_key(|(_, a)| (a.passage != b.journal.at, a.passage, a.range.start));
        for (i, a) in items {
            let page = b.ps.get(a.passage);
            let location = match page {
                Some(p) if a.passage == b.journal.at => {
                    format!("This passage   ·   Page {}", p.page + 1)
                }
                Some(p) => format!("Page {}", p.page + 1),
                None => "Original passage unavailable".into(),
            };
            let mut item = col()
                .w_full()
                .gap(8.)
                .fill(rgb(soft))
                .padding(16.)
                .radius(16.)
                .child(metadata(
                    format!("{}   ·   {location}", a.kind.label()),
                    14.,
                    accent,
                ))
                .child(text(format!("“{}”", a.quote), 18., ink));
            if !a.body.is_empty() {
                item = item.child(text(&a.body, 16., muted))
            }
            let mut buttons = row();
            if self.pending_remove == Some(i) {
                buttons = buttons
                    .child(self.btn(
                        cx,
                        "Confirm removal",
                        Cmd::Annotate(MarkAction::Delete(i)),
                        true,
                    ))
                    .child(self.btn(cx, "Cancel", Cmd::Show(Panel::Notes), false));
            } else {
                if page.is_some() {
                    buttons = buttons.child(self.btn(
                        cx,
                        "Go to passage",
                        Cmd::Annotate(MarkAction::Open(i)),
                        true,
                    ))
                }
                if matches!(a.kind, Sticky | Comment) {
                    buttons = buttons.child(self.btn(
                        cx,
                        "Edit",
                        Cmd::Annotate(MarkAction::Edit(i)),
                        false,
                    ))
                }
                buttons = buttons.child(self.btn(
                    cx,
                    "Remove",
                    Cmd::Annotate(MarkAction::Confirm(i)),
                    false,
                ));
            }
            list = list.child(item.child(buttons));
        }
        list
    }
}

#[test]
fn selection_tools_and_notes_survive_navigation_and_themes() {
    use rune::{Env, Runtime};
    let mut r = crate::sample_reader();
    r.s.mode = 3;
    let b = r.book.as_mut().unwrap();
    b.ps[0].text = "αβ and αβ".into();
    b.ps.push(b.ps[0].clone());
    r.passage_selection.range = 9..13;
    let mut rt = Runtime::new(
        r,
        Reader::view,
        (760., 560.),
        Env {
            scale: 1.5,
            system_dark: false,
        },
    );
    rt.frame(0.);
    assert!(rt.presented("selection-tools").is_some());
    rt.update(|r, tx| {
        for kind in [Highlight, Highlight, Bookmark, Comment, Sticky] {
            r.annotate(MarkAction::Add(kind, 9..13), tx);
            if matches!(kind, Comment | Sticky) {
                r.edit = "Check evidence".into();
                r.save_annotation(tx);
            }
        }
        let a = &r.book.as_ref().unwrap().journal.annotations;
        assert_eq!(a.len(), 4);
        assert!(a.iter().all(|x| x.quote == "αβ"));
        r.position(1, true);
        r.annotate(MarkAction::Open(2), tx);
        assert_eq!(r.book.as_ref().unwrap().journal.at, 0);
    });
    for theme in 0..PALETTES.len() {
        rt.update(|r, _| r.s.theme = theme);
        rt.frame(0.1);
        assert!(rt.presented("passage-text").is_some());
    }
    rt.update(|r, tx| {
        r.annotate(MarkAction::Edit(2), tx);
        r.sync_field(tx);
        assert_eq!(r.edit, "Check evidence");
    });
    rt.frame(0.1);
    assert!(rt.presented("annotation-editor").is_some());
    rt.update(|r, tx| {
        r.edit = "Updated".into();
        r.save_annotation(tx);
        r.annotate(MarkAction::Confirm(0), tx);
        r.annotate(MarkAction::Delete(0), tx);
        let a = &r.book.as_ref().unwrap().journal.annotations;
        assert_eq!(a.len(), 3);
        assert_eq!(a[1].body, "Updated");
    });
    rt.frame(0.1);
    assert!(rt.presented("annotation-list").is_some());
}
