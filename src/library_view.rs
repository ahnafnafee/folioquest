use super::*;
use crate::library::{self, Field, PAGE};

impl Reader {
    pub(super) fn library_view(&self, cx: &Context<Self>, width: gpui::Pixels) -> Div {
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
            .rounded(px(24.))
            .bg(rgb(TINT[self.s.theme]))
            .p_4()
            .gap_2()
            .child(
                row()
                    .justify_between()
                    .child(text(
                        format!("{} {}", count, if count == 1 { "paper" } else { "papers" }),
                        26.,
                        ink,
                    ))
                    .child(text(folder, 14., muted).min_w(px(0.)).flex_1().truncate())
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
        let mut body = col().w(width).gap_2().child(intro);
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

        let compact = width < px(750.);
        let pager = || {
            row()
                .when(page > 1, |d| {
                    d.child(self.btn(
                        cx,
                        if compact { "←" } else { "← Previous" },
                        Browse(self.offset - PAGE),
                        false,
                    ))
                })
                .child(self.btn(
                    cx,
                    format!("Page {page} of {pages}"),
                    Section("Page"),
                    self.section == Some("Page"),
                ))
                .when(page < pages, |d| {
                    d.child(self.btn(
                        cx,
                        if compact { "→" } else { "Next →" },
                        Browse(self.offset + PAGE),
                        false,
                    ))
                })
        };
        let sorting = row()
            .child(text("Sort by", 14., muted))
            .child(self.btn(
                cx,
                sort.field.label(),
                Section("Sort"),
                self.section == Some("Sort"),
            ))
            .when(sort.field != Field::Relevance, |d| {
                d.child(self.btn(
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
                ))
            });
        body = body.child(
            row()
                .w_full()
                .justify_between()
                .child(sorting)
                .when(pages > 1, |d| d.child(pager())),
        );
        if self.section == Some("Sort") {
            let mut choices = row();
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
            let mut choices = row();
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
            let info_width = width - px(if paper.number.is_some() { 108. } else { 66. });
            let mut info = col().gap_1().flex_1().min_w(px(0.)).child(
                text(&paper.title, 17., ink)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .whitespace_normal(),
            );
            if !details.is_empty() {
                info = info.child(
                    text(details.join("   ·   "), 14., muted)
                        .w(info_width)
                        .truncate(),
                );
            }
            body = body.child(
                row()
                    .id(("paper", n))
                    .w_full()
                    .flex_nowrap()
                    .gap_3()
                    .rounded(px(16.))
                    .px_4()
                    .py_3()
                    .bg(rgb(surface))
                    .cursor_pointer()
                    .hover(move |d| d.bg(rgb(soft)))
                    .when_some(paper.number, |d, value| {
                        d.child(metadata(value.to_string(), 14., accent).min_w(px(34.)))
                    })
                    .child(info)
                    .child(icon("chevron-right", accent, 18.))
                    .on_click(cx.listener(move |r, _, _, cx| r.action(File(path.clone()), cx))),
            );
        }
        body.when(pages > 1, |d| d.child(row().justify_end().child(pager())))
    }
}
