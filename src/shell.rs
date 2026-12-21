use super::*;

impl Reader {
    pub(crate) fn scroll_key(&self) -> String {
        let home = self.book.is_none() && self.panel == Panel::Read;
        let pos = self.book.as_ref().map(|b| b.journal.at).unwrap_or(0);
        let document = self
            .book
            .as_ref()
            .and_then(|b| b.save_path.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let reading = matches!(self.panel, Panel::Read | Panel::Split) && !home;
        if reading {
            format!("reading-{document}-{:?}", self.panel)
        } else {
            format!(
                "scroll-{document}-{:?}-{pos}-{}-{}",
                self.panel,
                match self.panel {
                    Panel::Explain => format!(
                        "{}-{}-{}-{}-{:?}-{}-{:?}",
                        self.s.explainer.task,
                        self.tutor.options,
                        self.tutor.details,
                        self.tutor.original,
                        self.tutor.field,
                        self.tutor.history.len(),
                        self.tutor.section
                    ),
                    Panel::Library =>
                        format!("{:?}-{:?}-{}", self.section, self.library_sort(), self.edit),
                    Panel::Map => self.offset.to_string(),
                    Panel::More | Panel::Settings => format!("{:?}", self.section),
                    Panel::Recall => self.visible.to_string(),
                    _ => String::new(),
                },
                if self.panel == Panel::Explain {
                    self.tutor.generation as usize * 4
                        + usize::from(!self.tutor.answer.is_empty())
                        + 2 * usize::from(self.tutor.cancel.is_some())
                } else if self.panel == Panel::Library {
                    self.offset
                } else {
                    0
                }
            )
        }
    }

    pub(crate) fn view(&self, cx: &mut rune::Cx<Self>) -> rune::El {
        use Cmd::*;
        let viewport = cx.window_size();
        self.serial.set(0);
        let (_, bg, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let home = self.book.is_none() && self.panel == Panel::Read;
        let compact = viewport.0 < 940.;
        let mut brand = rune::row()
            .key("home-link")
            .items_center()
            .gap(8.)
            .child(crate::icons::logo(
                crate::icons::logo_svg(self.s.theme),
                32.,
            ))
            .child(
                text("FolioQuest", 19., wordmark(self.s.theme))
                    .font(rune::TextStyle::new(19., 700.)),
            );
        let sharing = self.phone.session.is_some() && self.panel != Panel::Library;
        let side = match (self.panel, sharing) {
            (Panel::Read, true) => 376.,
            (Panel::Read, false) | (_, true) => 248.,
            _ => 160.,
        };
        if self.book.is_some() {
            brand = brand.w(if compact { 160. } else { side });
            if matches!(self.panel, Panel::Read | Panel::More) {
                brand = brand
                    .label("FolioQuest home")
                    .cursor(rune::Cursor::Pointer)
                    .radius(12.)
                    .hover_fill(rgb(soft))
                    .on_press(|r: &mut Self, tx: &mut rune::Tx| r.action(Home, tx));
            }
        }
        let mut head = rune::row()
            .items_center()
            .gap(16.)
            .padding(12.)
            .fill(rgb(bg))
            .child(brand);
        let mut foot = row().flex_wrap().w_full().justify_center();
        let mut progress = 0.;
        if let Some(b) = &self.book {
            let mut actions = rune::row().w(side).items_center().justify_end().gap(8.);
            if sharing {
                actions = actions.child(self.phone_button(cx));
            }
            if matches!(self.panel, Panel::Read | Panel::Map) {
                actions = actions.child(
                    self.btn(cx, "Contents", Show(Panel::Contents), false)
                        .key("open-contents"),
                );
            } else if self.panel == Panel::Contents {
                actions = actions.child(
                    self.btn(cx, "Pages", Show(Panel::Map), false)
                        .key("open-pages"),
                );
            }
            if self.panel == Panel::Read {
                actions = actions.child(self.btn(cx, "More", Show(Panel::More), false));
            }
            head = head
                .child(rune::row().grow(1.).min_w(0.).center().child(
                    text(shorten(&b.title, if compact { 44 } else { 76 }), 14., muted).truncate(),
                ))
                .child(actions);
            // The header tracks the paper. The footer tracks the next recall pause.
            progress = (b.journal.at + 1) as f32 / b.ps.len() as f32;
            if self.panel == Panel::Recall {
                foot = foot
                    .child(self.btn(
                        cx,
                        if self.visible { "Reread   R" } else { "Reread" },
                        Restart,
                        false,
                    ))
                    .child(self.btn(
                        cx,
                        if focus_neighbor(&b.ps, &b.journal, 1).is_none() {
                            "Finish"
                        } else {
                            if self.visible {
                                "Continue →"
                            } else {
                                "Continue"
                            }
                        },
                        Continue,
                        self.visible,
                    ));
            } else if self.panel == Panel::Source {
                foot = foot
                    .child(self.btn(cx, "Previous page", Page(-1), false))
                    .child(self.btn(cx, "Next page", Page(1), false))
            } else if self.s.mode == 3 && self.panel == Panel::Read {
                foot = foot.child(self.btn(cx, "← Back", Next(-1), false));
                let group = recall_group(&b.ps, &b.journal, self.s.interval);
                if let Some((indices, total)) = &group {
                    let step = indices.len();
                    foot = foot.child(
                        metadata(format!("Recall group  {step} / {total}"), 14., muted)
                            .ml(8.)
                            .mr(8.),
                    )
                }
                foot = foot.child(self.btn(
                    cx,
                    if group.is_some_and(|(indices, total)| indices.len() == total) {
                        "Recall →"
                    } else if focus_neighbor(&b.ps, &b.journal, 1).is_none() {
                        "End"
                    } else {
                        "Next →"
                    },
                    Next(1),
                    true,
                ));
            } else if matches!(self.panel, Panel::Read | Panel::Pace | Panel::Challenge) {
                foot = foot
                    .child(self.btn(cx, "← Back", Next(-1), false))
                    .child(metadata(
                        format!("{} / {}", b.journal.at + 1, b.ps.len()),
                        14.,
                        muted,
                    ))
                    .child(self.btn(
                        cx,
                        if b.journal.at + 1 == b.ps.len() {
                            "End"
                        } else {
                            "Next →"
                        },
                        Next(1),
                        true,
                    ));
            }
            if matches!(self.panel, Panel::Read | Panel::Source)
                && let Some((at, _)) = self.return_at
                && let Some(previous) = b.ps.get(at)
                && at != b.journal.at
            {
                let label = if previous.page == b.current().page {
                    "Return to passage".into()
                } else {
                    format!("Return to page {}", previous.page + 1)
                };
                foot = foot.child(self.btn(cx, label, Return, false).key("return-to-place"));
            }
        } else {
            let mut actions =
                row().child(self.btn(cx, "Library", Library, self.panel == Panel::Library));
            if home || sharing {
                actions = actions.child(self.phone_button(cx));
            }
            if !home {
                actions = actions.child(self.btn(
                    cx,
                    "Recent",
                    Show(Panel::Recent),
                    self.panel == Panel::Recent,
                ));
            }
            actions = actions.child(self.btn(
                cx,
                "Settings",
                Show(Panel::Settings),
                self.panel == Panel::Settings,
            ));
            if !home {
                actions = actions.child(self.btn(cx, "Open PDF", Open, true));
            }
            head = head.justify_between().flex_wrap().child(actions);
        }
        if let Some(section) = self
            .section
            .filter(|_| matches!(self.panel, Panel::Settings | Panel::More))
        {
            foot = foot.child(self.btn(
                cx,
                if self.panel == Panel::More {
                    "Back to More   Esc"
                } else {
                    "Back to Settings   Esc"
                },
                Section(section),
                false,
            ));
            if self.book.is_some() {
                foot = foot.child(self.btn(cx, "Back to reading", Show(Panel::Read), true));
            }
        } else if self.panel == Panel::Explain
            && self.tutor.field.is_none()
            && self.tutor.cancel.is_none()
        {
            let (label, action) = self.explanation_back();
            foot = foot.child(self.btn(cx, format!("{label}   Esc"), action, false));
        } else if !matches!(
            self.panel,
            Panel::Read | Panel::Recall | Panel::Help | Panel::Models | Panel::Providers
        ) && self.tutor.field.is_none()
            && self.tutor.cancel.is_none()
        {
            foot = foot.child(self.btn(
                cx,
                if self.book.is_some() {
                    "Back to reading   Esc"
                } else {
                    "Close panel   Esc"
                },
                Show(Panel::Read),
                false,
            ))
        }
        let reduced = cx.system_reduced_motion() || cx.is_reduced_motion();
        let mut center = col().w_full().items_center().padding(20.);
        // A minimum height centers short passages while long ones grow from the top.
        if self.book.is_some()
            && matches!(
                self.panel,
                Panel::Read | Panel::Recall | Panel::Split | Panel::Pace | Panel::Challenge
            )
        {
            center = center.min_h_frac(1.).justify_center();
        }
        if self.panel == Panel::Read
            && let Some(book) = self.book.as_ref()
            && let Some(i) = book.sync.jump.filter(|&i| i < book.ps.len())
        {
            center = center.child(self.btn(cx, format!("Continue from phone · Page {}", book.ps[i].page + 1), Jump(i), false));
        }
        if !self.status.is_empty() {
            center = center.child(
                text(&self.status, 15., ink)
                    .key("status")
                    .fill(rgb(soft))
                    .radius(8.)
                    .padding(12.),
            );
        }
        let reading = matches!(self.panel, Panel::Read | Panel::Split) && !home;
        let scroll_id = self.scroll_key();
        let (inset, width) = if home {
            (0., home_width(viewport.0))
        } else {
            panel_geometry(viewport.0, self.s.width, self.panel)
        };
        center = center.child(
            col()
                .key("content")
                .when(reading && !reduced, |c| {
                    c.frame_motion(rune::Curve::tween(0.155, rune::Easing::EASE_OUT))
                })
                .padding(inset)
                .w(width + inset + inset)
                .radius(40.)
                .fill(rgb(match self.panel {
                    Panel::Read if home => bg,
                    Panel::Read | Panel::Pace | Panel::Split | Panel::Recall | Panel::Challenge => {
                        TINT[self.s.theme]
                    }
                    Panel::Library => bg,
                    _ => surface,
                }))
                .child(self.display(cx, width)),
        );
        let head = if home {
            rune::row()
                .w_full()
                .justify_center()
                .child(head.w(width + 24.))
        } else {
            head.w_full()
        };
        let mut shell = rune::col()
            .when(reduced, |s| s.instant_changes())
            .w_full()
            .h_full()
            .fill(rgb(bg))
            .child(head);
        if self.book.is_some() && self.panel == Panel::Read {
            shell = shell.child(
                rune::row().h(4.).w_full().fill(rgb(soft)).child(
                    rune::el()
                        .key("progress")
                        .h_full()
                        .fill(rgb(accent))
                        .w_frac(progress)
                        .when(!reduced, |p| {
                            p.frame_motion(rune::Curve::tween(0.155, rune::Easing::EASE_OUT))
                        }),
                ),
            );
        }
        shell
            .child(
                rune::col()
                    .key(scroll_id)
                    .w_full()
                    .grow(1.)
                    .min_h(0.)
                    .scroll(rune::ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(center),
            )
            .child(
                rune::col()
                    .w_full()
                    .items_center()
                    .padding(12.)
                    .fill(rgb(bg))
                    .child(foot),
            )
            .children(self.lightbox(cx, viewport))
            .children(self.phone_overlay(cx, viewport))
    }
}
