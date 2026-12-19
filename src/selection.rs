use crate::{
    Action, Reader,
    field::{hit, stops},
    model::{FONTS, PALETTES},
    tutor::Command,
};
use gpui::{
    ClipboardItem, Context, CursorStyle, Div, HighlightStyle, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, StyledText, TextLayout, div, prelude::*, px, rgb,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(crate) struct PassageSelection {
    anchor: usize,
    head: usize,
    pub(crate) dragging: bool,
}
impl PassageSelection {
    fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    fn text<'a>(&self, s: &'a str) -> Option<&'a str> {
        s.get(self.range()).filter(|text| !text.trim().is_empty())
    }
}

impl Reader {
    pub(crate) fn selected_passage(&self) -> Option<&str> {
        self.passage_selection
            .text(&self.book.as_ref()?.current().text)
    }
    pub(crate) fn selection_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(book) = &self.book else { return false };
        let passage = book.current();
        if passage.blank {
            return false;
        }
        let key = &e.keystroke;
        match key.key.as_str() {
            "a" if key.modifiers.control => {
                self.passage_selection = PassageSelection {
                    anchor: 0,
                    head: passage.text.len(),
                    dragging: false,
                };
                cx.notify();
            }
            "c" if key.modifiers.control => {
                let Some(text) = self.selected_passage() else {
                    return false;
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
            }
            "escape" if !self.passage_selection.range().is_empty() => {
                self.passage_selection = PassageSelection::default();
                cx.notify();
            }
            "e" if !key.modifiers.control && self.selected_passage().is_some() => {
                self.action(Action::Tutor(Command::Selection), cx)
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn selectable_passage(&self, cx: &Context<Self>) -> Div {
        let Some(book) = &self.book else { return div() };
        let p = book.current();
        let (_, _, surface, ink, _, accent, _) = PALETTES[self.s.theme];
        let mark = HighlightStyle {
            color: Some(rgb(surface).into()),
            background_color: Some(rgb(accent).into()),
            ..Default::default()
        };
        let value = StyledText::new(p.text.clone()).with_highlights(
            self.selected_passage()
                .map(|_| (self.passage_selection.range(), mark)),
        );
        let layout = value.layout().clone();
        let down = layout.clone();
        let drag = layout.clone();
        let release = |layout: TextLayout| {
            cx.listener(move |r, e: &MouseUpEvent, _, cx| {
                if std::mem::take(&mut r.passage_selection.dragging)
                    && let Some(b) = &r.book
                {
                    r.passage_selection.head =
                        hit(&layout, e.position, &stops(&b.current().text), false);
                    cx.notify();
                }
            })
        };
        div()
            .text_size(px(self.s.size as f32))
            .text_color(rgb(ink))
            .min_w(px(0.))
            .max_w_full()
            .whitespace_normal()
            .font_family(FONTS[self.s.font])
            .font_weight(gpui::FontWeight::NORMAL)
            .flex_shrink_0()
            .line_height(px(self.s.size as f32 * self.s.space as f32 / 10.))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |r, e: &MouseDownEvent, _, cx| {
                    let Some(b) = &r.book else { return };
                    let s = &b.current().text;
                    let i = hit(&down, e.position, &stops(s), false);
                    let sel = &mut r.passage_selection;
                    sel.dragging = e.click_count == 1;
                    if e.click_count >= 3 {
                        sel.anchor = 0;
                        sel.head = s.len();
                    } else if e.click_count == 2 {
                        let (start, word) = s
                            .split_word_bound_indices()
                            .find(|(j, w)| *j + w.len() > i)
                            .unwrap_or((i, ""));
                        sel.anchor = start;
                        sel.head = start + word.len();
                    } else {
                        if !e.modifiers.shift {
                            sel.anchor = i
                        }
                        sel.head = i;
                    }
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |r, e: &MouseMoveEvent, _, cx| {
                if r.passage_selection.dragging
                    && e.pressed_button == Some(MouseButton::Left)
                    && let Some(b) = &r.book
                {
                    r.passage_selection.head =
                        hit(&drag, e.position, &stops(&b.current().text), false);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, release(layout.clone()))
            .on_mouse_up_out(MouseButton::Left, release(layout))
            .child(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_unicode_in_either_direction_without_trimming() {
        let mut s = PassageSelection::default();
        let text = "A β + λ";
        assert_eq!(s.text(text), None);
        s.anchor = 2;
        s.head = 5;
        assert_eq!(s.text(text), Some("β "));
        std::mem::swap(&mut s.head, &mut s.anchor);
        assert_eq!(s.text(text), Some("β "));
        s.head = 3;
        assert_eq!(s.text(text), None);
    }
}
