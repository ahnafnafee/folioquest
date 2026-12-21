use crate::{Panel, Reader, model::PALETTES};
use rune::{Color, Cx, El, Key, KeyEvent, SelectionStyle, TextEdit, TextStyle, Tx, text_input};

/// One mounted Rune editor. Reader.edit remains the draft used by actions and filters.
#[derive(Default)]
pub struct Selection {
    edit: TextEdit,
    purpose: Option<&'static str>,
}

pub(crate) fn highlight(theme: usize) -> SelectionStyle {
    let (_, _, surface, _, _, accent, _) = PALETTES[theme];
    let (bg, fg) = (Color::srgb(accent), Color::srgb(surface));
    SelectionStyle::new(bg).ink(fg).inactive(bg, Some(fg))
}

impl Selection {
    fn sync(&mut self, purpose: &'static str, draft: &str, password: bool) -> bool {
        // Keep the native selection, IME and undo stack on unrelated redraws.
        if self.purpose == Some(purpose)
            && self.edit.text == draft
            && self.edit.is_secure() == password
        {
            return false;
        }
        let model = TextEdit::new(draft);
        self.edit = if password { model.secure() } else { model };
        self.purpose = Some(purpose);
        true
    }
}

impl Reader {
    fn field_purpose(&self) -> Option<&'static str> {
        match self.panel {
            Panel::Library => Some("Search library"),
            Panel::Find => Some("Find in paper"),
            Panel::Note => Some(
                self.annotation_draft
                    .as_ref()
                    .map_or("Passage note", |(_, a)| a.kind.label()),
            ),
            Panel::Password => Some("PDF password"),
            Panel::Recall if !self.visible => Some("Your recall"),
            _ if self.tutor.field.is_some() => Some(match self.tutor.field {
                Some("port") => "Server port",
                Some("research") => "Research question",
                Some("reason") => "Your reasoning",
                _ => "Your question",
            }),
            Panel::Models => Some("Model name"),
            Panel::Explain if self.tutor.editing_selection() => Some("Question about selection"),
            _ => None,
        }
    }

    pub(crate) fn sync_field(&mut self, tx: &mut Tx) {
        if let Some(purpose) = self.field_purpose() {
            if self
                .field
                .sync(purpose, &self.edit, self.panel == Panel::Password)
            {
                tx.focus("reader-input", false);
            }
        } else if self.field.purpose.is_some() {
            self.field = Selection::default();
        }
    }

    fn accept_edit(&mut self) {
        if self.edit == self.field.edit.text {
            return;
        }
        self.edit.clone_from(&self.field.edit.text);
        if self.panel == Panel::Library {
            self.section = None;
            self.offset = 0;
        }
    }

    /// Type-to-search when a library control has focus. The focused field already
    /// receives Rune's editing, clipboard and composition events directly.
    pub(crate) fn field_key(&mut self, e: &KeyEvent, tx: &mut Tx) {
        if !matches!(e.key, Key::Text(_)) || self.field_purpose().is_none() {
            return;
        }
        self.sync_field(tx);
        self.field.edit.key(e, None);
        self.accept_edit();
        tx.focus("reader-input", false);
    }

    pub(crate) fn edit_field(&self, _cx: &Cx<Self>) -> El {
        let (_, _, _, ink, _, accent, soft) = PALETTES[self.s.theme];
        let label = self.field_purpose().unwrap_or("Text");
        let editor = text_input(&self.field.edit, TextStyle::new(17., 400.).lh(26.))
            .key("reader-input")
            .on_escape(|r: &mut Reader, tx| {
                r.key(
                    &KeyEvent {
                        key: Key::Escape,
                        mods: Default::default(),
                    },
                    tx,
                );
            })
            .label(label)
            .w_full()
            .padding(12.)
            .radius(13.)
            .fill(Color::srgb(soft))
            .color(Color::srgb(ink))
            .border(1., Color::srgb(accent))
            .caret_color(Color::srgb(accent))
            .selection_style(highlight(self.s.theme))
            .on_edit(|s: &mut Reader| &mut s.field.edit)
            .on_input_change(|s: &mut Reader, _| s.accept_edit())
            .on_submit(|s: &mut Reader, tx| {
                s.accept_edit();
                s.submit_field(tx);
            });
        if self.panel == Panel::Password || self.tutor.field == Some("port") {
            editor.single_line()
        } else {
            editor.wrap_anywhere()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn backwards_range_replaces_only_selected_text() {
        let mut field = Selection::default();
        assert!(field.sync("Question", "say hello", false));
        field.edit.set_selection(9, 4);
        assert!(!field.sync("Question", "say hello", false));
        assert_eq!(field.edit.selected(), "hello");
        field.edit.insert("hi");
        assert_eq!(field.edit.text, "say hi");
    }

    #[test]
    fn grapheme_navigation_and_deletion() {
        let mut model = TextEdit::new("é👩‍💻e\u{301}");
        let back = KeyEvent {
            key: Key::Backspace,
            mods: Mods::default(),
        };
        model.key(&back, None);
        assert_eq!(model.text, "é👩‍💻e");
        model.key(&back, None);
        assert_eq!(model.text, "é👩‍💻");
        model.key(&back, None);
        assert_eq!(model.text, "é");
        model.key(&back, None);
        assert!(model.text.is_empty());
    }

    #[test]
    fn passwords_use_secure_editor_and_cannot_copy() {
        let mut field = Selection::default();
        field.sync("Password", "secret", true);
        assert!(field.edit.is_secure());
        field.edit.set_selection(0, 6);
        let copy = KeyEvent {
            key: Key::Command('c'),
            mods: Mods {
                cmd: true,
                ..Default::default()
            },
        };
        assert!(field.edit.key(&copy, None).copy.is_none());
        field.sync("Question", "", false);
        assert!(!field.edit.is_secure());
        assert!(field.edit.text.is_empty());
    }
}
