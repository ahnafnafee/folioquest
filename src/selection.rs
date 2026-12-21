use crate::{
    Action, Reader,
    field::highlight,
    model::{FONTS, PALETTES},
    tutor::Command,
};
use rune::{Color, Cx, El, Key, KeyEvent, TextStyle, Tx, col, text};
use std::ops::Range;

const PASSAGE: &str = "passage-text";

#[derive(Default)]
pub(crate) struct PassageSelection {
    pub(crate) range: Range<usize>,
    pub(crate) dragging: bool,
    pub(crate) raw_math: bool,
}

impl PassageSelection {
    fn text<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.get(self.range.clone())
            .filter(|text| !text.trim().is_empty())
    }
}

impl Reader {
    pub(crate) fn selected_passage(&self) -> Option<&str> {
        self.passage_selection
            .text(&self.book.as_ref()?.current().text)
    }

    pub(crate) fn selection_key(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(book) = &self.book else { return false };
        if book.current().blank {
            return false;
        }
        if self.selected_passage().is_some() && !e.mods.cmd {
            use crate::model::AnnotationKind::*;
            let kind = match &e.key {
                Key::Text(t) if t.eq_ignore_ascii_case("b") => Some(Bookmark),
                Key::Text(t) if t.eq_ignore_ascii_case("n") => Some(Sticky),
                _ => None,
            };
            if let Some(kind) = kind {
                self.action(self.mark_selection(kind), tx);
                return true;
            }
        }
        if e.is_command('a') {
            tx.select_all_text(PASSAGE);
        } else if e.is_command('c') {
            let Some(value) = self.selected_passage() else {
                return false;
            };
            tx.copy(value);
        } else if e.key == Key::Escape && !self.passage_selection.range.is_empty() {
            tx.clear_text_selection();
            self.passage_selection = Default::default();
        } else if matches!(&e.key, Key::Text(t) if t.eq_ignore_ascii_case("e"))
            && self.selected_passage().is_some()
        {
            self.action(Action::Tutor(Command::Selection), tx);
        } else {
            return false;
        }
        true
    }

    pub(crate) fn selectable_passage(&self, cx: &Cx<Self>, width: f32) -> El {
        let Some(book) = &self.book else { return col() };
        let p = book.current();
        let size = self.s.size as f32;
        let formula = self.typeset(&p.text, PALETTES[self.s.theme].3, size, width);
        let toggle = || {
            rune::row().justify_center().child(
                rune::text(if self.passage_selection.raw_math {
                    "Show equation"
                } else {
                    "Select LaTeX"
                })
                .color(Color::srgb(PALETTES[self.s.theme].5))
                .padding(10.)
                .cursor(rune::Cursor::Pointer)
                .on_press(|r: &mut Reader, tx: &mut Tx| {
                    tx.clear_text_selection();
                    r.passage_selection = PassageSelection {
                        raw_math: !r.passage_selection.raw_math,
                        ..Default::default()
                    };
                }),
            )
        };
        if !self.passage_selection.raw_math
            && let Some(math) = formula
        {
            return col()
                .key("typeset-passage")
                .w_full()
                .child(math)
                .child(toggle());
        }
        let style = TextStyle::new(size, 400.).lh(size * self.s.space as f32 / 10.);
        let passage = text(p.text.clone())
            .key(PASSAGE)
            .w_full()
            .wrap_anywhere()
            .font(style)
            .span_family(0..p.text.len(), FONTS[self.s.font])
            .color(Color::srgb(PALETTES[self.s.theme].3))
            .selectable(true)
            .selection_style(highlight(self.s.theme));
        let passage = self.highlight_annotations(passage);
        let group = col()
            .w_full()
            .selection_group(true)
            .on_selection_change(|s: &mut Reader, change, _| {
                let range = change
                    .selection()
                    .and_then(|sel| sel.texts().iter().find(|part| part.key() == Some(PASSAGE)))
                    .map(|part| part.range())
                    .unwrap_or_default();
                s.passage_selection = PassageSelection {
                    range,
                    dragging: change.dragging(),
                    raw_math: s.passage_selection.raw_math,
                };
            })
            .child(passage);
        let group = if formula.is_some() {
            group.child(toggle())
        } else {
            group
        };
        crate::view::changing_text(cx, group, format!("passage-{}", book.journal.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn math_and_source_fit_reader_themes() {
        use rune::{Env, Runtime};
        for width in [760., 1100.] {
            let mut r = crate::sample_reader();
            r.panel = crate::Panel::Read;
            r.book.as_mut().unwrap().ps[0].text=r"Direction uses $\frac{x\cdot y}{\|x\|\|y\|}$, even when the vectors differ in length.".into();
            let mut rt = Runtime::new(
                r,
                Reader::view,
                (width, 760.),
                Env {
                    scale: 1.5,
                    system_dark: false,
                },
            );
            for theme in 0..PALETTES.len() {
                for raw in [false, true] {
                    rt.update(|r, _| {
                        r.s.theme = theme;
                        r.passage_selection.raw_math = raw;
                    });
                    rt.frame(1. / 60.);
                    let key = if raw { PASSAGE } else { "typeset-passage" };
                    let [x, _, w, h] = rt.presented(key).unwrap().0;
                    assert!(
                        x >= 0. && w > 0. && x + w <= width + 1. && h > 0. && h < 480.,
                        "{theme} {key}: {x} {w} {h}"
                    );
                }
            }
        }
    }

    #[test]
    fn selects_unicode_in_either_direction_without_trimming() {
        // Rune returns the same document-order byte range for either drag direction.
        let mut s = PassageSelection::default();
        let text = "A β + λ";
        assert_eq!(s.text(text), None);
        s.range = 2..5;
        assert_eq!(s.text(text), Some("β "));
        s.range = 3..5;
        assert_eq!(s.text(text), None);
        s.range = 4..5;
        assert_eq!(s.text(text), None);
    }
}
