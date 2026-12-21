use super::*;
use crate::{explain::*, tutor::Command::*};
use rune::{Cx, El, TextStyle};

const TASK_CHOICES: [(&str, &str); TASKS.len()] = [
    ("Step by step", "Build from one idea to the next."),
    ("Plain language", "Restate the idea in simple words."),
    ("Define terms", "Explain unfamiliar words in context."),
    ("Game example", "See the idea in a game."),
    (
        "Connect to FlowGate",
        "Compare the evidence with your research.",
    ),
    ("Quick check", "Choose an answer and explain why."),
];

fn excerpt(s: &str, limit: usize) -> String {
    let Some((end, next)) = s.char_indices().nth(limit) else {
        return s.to_owned();
    };
    let head = &s[..end];
    let words = if next.is_whitespace() {
        head
    } else {
        head.rsplit_once(char::is_whitespace)
            .map_or(head, |(left, _)| left)
    };
    format!("{}…", words.trim_end())
}

fn readable_citations(raw: &str) -> String {
    fn normalize(raw: &str, open: &str, close: char) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some((before, after)) = rest.split_once(open) {
            out.push_str(before);
            if let Some((number, tail)) = after.split_once(close) {
                let page = number.trim();
                if !page.is_empty() && page.bytes().all(|c| c.is_ascii_digit()) {
                    out.push_str(&format!("(page {page})"));
                    rest = tail;
                    continue;
                }
            }
            out.push_str(open);
            rest = after;
        }
        out.push_str(rest);
        out
    }
    normalize(&normalize(raw, "[p.", ']'), "(p.", ')')
}
#[test]
fn readable_page_labels() {
    assert_eq!(
        readable_citations("Move [p. 1] then [p.23]."),
        "Move (page 1) then (page 23)."
    );
    assert_eq!(readable_citations("Δx [p.x]"), "Δx [p.x]");
    assert_eq!(
        readable_citations("(p. 1) and (p.2)"),
        "(page 1) and (page 2)"
    );
}

