use crate::{Panel, Reader, model::PALETTES};
use gpui::{
    Bounds, ClipboardItem, Context, CursorStyle, Div, HighlightStyle, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, StyledText, TextLayout, canvas,
    div, fill, prelude::*, px, rgb, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

// Stored offsets are UTF-8 byte boundaries. None follows the end of a newly loaded field.
#[derive(Default)]
pub struct Selection {
    anchor: Option<usize>,
    head: Option<usize>,
    dragging: bool,
}

pub(crate) fn stops(s: &str) -> Vec<usize> {
    s.grapheme_indices(true)
        .map(|(i, _)| i)
        .chain([s.len()])
        .collect()
}

impl Selection {
    fn endpoints(&self, edges: &[usize]) -> (usize, usize) {
        let clamp =
            |p: Option<usize>| edges[edges.partition_point(|&i| i <= p.unwrap_or(usize::MAX)) - 1];
        (clamp(self.anchor), clamp(self.head))
    }
    fn select(&mut self, anchor: usize, head: usize) {
        self.anchor = Some(anchor);
        self.head = Some(head);
    }
    fn replace(&mut self, text: &mut String, range: Range<usize>, value: &str) {
        let end = range.start + value.len();
        text.replace_range(range, value);
        self.select(end, end);
    }
    fn move_or_delete(&mut self, text: &mut String, key: &str, extend: bool, ctrl: bool) {
        let edges = stops(text);
        let (a, h) = self.endpoints(&edges);
        let index = edges.binary_search(&h).unwrap();
        let range = a.min(h)..a.max(h);
        let target = match key {
            "home" => 0,
            "end" => text.len(),
            "left" if !extend && !range.is_empty() => range.start,
            "right" if !extend && !range.is_empty() => range.end,
            "left" | "backspace" if ctrl => text[..h]
                .unicode_word_indices()
                .next_back()
                .map_or(0, |(i, _)| i),
            "right" | "delete" if ctrl => text[h..]
                .unicode_word_indices()
                .find(|(i, _)| *i > 0)
                .map_or(text.len(), |(i, _)| h + i),
            "left" | "backspace" => edges[index.saturating_sub(1)],
            _ => edges[(index + 1).min(edges.len() - 1)],
        };
        if matches!(key, "delete" | "backspace") {
            let deletion = if range.is_empty() {
                h.min(target)..h.max(target)
            } else {
                range
            };
            self.replace(text, deletion, "");
        } else {
            self.select(if extend { a } else { target }, target);
        }
    }
}

pub(crate) fn hit(layout: &TextLayout, pos: Point<Pixels>, edges: &[usize], masked: bool) -> usize {
    let raw = layout.index_for_position(pos);
    let idx = *raw.as_ref().unwrap_or_else(|i| i);
    let mut n = if masked {
        idx / '•'.len_utf8()
    } else {
        edges.partition_point(|&i| i <= idx) - 1
    };
    n = n.min(edges.len() - 1);
    let display = |i: usize| {
        if masked {
            i * '•'.len_utf8()
        } else {
            edges[i]
        }
    };
    if raw.is_ok()
        && n + 1 < edges.len()
        && let (Some(a), Some(b)) = (
            layout.position_for_index(display(n)),
            layout.position_for_index(display(n + 1)),
        )
        && a.y == b.y
        && pos.x > (a.x + b.x) * 0.5
    {
        n += 1;
    }
    edges[n]
}

impl Reader {
    pub(crate) fn field_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let ctrl = k.modifiers.control;
        let shift = k.modifiers.shift;
        let (a, h) = self.field.endpoints(&stops(&self.edit));
        let r = a.min(h)..a.max(h);
        let mut changed = true;
        self.field.dragging = false;
        match k.key.as_str() {
            "a" if ctrl => {
                self.field.select(0, self.edit.len());
                changed = false;
            }
            "c" | "x" if ctrl => {
                if self.panel == Panel::Password || r.is_empty() {
                    return;
                }
                cx.write_to_clipboard(ClipboardItem::new_string(self.edit[r.clone()].to_owned()));
                if k.key == "x" {
                    self.field.replace(&mut self.edit, r, "")
                } else {
                    changed = false;
                }
            }
            "v" if ctrl => {
                if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    self.field.replace(&mut self.edit, r, &text);
                }
            }
            key @ ("left" | "right" | "home" | "end" | "delete" | "backspace") => {
                changed = matches!(key, "delete" | "backspace");
                self.field.move_or_delete(&mut self.edit, key, shift, ctrl);
            }
            _ if !ctrl && !k.modifiers.alt => {
                let value = if let Some(s) = &k.key_char {
                    s.clone()
                } else if k.key == "space" {
                    " ".into()
                } else if k.key.chars().count() == 1 {
                    if shift {
                        k.key.to_uppercase()
                    } else {
                        k.key.clone()
                    }
                } else {
                    return;
                };
                self.field.replace(&mut self.edit, r, &value);
            }
            _ => return,
        }
        if changed && self.panel == Panel::Library {
            self.section = None;
            self.offset = 0;
        }
        cx.notify();
    }

    pub(crate) fn edit_field(&self, cx: &Context<Self>) -> Div {
        let (_, _, surface, ink, _, accent, soft) = PALETTES[self.s.theme];
        let masked = self.panel == Panel::Password;
        let edges = stops(&self.edit);
        let (a, h) = self.field.endpoints(&edges);
        let display = |i| {
            if masked {
                edges.binary_search(&i).unwrap() * '•'.len_utf8()
            } else {
                i
            }
        };
        let range = display(a.min(h))..display(a.max(h));
        let mut value = if masked {
            "•".repeat(edges.len() - 1)
        } else {
            self.edit.clone()
        };
        // A zero-width glyph gives empty fields and trailing newlines a real text layout.
        value.push('\u{200b}');
        let selected = HighlightStyle {
            color: Some(rgb(surface).into()),
            background_color: Some(rgb(accent).into()),
            ..Default::default()
        };
        let caret = range.is_empty().then_some(range.start);
        let text = StyledText::new(value)
            .with_highlights((!range.is_empty()).then_some((range, selected)));
        let layout = text.layout().clone();
        let down = layout.clone();
        let drag = layout.clone();
        let release = |layout: TextLayout| {
            cx.listener(move |r, event: &MouseUpEvent, _, cx| {
                if std::mem::take(&mut r.field.dragging) {
                    r.field.head = Some(hit(&layout, event.position, &stops(&r.edit), masked));
                    cx.notify();
                }
            })
        };
        div()
            .relative()
            .w_full()
            .flex_shrink_0()
            .p_3()
            .bg(rgb(soft))
            .border_1()
            .border_color(rgb(accent))
            .rounded(px(13.))
            .text_size(px(17.))
            .line_height(px(26.))
            .text_color(rgb(ink))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |r, e: &MouseDownEvent, _, cx| {
                    let edges = stops(&r.edit);
                    let i = hit(&down, e.position, &edges, masked);
                    let anchor = r.field.endpoints(&edges).0;
                    if e.click_count >= 3 {
                        r.field.select(0, r.edit.len())
                    } else if e.click_count == 2 && !masked {
                        let (start, word) = r
                            .edit
                            .split_word_bound_indices()
                            .find(|(j, w)| *j + w.len() > i)
                            .unwrap_or((i, ""));
                        r.field.select(start, start + word.len());
                    } else {
                        r.field
                            .select(if e.modifiers.shift { anchor } else { i }, i)
                    }
                    r.field.dragging = e.click_count == 1;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |r, e: &MouseMoveEvent, _, cx| {
                if r.field.dragging && e.pressed_button == Some(MouseButton::Left) {
                    let edges = stops(&r.edit);
                    let i = hit(&drag, e.position, &edges, masked);
                    r.field.head = Some(i);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, release(layout.clone()))
            .on_mouse_up_out(MouseButton::Left, release(layout.clone()))
            .child(text)
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        if let Some(position) = caret.and_then(|i| layout.position_for_index(i)) {
                            window.paint_quad(fill(
                                Bounds::new(position, size(px(2.), px(25.))),
                                rgb(accent),
                            ));
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backwards_range_replaces_only_selected_text() {
        let mut s = Selection::default();
        let mut text = String::from("say hello");
        s.move_or_delete(&mut text, "left", true, true);
        let (a, h) = s.endpoints(&stops(&text));
        s.replace(&mut text, h..a, "hi");
        assert_eq!(text, "say hi");
        assert_eq!(s.endpoints(&stops(&text)), (6, 6));
    }
    #[test]
    fn grapheme_navigation_and_deletion() {
        let mut text = String::from("é👩‍💻e\u{301}");
        let mut s = Selection::default();
        s.move_or_delete(&mut text, "backspace", false, false);
        assert_eq!(text, "é👩‍💻");
        s.move_or_delete(&mut text, "left", true, false);
        s.move_or_delete(&mut text, "delete", false, false);
        assert_eq!(text, "é");
        s.move_or_delete(&mut text, "home", false, false);
        s.move_or_delete(&mut text, "delete", false, false);
        assert!(text.is_empty());
    }
}
