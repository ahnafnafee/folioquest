use super::*;
use crate::library::{self, Field, PAGE};

impl Reader {
    pub(super) fn library_view(&self, cx: &rune::Cx<Self>, width: f32) -> rune::El {
        use Cmd::*;
        let (_, _, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let matches = self.library_results();
        let count = matches.len();
        let pages = count.div_ceil(PAGE);
        let page = self.offset / PAGE + 1;
        let searching = !self.edit.trim().is_empty();
        let sort = self.library_sort();
        let folder = self
            .s
            .library
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = if folder.eq_ignore_ascii_case("papers") {
            String::new()
        } else {
            folder
        };
        let intro = col()
            .radius(24.)
            .fill(rgb(TINT[self.s.theme]))
            .padding(16.)
            .gap(8.)
            .child(
                row()
                    .justify_between()
                    .child(text(
                        format!("{} {}", count, if count == 1 { "paper" } else { "papers" }),
                        26.,
                        ink,
                    ))
                    .child(text(folder, 14., muted).min_w(0.).grow(1.).truncate())
                    .child(self.btn(cx, "OpenTunnel", OpenTunnel, false))
                    .child(self.btn(cx, "Change folder", Folder, false)),
            )
            .child(text(
                if self
                    .papers
                    .iter()
                    .any(|p| p.author.is_some() || p.year.is_some() || p.venue.is_some())
                {
                    "Search by title, author, year or venue"
                } else {
                    "Search by title or paper number"
                },
                15.,
                ink,
            ))
            .child(self.edit_field(cx));
        let mut body = col().w(width).gap(8.).child(intro);
        if count == 0 {
            return body.child(text(
                if searching {
                    "No matching papers. Try a shorter search."
                } else {
                    "No PDFs available. Try another folder."
                },
                16.,
                ink,
            ));
        }

        let compact = width < 750.;
        let pager = || {
            let mut nav = row();
            if page > 1 {
                nav = nav.child(
                    self.btn(
                        cx,
                        if compact { "←" } else { "← Previous" },
                        Browse(self.offset.saturating_sub(PAGE)),
                        false,
                    )
                    .label("Previous page"),
                );
            }
            nav = nav.child(self.btn(
                cx,
                format!("Page {page} of {pages}"),
                Section("Page"),
                self.section == Some("Page"),
            ));
            if page < pages {
                nav = nav.child(
                    self.btn(
                        cx,
                        if compact { "→" } else { "Next →" },
                        Browse(self.offset + PAGE),
                        false,
                    )
                    .label("Next page"),
                );
            }
            nav
        };
        let mut sorting = row().child(text("Sort by", 14., muted)).child(self.btn(
            cx,
            sort.field.label(),
            Section("Sort"),
            self.section == Some("Sort"),
        ));
        if sort.field != Field::Relevance {
            sorting = sorting.child(self.btn(
                cx,
                if sort.ascending {
                    "Ascending"
                } else {
                    "Descending"
                },
                SortLibrary(library::Sort {
                    ascending: !sort.ascending,
                    ..sort
                }),
                false,
            ));
        }
        let mut controls = row().w_full().flex_wrap().justify_between().child(sorting);
        if pages > 1 {
            controls = controls.child(pager());
        }
        body = body.child(controls);
        if self.section == Some("Sort") {
            let mut choices = row().w_full().flex_wrap();
            for field in Field::ALL {
                if library::available(field, &self.papers, searching) {
                    choices = choices.child(self.btn(
                        cx,
                        field.label(),
                        SortLibrary(if field == sort.field {
                            sort
                        } else {
                            field.initial()
                        }),
                        field == sort.field,
                    ));
                }
            }
            body = body.child(choices);
        } else if self.section == Some("Page") && pages > 1 {
            let mut choices = row().w_full().flex_wrap();
            for n in 1..=pages {
                choices =
                    choices.child(self.btn(cx, n.to_string(), Browse((n - 1) * PAGE), n == page));
            }
            body = body.child(choices);
        }

        for (n, paper) in matches.into_iter().enumerate().skip(self.offset).take(PAGE) {
            let path = paper.path.clone();
            let mut details = Vec::new();
            if let Some(author) = &paper.author {
                details.push(author.clone());
            }
            if let Some(year) = paper.year {
                details.push(year.to_string());
            }
            if let Some(venue) = &paper.venue {
                details.push(venue.clone());
            }
            let mut info = col().gap(4.).grow(1.).min_w(0.).child(
                text(&paper.title, 17., ink)
                    .font(rune::TextStyle::new(17., 600.))
                    .wrap_anywhere(),
            );
            if !details.is_empty() {
                info = info.child(
                    text(details.join("   ·   "), 14., muted)
                        .w_full()
                        .truncate(),
                );
            }
            let mut entry = rune::row()
                .key(format!("paper-{n}"))
                .label(paper.title.clone())
                .items_center()
                .w_full()
                .gap(12.)
                .radius(16.)
                .px(16.)
                .py(12.)
                .fill(rgb(surface))
                .cursor(rune::Cursor::Pointer)
                .hover_fill(rgb(soft))
                .press_fill(rgb(TINT[self.s.theme]));
            if let Some(value) = paper.number {
                entry = entry.child(metadata(value.to_string(), 14., accent).min_w(34.));
            }
            body = body.child(
                entry
                    .child(info)
                    .child(icon("chevron-right", accent, 18.))
                    .on_press(move |r: &mut Self, tx: &mut rune::Tx| {
                        r.action(File(path.clone()), tx)
                    }),
            );
        }
        if pages > 1 {
            body = body.child(row().w_full().justify_end().child(pager()));
        }
        body
    }
}