impl Reader {
    pub(super) fn tutor_view(&self, cx: &Cx<Self>, width: f32) -> El {
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let t = &self.tutor;
        let c = &self.s.explainer;
        let book = self.book.as_ref();
        let diagram = book.and_then(|b| b.diagram()).filter(|_| t.diagram);
        let page = diagram.map_or_else(
            || book.map_or(0, |b| b.current().page),
            |figure| figure.page,
        ) + 1;
        let original = t.selection.as_deref().unwrap_or_else(|| {
            diagram.map_or_else(
                || book.map_or("", |b| b.current().text.as_str()),
                |figure| figure.caption.as_str(),
            )
        });
        let answer = readable_citations(&t.answer);
        let btn = |label: &str, cmd, active| self.btn(cx, label, Cmd::Tutor(cmd), active);
        let heading = |label: &str| text(label, 27., ink).font(TextStyle::new(27., 700.));
        let input = || self.edit_field(cx);
        let provider = if c.imported.is_empty() {
            PROVIDERS[c.provider]
        } else {
            c.imported.as_str()
        };
        let back_label = if self.panel == Panel::Providers {
            "Back to models"
        } else {
            "Back to settings"
        };
        // Keep the selected phrase in view without rebuilding the entire paper context.
        let anchor_line = || {
            if matches!(self.panel, Panel::Providers | Panel::Models) {
                return text("Settings   ·   Models", 15., accent);
            }
            let label = if c.task == 5 && !answer.is_empty() && t.shown == 0 && !t.original {
                format!("Page {page}   ·   Quick check")
            } else {
                let fragment = t.fragment.and_then(|n| phrases(original).get(n).cloned());
                let quote = readable_citations(fragment.as_deref().unwrap_or(original));
                format!("Page {page}   ·   “{}”", excerpt(&quote, 62))
            };
            text(label, 15., muted).min_w(0.).grow(1.).truncate()
        };
        let mut b = col().w(width);
        if !t.error.is_empty() {
            b = b.child(text(&t.error, 16., ink).fill(rgb(soft)).padding(12.))
        }
        if t.cancel.is_some() {
            b = b.child(row().child(anchor_line())).child(heading(
                if self.panel == Panel::Models {
                    "Loading models"
                } else {
                    "Waiting for an answer"
                },
            ));
            if self.panel != Panel::Models && !t.question.is_empty() {
                b = b.child(text(&t.question, 16., ink));
            }
            return b
                .child(text(provider, 15., muted))
                .child(row().child(btn("Cancel", Cancel, false)));
        }
        if let Some(field) = t.field {
            if field == "reason" {
                let parts = sections(&answer, 5);
                if let Some(chosen) = t.choice.and_then(|i| parts.get(i)) {
                    return b
                        .child(heading("Why did you choose this?"))
                        .child(text(parts[0], 17., muted))
                        .child(text(*chosen, 19., ink))
                        .child(text(
                            "Say it aloud or type it here. This stays in this window.",
                            15.,
                            muted,
                        ))
                        .child(input())
                        .child(
                            row()
                                .child(btn("Compare reasoning   Enter", Save, true))
                                .child(btn("Change choice", Back, false)),
                        );
                }
            }
            let ask_now = field == "question" && !t.diagram && !c.model().is_empty();
            return b
                .child(row().child(anchor_line()))
                .child(heading(match field {
                    "port" => "Local server port",
                    "research" => "Research question",
                    _ => "Your question",
                }))
                .child(text(
                    if ask_now {
                        format!(
                            "{}   ·   {provider}   ·   {}",
                            if t.selection.is_some() {
                                t.selection_scope.map_or("Selection only", |i| SCOPES[i])
                            } else {
                                SCOPES[c.scope]
                            },
                            if c.imported.is_empty() && !c.cloud() {
                                "Local"
                            } else {
                                "May process remotely"
                            }
                        )
                    } else {
                        match field {
                            "port" => "Enter the port shown by your local server.",
                            "research" => "What should FlowGate compare with this paper?",
                            _ => "Save your question, then choose Ask to send it.",
                        }
                        .into()
                    },
                    15.,
                    muted,
                ))
                .child(input())
                .child(
                    row()
                        .child(if ask_now {
                            btn("Ask", AskQuestion, true)
                        } else {
                            btn("Save", Save, true)
                        })
                        .child(btn("Cancel", Back, false)),
                );
        }
        if self.panel == Panel::Providers {
            b = b
                .child(row().child(anchor_line()))
                .child(
                    row()
                        .justify_between()
                        .child(heading("Choose a provider"))
                        .child(btn(back_label, Back, false)),
                )
                .child(text(
                    format!("Current provider   ·   {provider}"),
                    15.,
                    muted,
                ));
            let mut choices = row();
            for (i, name) in PROVIDERS.iter().enumerate() {
                choices = choices.child(btn(
                    name,
                    Select(i),
                    c.imported.is_empty() && i == c.provider,
                ))
            }
            b = b.child(choices);
            if !t.routes.is_empty() {
                b = b.child(text("Other configured providers", 17., accent));
            }
            for (i, r) in t.routes.iter().enumerate() {
                b = b.child(
                    row()
                        .child(btn(&r.id, Select(i + PROVIDERS.len()), r.id == c.imported))
                        .child(text(
                            format!(
                                "{} {}   {}",
                                r.models.len(),
                                if r.models.len() == 1 {
                                    "model"
                                } else {
                                    "models"
                                },
                                r.base
                            ),
                            13.,
                            muted,
                        )),
                )
            }
            return b;
        }
        let local = c.imported.is_empty() && !c.cloud();
        if self.panel == Panel::Models {
            let empty = t.models.is_empty();
            let mut bar = row().child(btn(
                if empty {
                    "Load models"
                } else {
                    "Refresh models"
                },
                Refresh,
                empty,
            ));
            if !t.options {
                bar = bar.child(btn("Change provider", Providers, false));
            }
            if local {
                bar = bar.child(btn("Change port", Edit("port"), false))
            }
            b = b
                .child(row().child(anchor_line()))
                .child(
                    row()
                        .justify_between()
                        .child(heading("Choose a model"))
                        .child(btn(back_label, Back, false)),
                )
                .child(text(
                    if c.model().is_empty() {
                        provider.to_owned()
                    } else {
                        format!("{provider}   ·   Current model   ·   {}", c.model())
                    },
                    15.,
                    muted,
                ))
                .child(bar)
                .child(text(
                    if empty {
                        "Load the list or enter a model ID."
                    } else {
                        "Search models or enter a model ID."
                    },
                    15.,
                    muted,
                ))
                .child(input());
            let query = self.edit.trim();
            let q = query.to_lowercase();
            let matches = t.models.iter().filter(|m| m.to_lowercase().contains(&q));
            if !query.is_empty() && !t.models.iter().any(|m| m.eq_ignore_ascii_case(query)) {
                let has_match = matches.clone().next().is_some();
                if !has_match {
                    b = b.child(text(
                        "No matching models. Check the ID before using it.",
                        15.,
                        muted,
                    ));
                }
                b = b.child(btn("Use this exact ID", Model(query.into()), !has_match))
            }
            for id in matches {
                b = b.child(btn(id, Model(id.clone()), id == c.model()))
            }
            return b;
        }
        let Some(book) = book else { return b };
        let source = Input::for_book(book, c, t);
        if t.diagram && !t.options {
            b = b.child(self.diagram_view(cx, width, true));
        }
        let exact = source
            .target
            .strip_prefix(&format!("[p. {page}] "))
            .unwrap_or(&source.target);
        let quote = t
            .selection
            .clone()
            .unwrap_or_else(|| readable_citations(exact));
        let show_quiz = c.task == 5 && !answer.is_empty() && !t.options;
        // A quiz should not give away the answer before the reader picks a choice.
        let hide_quote = show_quiz && t.shown == 0 && !t.original;
        let source_label = if t.selection.is_some() || t.fragment.is_some() {
            format!("Selected part from page {page}")
        } else {
            format!("From page {page}")
        };
        let mut anchor = row()
            .justify_between()
            .child(text(source_label, 15., accent).font(TextStyle::new(15., 600.)));
        if !t.options
            && !t.editing_selection()
            && (show_quiz || quote.chars().count() > 105 || t.fragment.is_some())
        {
            anchor = anchor.child(btn(
                if t.original {
                    "Collapse original"
                } else {
                    "Show original"
                },
                Original,
                false,
            ));
        }
        b = b.child(if t.options {
            row().child(anchor_line())
        } else {
            anchor
        });
        if !hide_quote && !t.options {
            let snippet = if t.editing_selection() || (t.original && t.selection.is_some()) {
                quote
            } else if t.original {
                readable_citations(original)
            } else {
                excerpt(&quote, 105)
            };
            b = b.child(
                self.typeset(&snippet, muted, 16., width - 12.)
                    .unwrap_or_else(|| {
                        text(format!("“{snippet}”"), 16., muted).font(
                            TextStyle::new(16., 400.)
                                .family(rune::Family::Named(FONTS[self.s.font]))
                                .lh(24.),
                        )
                    })
                    .pl(12.)
                    .border_sides([0., 0., 0., 2.], rgb(accent)),
            );
        }
        let selected = if c.model().is_empty() {
            "No model selected"
        } else {
            c.model()
        };
        let destination = format!("{provider}   ·   {selected}   ·   {}", c.base());
        let scope = if t.selection.is_some() {
            t.selection_scope.map_or("Selection only", |i| SCOPES[i])
        } else {
            SCOPES[c.scope]
        };
        let disclosure = format!(
            "{scope}   ·   {provider}   ·   {}",
            if local {
                "Local"
            } else {
                "May process remotely"
            }
        );
        let summary = format!(
            "{}   ·   {} characters",
            scope,
            source.context.chars().count() + source.target.chars().count()
        );
        if t.editing_selection() {
            b = b
                .child(
                    row()
                        .justify_between()
                        .child(
                            text("Your question (optional)", 16., ink)
                                .font(TextStyle::new(16., 600.)),
                        )
                        .child(text(TASK_CHOICES[c.task].0, 14., muted)),
                )
                .child(input())
                .child(row().child(btn(scope, Section(1), false)))
                .child(text(
                    format!(
                        "{provider}   ·   {selected}   ·   {}",
                        if local {
                            "Local"
                        } else {
                            "May process remotely"
                        }
                    ),
                    14.,
                    muted,
                ));
            if c.task == 4 {
                b = b.child(text(&c.research, 16., ink));
            }
            if source.missing > 0 {
                b = b.child(text(
                    format!("{} pages have no text.", source.missing),
                    14.,
                    muted,
                ));
            }
            let mut actions = row().justify_between();
            if !c.model().is_empty() {
                actions = actions.child(btn("Ask", Send, true));
            } else {
                actions =
                    actions.child(self.btn(cx, "Open settings", Cmd::Show(Panel::Settings), true));
            }
            return b.child(actions.child(btn("Options", Options, false)));
        }
        if !t.options && !answer.is_empty() && !t.question.is_empty() {
            b = b.child(text(format!("You asked   ·   {}", t.question), 16., ink));
        }
        if show_quiz {
            let parts = sections(&answer, 5);
            if parts.len() == 5 {
                b = b
                    .child(heading("Quick check"))
                    .child(self.passage_at_width(parts[0], ink, width));
                for i in 1..=3 {
                    b = b.child(btn(
                        &format!(
                            "{i}    {}{}",
                            parts[i],
                            if t.choice == Some(i) {
                                "    ·    Your choice"
                            } else {
                                ""
                            }
                        ),
                        Pick(i),
                        t.choice == Some(i),
                    ))
                }
                if t.shown > 0 {
                    if !t.reason.is_empty() {
                        b = b.child(text(
                            format!("Your reasoning   ·   {}", t.reason),
                            16.,
                            muted,
                        ))
                    }
                    b = b
                        .child(text("Why", 16., accent).font(TextStyle::new(16., 600.)))
                        .child(
                            self.passage_at_width(parts[4], ink, width)
                                .fill(rgb(soft))
                                .radius(18.)
                                .padding(16.),
                        );
                }
                return b;
            }
            return b
                .child(text(
                    "The response did not contain three choices. Try another model or retry.",
                    17.,
                    ink,
                ))
                .child(text(&disclosure, 14., muted))
                .child(
                    row()
                        .justify_between()
                        .child(btn("Ask", Send, true))
                        .child(btn("Options", Options, false)),
                );
        }
        if !t.options {
            if !answer.is_empty() {
                let parts = sections(&answer, c.task);
                if c.task == 0 && parts.len() > 1 {
                    let i = t.shown.min(parts.len() - 1);
                    let labels = if t.diagram {
                        [
                            "Main idea",
                            "Key elements",
                            "Reading the labels",
                            "How they connect",
                            "What the evidence supports",
                            "Check your understanding",
                        ]
                    } else {
                        STEPS
                    };
                    let name = labels.get(i).copied().unwrap_or("More detail");
                    b = b.child(row().gap(12.).child(heading(name)).child(super::metadata(
                        format!("Step {} of {}", i + 1, parts.len()),
                        14.,
                        accent,
                    )));
                    if i > 0 {
                        b = b.child(text(
                            format!("Previously   ·   {}", excerpt(parts[i - 1], 100)),
                            15.,
                            muted,
                        ));
                    }
                    b = b.child(super::changing_text(
                        cx,
                        self.passage_at_width(parts[i], ink, width).py(8.),
                        format!("step-{i}"),
                    ));
                    let mut actions = row();
                    if i > 0 {
                        actions = actions.child(btn("← Previous step", Less, false))
                    }
                    if i + 1 < parts.len() {
                        actions = actions.child(btn("Next step   →", More, true))
                    }
                    return b.child(
                        row()
                            .justify_between()
                            .child(actions)
                            .child(btn("Options", Options, false)),
                    );
                } else {
                    b = b.child(heading(if c.task == 0 {
                        "Main idea"
                    } else {
                        TASK_CHOICES[c.task].0
                    }));
                    if c.task == 4 {
                        b = b.child(text(&c.research, 17., accent))
                    }
                    b = b.child(self.passage_at_width(&answer.replace("|||", "\n\n"), ink, width));
                }
            } else {
                if t.diagram {
                    b = b.child(heading("Explain the figure"));
                } else if c.task == 0
                    && t.fragment.is_none()
                    && let Some(g) = book.guide()
                {
                    b = b
                        .child(heading("In plain language"))
                        .child(self.passage_at_width(&g.gist, ink, width))
                        .child(
                            text(&g.map, 17., accent)
                                .fill(rgb(soft))
                                .radius(18.)
                                .padding(16.),
                        );
                } else {
                    b = b.child(heading(TASK_CHOICES[c.task].0))
                }
                if c.task == 4 {
                    b = b.child(text(&c.research, 18., ink))
                }
                if !t.question.is_empty() {
                    b = b.child(text(&t.question, 16., ink))
                }
                if c.model().is_empty() {
                    b = b.child(text(
                        format!("Choose a model for {provider} in Settings → Models."),
                        15.,
                        muted,
                    ));
                } else {
                    b = b.child(text(&disclosure, 15., muted));
                    if t.diagram {
                        b=b.child(text("Text includes the caption and selected context. Adding the image also sends the whole preview, which may include an entire page.",15.,ink));
                    } else if t.fragment.is_some() {
                        b = b.child(text(
                            "The selected part and the full passage are included.",
                            14.,
                            muted,
                        ));
                    }
                }
                if source.missing > 0 {
                    b = b.child(text(
                        format!(
                            "{} pages have no text. Use OCR to include them.",
                            source.missing
                        ),
                        15.,
                        muted,
                    ))
                }
            }
            let mut actions = row();
            if answer.is_empty() {
                if c.model().is_empty() {
                    actions = actions.child(self.btn(
                        cx,
                        "Open settings",
                        Cmd::Show(Panel::Settings),
                        true,
                    ));
                } else if t.diagram {
                    actions = actions.child(btn("Ask with text only", Send, true));
                    if self.diagram_path().is_some() {
                        actions = actions.child(btn("Ask with image", SendImage, false))
                    }
                } else {
                    actions = actions.child(btn("Ask", Send, true)).child(btn(
                        if t.question.is_empty() {
                            "Add question"
                        } else {
                            "Edit question"
                        },
                        Edit("question"),
                        false,
                    ));
                }
            }
            return b.child(
                row()
                    .justify_between()
                    .child(actions)
                    .child(btn("Options", Options, false)),
            );
        }

        let question = if t.question.is_empty() {
            "Optional"
        } else {
            t.question.as_str()
        };
        b = b.child(heading("Options"));
        let tint = TINT[self.s.theme];
        let choice =
            |label: &str, description: &str, command: crate::tutor::Command, active: bool| {
                let mut mark = rune::el().size(20., 20.).shrink_by(0.).center();
                if active {
                    mark = mark.child(super::icon("check", accent, 18.));
                }
                let mut item = rune::row()
                    .items_center()
                    .gap(12.)
                    .key(format!("tutor-choice-{label}"))
                    .label(format!("{label}. {description}"))
                    .checked(active)
                    .focusable(true)
                    .cursor(rune::Cursor::Pointer)
                    .w_full()
                    .min_h(48.)
                    .padding(8.)
                    .radius(10.)
                    .hover_fill(rgb(soft))
                    .on_press(move |r: &mut Reader, tx: &mut rune::Tx| {
                        r.action(Cmd::Tutor(command.clone()), tx);
                    })
                    .child(mark);
                if active {
                    item = item.fill(rgb(tint));
                }
                let title = text(label, 15., ink).font(TextStyle::new(15., 600.));
                let detail = text(description, 14., muted);
                if width < 520. {
                    item.child(col().gap(3.).grow(1.).min_w(0.).child(title).child(detail))
                } else {
                    item.child(title.w(158.).shrink_by(0.))
                        .child(detail.min_w(0.).grow(1.))
                }
            };
        for (i, (name, value)) in [
            ("What do you need?", TASK_CHOICES[c.task].0),
            ("Context", scope),
            ("Question", question),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 && t.selection.is_some() && answer.is_empty() {
                continue;
            }
            let expanded = t.section == Some(i);
            let toggle = rune::row()
                .items_center()
                .gap(12.)
                .key(format!("tutor-option-{i}"))
                .label(format!("{name}. {value}"))
                .focusable(true)
                .cursor(rune::Cursor::Pointer)
                .w_full()
                .min_h(48.)
                .px(16.)
                .py(12.)
                .radius(14.)
                .fill(rgb(if expanded { tint } else { soft }))
                .hover_fill(rgb(tint))
                .on_press(move |r: &mut Reader, tx: &mut rune::Tx| {
                    r.action(
                        Cmd::Tutor(if i == 2 { Edit("question") } else { Section(i) }),
                        tx,
                    );
                })
                .child(
                    text(name, 16., ink)
                        .font(TextStyle::new(16., 600.))
                        .shrink_by(0.),
                )
                .child(
                    text(if expanded { "" } else { value }, 15., muted)
                        .min_w(0.)
                        .grow(1.)
                        .truncate()
                        .align(rune::Align::End),
                )
                .child(
                    super::icon(
                        if i == 2 {
                            "chevron-right"
                        } else if expanded {
                            "chevron-up"
                        } else {
                            "chevron-down"
                        },
                        accent,
                        20.,
                    )
                    .shrink_by(0.),
                );
            b = b.child(if i == 2 {
                toggle
            } else {
                toggle.expanded(expanded)
            });
            if !expanded {
                continue;
            }
            let mut details = col().px(12.).pb(8.);
            match i {
                0 => {
                    let mut tasks = col().gap(4.);
                    for (n, (label, description)) in TASK_CHOICES.into_iter().enumerate() {
                        tasks = tasks.child(choice(label, description, Task(n), c.task == n))
                    }
                    details = details.child(tasks);
                    if t.selection.is_none() && !t.diagram && book.diagram().is_some() {
                        details =
                            details.child(row().child(btn("Explain the figure", Diagram, false)))
                    }
                    if c.task == 4 {
                        details =
                            details
                                .child(text(&c.research, 16., ink))
                                .child(row().child(btn(
                                    "Change research question",
                                    Edit("research"),
                                    false,
                                )))
                    }
                }
                1 => {
                    let mut scopes = col().gap(4.);
                    if t.selection.is_some() {
                        scopes = scopes.child(choice(
                            "Selection only",
                            "Send only the highlighted words.",
                            SelectionScope(None),
                            t.selection_scope.is_none(),
                        ));
                    }
                    for (n, (label, description)) in [
                        ("This passage", "Use only the current idea."),
                        ("Previous three", "Include the last three passages too."),
                        ("Everything so far", "Include earlier passages."),
                        ("Whole paper", "Include later sections too."),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let (command, active) = if t.selection.is_some() {
                            (SelectionScope(Some(n)), t.selection_scope == Some(n))
                        } else {
                            (Scope(n), c.scope == n)
                        };
                        scopes = scopes.child(choice(label, description, command, active))
                    }
                    details = details.child(scopes);
                    if t.fragment.is_some() {
                        details = details.child(row().child(btn("Use full passage", Full, false)))
                    }
                }
                _ => continue,
            }
            b = b.child(details)
        }
        b = b.child(row().child(btn(
            if t.details {
                "Hide details"
            } else {
                "Request details"
            },
            Details,
            false,
        )));
        if t.details {
            b = b
                .child(text(destination, 14., muted))
                .child(text(summary, 14., muted));
        }
        b
    }
}
