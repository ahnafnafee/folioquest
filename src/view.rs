#[path = "contents.rs"]
mod contents;
#[path = "annotations.rs"]
mod annotations;
pub(crate) use annotations::MarkAction;
#[path = "diagram_view.rs"]
mod diagram_view;
#[path = "library_view.rs"]
mod library_view;
#[path = "pages.rs"]
mod pages;
pub(crate) use diagram_view::DiagramCache;
#[path = "recall.rs"]
mod recall;
pub(crate) use recall::{focus_neighbor, recall_group};
#[path = "tutor_view.rs"]
mod tutor_view;
use crate::icons::icon;
use crate::{Action as Cmd, Panel, Reader, model::*};
use rune::{Color, Cx, El, TextStyle, Tx};
#[path = "phone_view.rs"]
mod phone_view;
#[path = "shell.rs"]
mod shell;
const TINT: [u32; PALETTES.len()] = [
    0xd2ebd4, 0xc8e3ff, 0xffddc6, 0x333456, 0x253e30, 0xf4e9f6, 0x391d40, 0xddf4ff, 0x142b46,
    0xffffff, 0x000000, 0xd3e7fa, 0x152e48,
];
fn light_theme(theme: usize) -> bool {
    let paper = PALETTES[theme].1;
    let channel = |shift: u32| (paper >> shift) & 255;
    299 * channel(16) + 587 * channel(8) + 114 * channel(0) >= 128_000
}
fn wordmark(theme: usize) -> u32 {
    if light_theme(theme) {
        0
    } else {
        PALETTES[theme].5
    }
}
// The foreground must remain legible in every interaction state.
struct ButtonColors {
    fg: u32,
    normal: u32,
    edge: u32,
    hover: u32,
    outline: u32,
    pressed: u32,
}
fn button_colors(theme: usize, active: bool, outlined: bool) -> ButtonColors {
    let (_, bg, surface, ink, _, accent, soft) = PALETTES[theme];
    if active {
        ButtonColors {
            fg: surface,
            normal: accent,
            edge: accent,
            hover: accent,
            outline: surface,
            pressed: ink,
        }
    } else if outlined {
        ButtonColors {
            fg: ink,
            normal: surface,
            edge: accent,
            hover: soft,
            outline: ink,
            pressed: bg,
        }
    } else {
        ButtonColors {
            fg: ink,
            normal: soft,
            edge: if PALETTES[theme].0.starts_with("High Contrast") {
                ink
            } else {
                soft
            },
            hover: TINT[theme],
            outline: accent,
            pressed: surface,
        }
    }
}

// The landing page has its own width independent of the passage measure.
fn home_width(viewport: f32) -> f32 {
    800_f32.min(viewport - 40.)
}

fn panel_geometry(viewport: f32, requested: i32, panel: Panel) -> (f32, f32) {
    let inset = if viewport < 940. { 20. } else { 32. };
    let width = match panel {
        Panel::Settings
        | Panel::More
        | Panel::Library
        | Panel::Providers
        | Panel::Models
        | Panel::Contents
        | Panel::Map => 770.,
        _ => requested as f32,
    };
    (inset, width.min(viewport - 40. - inset - inset))
}

#[test]
fn responsive_panel_matrix() {
    for viewport in [760., 799., 939., 940., 1100., 1440.] {
        let landing = home_width(viewport);
        assert!(landing + 40. <= viewport);
        assert!((720.0..=800.0).contains(&landing));
        for requested in [460, 770, 1050] {
            for panel in [
                Panel::Read,
                Panel::Recall,
                Panel::Split,
                Panel::Settings,
                Panel::More,
                Panel::Contents,
                Panel::Map,
                Panel::Library,
                Panel::Providers,
                Panel::Models,
            ] {
                let (pad, width) = panel_geometry(viewport, requested, panel);
                assert!(width + pad + pad + 40. <= viewport);
                if matches!(panel, Panel::Read | Panel::Recall | Panel::Split) {
                    assert!(width <= requested as f32 && width >= 460.);
                } else {
                    assert!(width >= 680.);
                }
            }
        }
    }
}

#[test]
fn button_contrast() {
    fn light(c: u32) -> f64 {
        let channel = |s: u32| {
            let x = ((c >> s) & 255) as f64 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    let contrast = |fg, bg| {
        let (a, b) = (light(fg), light(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for (i, &(name, paper, surface, ink, muted, accent, soft)) in PALETTES.iter().enumerate() {
        for bg in [paper, surface, soft, TINT[i]] {
            assert!(contrast(wordmark(i), bg) >= 4.5, "{name} wordmark");
            if name.starts_with("High Contrast") {
                for color in [ink, muted, accent] {
                    assert!(contrast(color, bg) >= 7., "{name} enhanced contrast");
                }
            }
            assert!(contrast(ink, bg) >= 4.5, "{name} body");
            assert!(contrast(accent, bg) >= 4.5, "{name} heading");
        }
        for bg in [paper, surface, TINT[i]] {
            assert!(contrast(muted, bg) >= 4.5, "{name} metadata");
        }
        for (active, outlined) in [(false, false), (false, true), (true, false)] {
            let colors = button_colors(i, active, outlined);
            if outlined {
                for edge in [colors.edge, colors.outline] {
                    for backdrop in [TINT[i], surface, paper, soft] {
                        assert!(contrast(edge, backdrop) >= 4.5, "{name} Explain outline");
                    }
                }
            }
            for bg in [colors.normal, colors.hover, colors.pressed] {
                assert!(
                    contrast(colors.fg, bg) >= 4.5,
                    "{} active={active}",
                    PALETTES[i].0
                );
            }
        }
    }
}
fn command_icon(action: &Cmd) -> Option<&'static str> {
    use crate::tutor::Command;
    Some(match action {
        Cmd::Tutor(Command::Open) => return None,
        Cmd::Tutor(Command::Diagram) => "image",
        Cmd::Tutor(Command::Check) => "check",
        Cmd::Show(Panel::Help) => "circle-question-mark",
        Cmd::Show(Panel::More) => "ellipsis",
        Cmd::Show(Panel::Source) => "file-text",
        Cmd::Show(Panel::Map) => "layers",
        Cmd::Show(Panel::Contents) => "list-tree",
        Cmd::Show(Panel::Find) => "search",
        Cmd::Show(Panel::Settings) => "settings",
        Cmd::Show(Panel::Note) => "sticky-note",
        Cmd::Show(Panel::Notes) => "notebook",
        Cmd::Show(Panel::Recent) => "history",
        Cmd::Show(Panel::Split) => "split",
        Cmd::Show(Panel::Pace) => "text-cursor",
        Cmd::Show(Panel::Recall) => "brain",
        Cmd::Show(Panel::Export) => "share",
        Cmd::Show(Panel::Read) => "book-open",
        Cmd::Page(n) => {
            if *n < 0 {
                "arrow-left"
            } else {
                "arrow-right"
            }
        }
        Cmd::Speak => "volume-2",
        Cmd::Bookmark => "bookmark",
        Cmd::SavePlace => "check",
        Cmd::Restart => "rotate-ccw",
        Cmd::Return => "undo-2",
        Cmd::Pin => "pin",
        Cmd::Ocr(_) => "scan-text",
        Cmd::Phone(crate::phone::Control::Open) => "scan-qr-code",
        Cmd::Library => "book-open",
        Cmd::Home => "house",
        Cmd::Open | Cmd::Folder => "folder-open",
        _ => return None,
    })
}
// Give the outgoing text a head start so two readable lines never overlap.
pub(crate) fn changing_text(cx: &Cx<Reader>, body: El, key: String) -> El {
    let body = body.key(key);
    if cx.system_reduced_motion() || cx.is_reduced_motion() {
        return body;
    }
    body.transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.120, rune::Easing::EASE_OUT),
            rune::Curve::tween(0.050, rune::Easing::EASE_IN),
        )
        .enter_delay(0.035)
}
fn rgb(value: u32) -> Color {
    Color::srgb(value)
}
fn row() -> El {
    rune::row().flex_wrap().shrink_by(0.).items_center().gap(8.)
}
fn col() -> El {
    rune::col().gap(12.).shrink_by(0.)
}
fn text(t: impl Into<String>, n: f32, ink: u32) -> El {
    rune::text(t.into())
        .font(TextStyle::new(n, if n >= 24. { 700. } else { 400. }).lh(n * 1.48))
        .color(rgb(ink))
        .wrap_anywhere()
}
fn metadata(t: impl Into<String>, n: f32, ink: u32) -> El {
    text(t, n, ink).font(
        TextStyle::new(n, 400.)
            .lh(n * 1.48)
            .family(rune::Family::Named("Google Sans Mono")),
    )
}
trait Conditional {
    fn when(self, condition: bool, f: impl FnOnce(Self) -> Self) -> Self
    where
        Self: Sized;
}
impl Conditional for El {
    fn when(self, condition: bool, f: impl FnOnce(Self) -> Self) -> Self {
        if condition { f(self) } else { self }
    }
}
fn control(el: El, label: impl Into<String>, a: Cmd) -> El {
    el.role("button")
        .label(label.into())
        .focusable(true)
        .cursor(rune::Cursor::Pointer)
        .on_press(move |r: &mut Reader, tx: &mut Tx| r.action(a.clone(), tx))
}
impl Reader {
    fn remove_recent_button(&self, _cx: &Cx<Self>, path: &std::path::Path, index: usize) -> El {
        let (_, _, _, ink, muted, _, soft) = PALETTES[self.s.theme];
        control(
            rune::row()
                .key(format!("remove-{index}"))
                .size(36., 36.)
                .center()
                .radius(18.)
                .shrink_by(0.)
                .child(icon("x", muted, 17.))
                .hover_fill(rgb(soft))
                .hover_border(rgb(ink)),
            "Remove from recent papers",
            Cmd::RemoveRecent(path.to_owned()),
        )
    }
    fn btn(&self, _cx: &Cx<Self>, label: impl Into<String>, a: Cmd, active: bool) -> El {
        let outlined = (self.book.is_none() && self.panel == Panel::Read && matches!(a, Cmd::Open))
            || matches!(
                &a,
                Cmd::Tutor(
                    crate::tutor::Command::Open
                        | crate::tutor::Command::Selection
                        | crate::tutor::Command::Diagram
                        | crate::tutor::Command::Check
                ) | Cmd::Ocr(false)
            );
        let ButtonColors {
            fg,
            normal,
            edge,
            hover,
            outline,
            pressed,
        } = button_colors(self.s.theme, active, outlined);
        let resume = active && matches!(a, Cmd::File(_));
        let item = !resume
            && matches!(
                &a,
                Cmd::File(_)
                    | Cmd::Jump(_)
                    | Cmd::Tutor(crate::tutor::Command::Model(_) | crate::tutor::Command::Pick(_))
            );
        let toggle = matches!(
            &a,
            Cmd::Set("theme" | "font" | "mode" | "goal" | "interval", _)
                | Cmd::Tutor(crate::tutor::Command::Scope(_) | crate::tutor::Command::Task(_))
        );
        let id = self.serial.get();
        self.serial.set(id + 1);
        let label = label.into();
        let title = (!resume && matches!(a, Cmd::File(_)))
            || (matches!(a, Cmd::Jump(_)) && label.starts_with("Page "));
        // Keep document titles, model names and quiz answers verbatim.
        let (glyph, trailing, caption) = match label.as_str() {
            s if matches!(a, Cmd::Section("Sort" | "Page")) => (
                Some(
                    if matches!(a, Cmd::Section(key) if self.section == Some(key)) {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    },
                ),
                true,
                s,
            ),
            s if matches!(a, Cmd::GotIt) && s.starts_with("Undo") => (Some("check"), false, s),
            s if resume => (Some("play"), false, s),
            s if item && !matches!(a, Cmd::Jump(_)) => (None, false, s),
            "+" => (Some("plus"), false, ""),
            "−" => (Some("minus"), false, ""),
            s if s.starts_with('←') => (
                Some("arrow-left"),
                false,
                s.trim_start_matches('←').trim_start(),
            ),
            s if s.ends_with('→') && !title => (
                Some("arrow-right"),
                true,
                s.trim_end_matches('→').trim_end(),
            ),
            s if s.starts_with("Back to ") => (Some("arrow-left"), false, s),
            s => (command_icon(&a), matches!(a, Cmd::Page(1)), s),
        };
        let glyph_color = if active { fg } else { PALETTES[self.s.theme].5 };
        let mut button = rune::row()
            .key(if matches!(a, Cmd::Phone(crate::phone::Control::Open)) {
                "pair-phone".to_string()
            } else {
                format!("control-{id}")
            })
            .items_center()
            .gap(8.)
            .radius(if item {
                12.
            } else if toggle && !active {
                9.
            } else {
                26.
            })
            .px(if toggle || glyph.is_some() { 12. } else { 16. })
            .py(8.)
            .min_h(42.)
            .border(if outlined { 2. } else { 1. }, rgb(edge))
            .fill(rgb(normal))
            .hover_border(rgb(outline))
            .hover_fill(rgb(hover))
            .press_fill(rgb(pressed))
            .press_border(rgb(outline));
        if title {
            button = button.w_full().min_w(0.)
        } else {
            button = button.justify_center()
        }
        if matches!(a, Cmd::Tutor(crate::tutor::Command::Selection)) {
            button = button.keeps_text_selection()
        }
        if let Some(name) = glyph.filter(|_| !trailing) {
            button = button.child(icon(name, glyph_color, 18.))
        }
        if !caption.is_empty() {
            let size = if item { 16. } else { 14. };
            button = button.child(
                text(caption, size, fg)
                    .font(TextStyle::new(size, 600.).lh(23.))
                    .min_w(0.),
            )
        }
        if let Some(name) = glyph.filter(|_| trailing) {
            button = button.child(icon(name, glyph_color, 18.))
        }
        control(button, label, a)
    }
    fn section_button(&self, _cx: &Cx<Self>, title: &'static str, detail: &str) -> El {
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let expanded = self.section == Some(title);
        control(
            rune::row()
                .key(title)
                .items_center()
                .gap(8.)
                .radius(10.)
                .px(12.)
                .py(8.)
                .min_h(48.)
                .fill(rgb(soft))
                .border(1., rgb(accent))
                .hover_fill(rgb(TINT[self.s.theme]))
                .child(
                    text(title, 17., ink)
                        .font(TextStyle::new(17., 600.))
                        .grow(1.),
                )
                .child(text(detail, 15., muted))
                .child(icon(
                    if expanded {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    },
                    accent,
                    20.,
                )),
            title,
            Cmd::Section(title),
        )
    }
    fn got_it(&self, cx: &Cx<Self>) -> El {
        let j = &self.book.as_ref().unwrap().journal;
        let marked = j.understood.contains(&j.at);
        let label = format!("{} · {}", if marked {"Undo"} else {"Got it"}, j.understood.len());
        let button = self.btn(cx,label,Cmd::GotIt,false).key("got-it");
        if marked {button.label("Undo Got it for this idea")} else {button}
    }

    fn idea_cue(&self, previous:&Passage, current:&Passage) -> El {
        let (_,_,_,_,_,accent,soft)=PALETTES[self.s.theme];
        let label=if let Some(term)=shared_idea(&previous.text,&current.text){
            format!("Shared idea · {term}")
        }else{
            format!("Last idea · {}",shorten(&previous.text.split_whitespace().collect::<Vec<_>>().join(" "),72))
        };
        let label=if self.s.explainer.model().is_empty(){label}else{format!("AI recap · {label}")};
        control(rune::row().key("idea-cue").items_center().gap(6.).py(8.).px(12.).min_h(40.)
            .radius(16.).hover_fill(rgb(soft))
            .child(text(&label,15.,accent).min_w(0.).truncate())
            .child(icon("chevron-right",accent,16.).shrink_by(0.)),
            format!("{label}. Open recap"), Cmd::Show(Panel::Recap))
    }

    fn settings(&self, cx: &Cx<Self>) -> El {
        use Cmd::*;
        let (_, _, _, ink, muted, _, _) = PALETTES[self.s.theme];
        let s = &self.s;
        let mut settings = col().child(text("Settings", 28., ink));
        for (title, detail) in [
            ("Theme", PALETTES[s.theme].0.to_string()),
            (
                "Text and spacing",
                format!("{} · {} px", FONTS[s.font], s.size),
            ),
            (
                "Reading mode",
                ["Guided", "Quiet", "Clue hunt", "Focus"][s.mode].to_string(),
            ),
            ("Pacing", format!("{} words per minute", s.wpm)),
        ] {
            if self.section.is_none() || self.section == Some(title) {
                settings = settings.child(self.section_button(cx, title, &detail));
            }
        }
        if self.section.is_none() {
            let model = s.explainer.model();
            return settings
                .child(row().child(self.btn(cx, "Models", Tutor(crate::tutor::Command::Models), false).key("settings-models"))
                    .child(text(if model.is_empty() {"Choose a provider and model"} else {model},15.,muted).min_w(0.).grow(1.).truncate()))
                .child(row().child(self.btn(cx, "Reset appearance", Reset, false)));
        }
        if self.section == Some("Theme") {
            let mut groups = row().items_start();
            for light in [true, false] {
                let mut column = col().gap(4.).grow(1.).min_w(0.).min_w(170.).child(text(
                    if light { "Light" } else { "Dark" },
                    15.,
                    muted,
                ));
                // Display paired variants first so light and dark previews line up.
                for i in (5..PALETTES.len()).chain(0..5) {
                    let (name, paper, _, fg, _, color, _) = PALETTES[i];
                    if light_theme(i) != light {
                        continue;
                    }
                    let selected = s.theme == i;
                    let label = name
                        .strip_suffix(" Light")
                        .or_else(|| name.strip_suffix(" Dark"))
                        .unwrap_or(name);
                    column = column.child(
                        row()
                            .key(format!("theme-{i}"))
                            .focusable(true)
                            .cursor(rune::Cursor::Pointer)
                            .radius(10.)
                            .px(12.)
                            .py(8.)
                            .fill(rgb(paper))
                            .border(2., rgb(if selected { color } else { paper }))
                            .hover_border(rgb(fg))
                            .child(rune::row().radius(32.).size(16., 16.).fill(rgb(color)))
                            .child(text(label, 15., fg).grow(1.).min_w(0.))
                            .when(selected, |d| d.child(icon("check", color, 18.)))
                            .on_press(move |r: &mut Reader, cx: &mut Tx| {
                                r.action(Set("theme", i as i32), cx)
                            }),
                    );
                }
                groups = groups.child(column);
            }
            return settings.child(groups).child(text(
                "Blue uses one hue. High Contrast gives controls stronger outlines.",
                14.,
                muted,
            ));
        }
        let mut fonts = row().gap(4.);
        for (i, f) in FONTS.iter().enumerate() {
            fonts = fonts.child(self.btn(cx, *f, Set("font", i as i32), i == s.font))
        }
        let mut modes = row().gap(4.);
        for (i, t) in ["Guided", "Quiet", "Clue hunt", "Focus"].iter().enumerate() {
            modes = modes.child(self.btn(cx, *t, Set("mode", i as i32), i == s.mode))
        }
        let description = match s.mode {
            0 => "Keep earlier ideas and related passages within reach.",
            1 => "Read with fewer controls on screen.",
            2 => "Reconstruct a missing word from the passage.",
            _ => "Keep reading without pauses, or choose when to stop for recall.",
        };
        if self.section == Some("Reading mode") {
            let mut body = settings.child(modes).child(text(description, 15., muted));
            if s.mode == 3 {
                let mut interval = row().gap(4.).child(text("Recall", 15., muted).mr(8.));
                for (n, label) in [
                    (0, "On demand"),
                    (1, "1 passage"),
                    (3, "3 passages"),
                    (5, "5 passages"),
                ] {
                    interval = interval.child(self.btn(
                        cx,
                        label,
                        Set("interval", n),
                        s.interval == n as usize,
                    ));
                }
                body = body.child(interval);
            } else {
                body = body.child(row().child(self.btn(
                    cx,
                    if s.prev {
                        "Previous passage on"
                    } else {
                        "Previous passage off"
                    },
                    TogglePrev,
                    s.prev,
                )));
            }
            if s.mode == 2 {
                let mut goals = row()
                    .gap(4.)
                    .child(text("Clues per round", 15., muted).mr(8.));
                for n in [1, 3, 5, 8] {
                    goals = goals.child(self.btn(
                        cx,
                        n.to_string(),
                        Set("goal", n),
                        n as usize == s.goal,
                    ))
                }
                body = body.child(goals);
            }
            return body;
        }
        let pacing = self.section == Some("Pacing");
        let mut body = settings;
        if !pacing {
            body = body.child(fonts);
        }
        for (name, label, diff) in [
            ("size", format!("Text size  {} px", s.size), 2),
            (
                "line",
                format!("Line height  {:.1}", s.space as f32 / 10.),
                1,
            ),
            ("width", format!("Column  {} px", s.width), 50),
            ("speed", format!("Voice speed  {:+}", s.speed), 1),
            ("wpm", format!("Word pace  {} wpm", s.wpm), 25),
        ] {
            if matches!(name, "speed" | "wpm") != pacing {
                continue;
            }
            body = body.child(
                row()
                    .child(text(label, 15., ink).w(200.))
                    .child(self.btn(cx, "−", Set(name, -diff), false))
                    .child(self.btn(cx, "+", Set(name, diff), false)),
            )
        }
        if pacing {
            return body.child(text(
                "Voice speed affects Listen. Word pace affects One word.",
                15.,
                muted,
            ));
        }
        let sample = self
            .book
            .as_ref()
            .map(|book| book.current())
            .filter(|passage| !passage.blank)
            .map(|passage| shorten(&passage.text, 180))
            .unwrap_or_else(|| "Pause, look back, and return to the same thought.".into());
        body.child(text("Text preview", 15., muted))
            .child(self.passage(&sample, ink))
    }
    fn passage(&self, t: &str, ink: u32) -> El {
        self.passage_at_width(t, ink, 320.)
    }
    fn passage_at_width(&self, t: &str, ink: u32, width: f32) -> El {
        let n = self.s.size as f32;
        if let Some(math) = self.typeset(t, ink, n, width) {
            return math;
        }
        text(t, n, ink).min_w(0.).font(
            TextStyle::new(n, 400.)
                .family(rune::Family::Named(FONTS[self.s.font]))
                .lh(n * self.s.space as f32 / 10.),
        )
    }
    fn display(&self, cx: &Cx<Self>, width: f32) -> El {
        use Cmd::*;
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let mut body = col().w(width);
        if self.busy {
            return body.child(text("Working locally", 25., accent)).child(text(
                "The original PDF stays on this computer.",
                16.,
                muted,
            ));
        }
        if matches!(
            self.panel,
            Panel::Settings
                | Panel::More
                | Panel::Source
                | Panel::Notes
                | Panel::Find
                | Panel::Export
                | Panel::Recent
                | Panel::Library
        ) && let Some(book) = &self.book
        {
            let p = book.current();
            let snippet = if p.printed() {
                "Original PDF".to_string()
            } else {
                shorten(&p.text, 94)
            };
            body = body.child(text(
                format!("Page {}   ·   {snippet}", p.page + 1),
                15.,
                muted,
            ));
        }
        if matches!(self.panel,Panel::Models|Panel::Providers) {
            return body.child(self.tutor_view(cx,width));
        }
        if self.panel == Panel::Settings {
            return body.child(self.settings(cx));
        }
        if self.panel == Panel::Password {
            return body
                .child(text("Document password", 28., ink))
                .child(text(
                    "Type the password and press Enter. It is kept in memory only.",
                    16.,
                    muted,
                ))
                .child(self.edit_field(cx))
                .child(self.btn(cx, "Unlock", Go, true));
        }
        if self.panel == Panel::Library {
            return body.child(self.library_view(cx, width));
        }
        if self.book.is_none() || self.panel == Panel::Recent {
            if self.removed.is_some() {
                body = body.child(
                    row()
                        .justify_between()
                        .child(text(
                            "Removed from recent papers. Your PDF and notes are saved.",
                            14.,
                            muted,
                        ))
                        .child(self.btn(cx, "Undo", UndoRecent, false)),
                );
            }
            if self.panel == Panel::Recent {
                body = body.child(text("Recent papers", 28., ink));
                if self.s.recent.is_empty() {
                    body = body.child(text("No recent papers yet.", 16., muted));
                }
            } else {
                let mut card = col()
                    .w_full()
                    .padding(24.)
                    .radius(28.)
                    .fill(rgb(TINT[self.s.theme]));
                if let Some(path) = self.s.recent.first() {
                    let title = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    card = card
                        .child(
                            row()
                                .justify_between()
                                .child(
                                    text("Continue reading", 16., accent)
                                        .font(TextStyle::new(16., 600.)),
                                )
                                .child(self.remove_recent_button(cx, path, 0)),
                        )
                        .child(
                            text(&title, if width < 760. { 23. } else { 26. }, ink)
                                .font(
                                    TextStyle::new(if width < 760. { 23. } else { 26. }, 700.)
                                        .lh(34.),
                                )
                                .w_full()
                                .truncate()
                                .key("latest-title")
                                .label(title.clone()),
                        );
                    if let Some(place) = self.s.recent_places.get(path) {
                        card = card.child(metadata(place.label(), 14., muted));
                    }
                    card = card.child(
                        row()
                            .mt(8.)
                            .child(self.btn(cx, "Resume", File(path.clone()), true))
                            .child(self.btn(cx, "Open PDF", Open, false)),
                    );
                } else {
                    card = card
                        .child(text("Choose a paper", 28., ink))
                        .child(row().child(self.btn(cx, "Open PDF", Open, true)));
                }
                body = body.child(card);
            }
            let home = self.panel != Panel::Recent;
            if !home && self.book.is_some() {
                body = body.child(row().child(self.btn(
                    cx,
                    "Open PDF",
                    Open,
                    self.s.recent.is_empty(),
                )));
            }
            if !self.s.recent.is_empty() {
                if home && self.s.recent.len() == 1 {
                    body = body.child(row().w_full().justify_end().child(self.btn(
                        cx,
                        "Recent papers",
                        Show(Panel::Recent),
                        false,
                    )));
                } else if home {
                    body = body.child(
                        row()
                            .w_full()
                            .justify_between()
                            .mt(8.)
                            .child(
                                text("Other recent papers", 18., ink)
                                    .font(TextStyle::new(16., 600.)),
                            )
                            .child(self.btn(cx, "View all", Show(Panel::Recent), false)),
                    );
                }
                for (index, path) in self
                    .s
                    .recent
                    .iter()
                    .enumerate()
                    .skip(usize::from(home))
                    .take(if home { 3 } else { self.s.recent.len() })
                {
                    let same = self.book.as_ref().is_some_and(|b| b.path == *path);
                    let action = if same {
                        Show(Panel::Read)
                    } else {
                        File(path.clone())
                    };
                    let full = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let mut title = col().gap(4.).min_w(0.).grow(1.).min_w(0.).child(
                        text(&full, 17., ink)
                            // Account for both actions, row padding and the open indicator
                            // before Rune measures the ellipsis inside this flexible row.
                            .w(width - if same { 162. } else { 114. })
                            .truncate(),
                    );
                    if let Some(place) = self.s.recent_places.get(path) {
                        title = title.child(metadata(place.label(), 14., muted));
                    }
                    body = body.child(
                        rune::row()
                            .items_center()
                            .gap(8.)
                            .w_full()
                            .pr(8.)
                            .radius(18.)
                            .fill(rgb(PALETTES[self.s.theme].2))
                            .child(
                                rune::row()
                                    .items_center()
                                    .gap(8.)
                                    .key(format!("recent-{index}"))
                                    .grow(1.)
                                    .min_w(0.)
                                    .min_w(0.)
                                    .padding(16.)
                                    .radius(18.)
                                    .focusable(true)
                                    .cursor(rune::Cursor::Pointer)
                                    .hover_fill(rgb(soft))
                                    .label(full.clone())
                                    .child(title)
                                    .when(same, |d| d.child(text("Open", 14., accent)))
                                    .child(icon("chevron-right", accent, 18.))
                                    .on_press(move |r: &mut Reader, cx: &mut Tx| {
                                        r.action(action.clone(), cx)
                                    }),
                            )
                            .child(self.remove_recent_button(cx, path, index)),
                    );
                }
                if !home {
                    body = body.child(
                        row()
                            .child(self.btn(cx, "Clear recent list", Forget, false))
                            .child(text("Keeps saved places and notes.", 14., muted)),
                    );
                }
            }
            return body;
        }
        let b = self.book.as_ref().unwrap();
        let j = &b.journal;
        let i = j.at;
        let p = b.current();
        if self.panel == Panel::Contents {
            return self.contents(width);
        }
        if self.panel == Panel::Map {
            return self.page_picker(cx, width);
        }
        if self.panel == Panel::More {
            let group = |_: &str| col().gap(4.);
            let tint = TINT[self.s.theme];
            let surface = PALETTES[self.s.theme].2;
            let stacked = self.section.is_some();
            let entry = |label: &str, action: Cmd| {
                let text_only = matches!(&action, Tutor(crate::tutor::Command::Open));
                let glyph = match &action {
                    Speak if self.speech.is_some() => "pause",
                    Reveal => "eye",
                    Jump(_) => "book-open",
                    _ => command_icon(&action).unwrap_or("list"),
                };
                let id = self.serial.get();
                self.serial.set(id + 1);
                rune::row()
                    .key(format!("control-{id}"))
                    .w_full()
                    .focusable(true)
                    .cursor(rune::Cursor::Pointer)
                    .px(12.)
                    .py(8.)
                    .radius(10.)
                    .fill(rgb(soft))
                    .hover_fill(rgb(tint))
                    .press_fill(rgb(surface))
                    .on_press(move |v: &mut Reader, cx: &mut Tx| v.action(action.clone(), cx))
                    .items_center()
                    .when(stacked, |d| d.justify_center())
                    .child(
                        rune::row()
                            .items_center()
                            .gap(12.)
                            .when(stacked, |d| d.w(208.))
                            .when(text_only, |d| d.child(rune::row().size(18., 18.)))
                            .when(!text_only, |d| d.child(icon(glyph, accent, 18.)))
                            .child(text(label, 15., ink).when(stacked, |d| d.grow(1.).min_w(0.))),
                    )
            };
            let mut reading = if p.printed() {
                group("Reading")
                    .child(entry("OCR this page", Ocr(false)))
                    .child(entry("OCR empty pages", Ocr(true)))
            } else {
                group("Reading")
                    .child(entry("I'm lost   H", Show(Panel::Help)))
                    .child(entry("Break it down   D", Show(Panel::Split)))
                    .when(self.s.mode == 3 && self.s.interval == 0, |r| {
                        r.child(entry("Recall this passage", Show(Panel::Recall)))
                    })
                    .child(entry(
                        "Quick check   Q",
                        Tutor(crate::tutor::Command::Check),
                    ))
                    .child(entry("Reread   R", Restart))
                    .child(entry(
                        if self.speech.is_some() {
                            "Stop voice"
                        } else {
                            "Listen"
                        },
                        Speak,
                    ))
                    .child(entry("One word", Show(Panel::Pace)))
            };
            if let Some(previous) = b.ps[..i]
                .iter()
                .rev()
                .find(|q| !q.printed() && q.text != q.heading)
            {
                reading = reading.child(entry(
                    if self.visible {
                        "Hide previous idea"
                    } else {
                        "Previous idea"
                    },
                    Reveal,
                ));
                if self.visible {
                    body = body.child(
                        col()
                            .fill(rgb(soft))
                            .radius(16.)
                            .padding(12.)
                            .child(text(
                                format!("Previous idea   ·   Page {}", previous.page + 1),
                                15.,
                                accent,
                            ))
                            .child(self.passage(&previous.text, ink)),
                    );
                }
            }
            if self.s.mode == 1 && !p.printed() {
                reading = reading.child(if b.diagram().is_some() {
                    entry("Explain figure   E", Tutor(crate::tutor::Command::Diagram))
                } else {
                    entry("Explain   E", Tutor(crate::tutor::Command::Open))
                });
            }
            if self.return_at.is_some() {
                reading = reading.child(entry("Return to place", Return));
            }
            if self.s.mode != 3 && !p.printed() {
                reading = reading.child(entry(
                    if j.pin.is_some() {
                        "Release pin"
                    } else {
                        "Pin passage"
                    },
                    Pin,
                ));
            }
            let mut paper = group("Paper")
                .child(entry("Save place   Ctrl+S", SavePlace))
                .child(entry("Source", Show(Panel::Source)))
                .child(entry("Pages", Show(Panel::Map)))
                .child(entry("Find   Ctrl+F", Show(Panel::Find)))
                .child(entry(
                    if j.marks.contains(&i) {
                        "Remove bookmark"
                    } else {
                        "Bookmark   B"
                    },
                    Bookmark,
                ))
                .child(entry("Write note   N", Show(Panel::Note)))
                .child(entry("Annotations & notes", Show(Panel::Notes)))
                .child(entry("Export", Show(Panel::Export)));
            if let Some(start) = abstract_start(&b.ps).filter(|&start| start != i) {
                paper = paper.child(entry("Go to abstract", Jump(start)));
            }
            if !stacked {
                body = body.child(
                    row()
                        .child(self.btn(cx, "Home", Home, false))
                        .child(self.btn(cx, "Open PDF   Ctrl+O", Open, true)),
                );
            }
            for (title, detail, options) in [
                (
                    "Reading",
                    if p.blank {
                        "Extract text"
                    } else {
                        "Recap, listen, recall"
                    },
                    reading,
                ),
                ("Paper", "Save place, pages, search, notes, export", paper),
            ] {
                if self.section.is_none() || self.section == Some(title) {
                    body = body.child(self.section_button(cx, title, detail));
                    if self.section.is_some() {
                        return body.child(options);
                    }
                }
            }
            return body.child(
                row()
                    .child(self.btn(cx, "Library", Library, false))
                    .child(self.btn(cx, "Recent", Show(Panel::Recent), false))
                    .child(self.btn(cx, "Settings", Show(Panel::Settings), false)),
            );
        }
        if matches!(
            self.panel,
            Panel::Explain
        ) {
            return body.child(self.tutor_view(cx, width));
        }
        if self.panel == Panel::Recall {
            return self.recall_view(cx, width);
        }
        let label = format!(
            "PAGE {} / {}{}",
            p.page + 1,
            b.raw.len(),
            if j.ocr.contains_key(&p.page) {
                "    ·    OCR"
            } else {
                ""
            }
        );
        let nav = |k: usize| {
            self.btn(
                cx,
                format!("Page {}   {}", b.ps[k].page + 1, shorten(&b.ps[k].text, 75)),
                Jump(k),
                false,
            )
        };
        let heading_key = pages::header_key(&p.heading);
        let show_heading = !heading_key.is_empty()
            && !needs_original(&p.heading)
            && p.heading != p.text
            && heading_key != pages::header_key(&b.title)
            && !pages::running_titles(&b.ps).contains(&heading_key);
        body = body.child(
            row()
                .justify_center()
                .gap(16.)
                .when(show_heading, |d| {
                    d.child(text(shorten(&p.heading, 55), 24., accent).align(rune::Align::Center))
                })
                .child(metadata(label, 14., muted)),
        );
        match self.panel{
 Panel::Split=>{
 let parts=phrases(&p.text);
 body=body.child(metadata(format!("Part {} of {}",self.word+1,parts.len()),16.,accent));
 for (n,part) in parts.iter().enumerate().take(self.word+1){
 body=body.child(changing_text(cx,if n==self.word{self.passage(part,ink).border_sides([0.,0.,0.,4.],rgb(accent)).pl(16.)}else{text(part,17.,muted)},format!("part-{n}")))
 }
 body=body.child(row().child(self.btn(cx,"← Back",Next(-1),false)).child(self.btn(cx,if self.word+1==parts.len(){"Full sentence →"}else{"Next part →"},Next(1),true)).child(self.btn(cx,"Explain this part   E",Tutor(crate::tutor::Command::Open),false)).child(self.btn(cx,"Find a term",Show(Panel::Find),false)));
 }
 Panel::Recap=>{
 body=body.child(text("Recap",26.,ink).key("recap-heading"));
 let t=&self.tutor;
 if t.cancel.is_some(){
 body=body.child(text("Connecting the two ideas…",18.,muted));
 }else if !t.answer.trim().is_empty(){
 let mut parts=t.answer.split("|||").map(str::trim).filter(|x|!x.is_empty());
 let first=parts.next().unwrap_or_default();
 let second=parts.next();
 if second.is_some(){
 body=body.child(metadata("Earlier",15.,accent)).child(self.passage_at_width(first,muted,width));
 }
 body=body.child(metadata("Now",15.,accent)).child(self.passage_at_width(second.unwrap_or(first),ink,width));
 }else{
 let reason=if self.s.explainer.model().is_empty(){"Choose a model in Settings for a short summary."}else if !t.error.is_empty(){t.error.as_str()}else{"Summary unavailable. Here’s the original wording."};
 body=body.child(text(reason,16.,muted));
 if let Some(index)=j.prior_idea(&b.ps).or_else(||(0..i).rev().find(|&k|!b.ps[k].printed()&&!b.ps[k].blank)){
 body=body.child(metadata("Earlier",15.,accent)).child(text(shorten(&b.ps[index].text,160),18.,muted));
 }
 body=body.child(metadata("Now",15.,accent)).child(text(shorten(&p.text,160),18.,ink));
 if !self.s.explainer.model().is_empty(){
 body=body.child(self.btn(cx,"Try again",Show(Panel::Recap),false));
 }
 }
 }
 Panel::Read=>{
 if p.printed() {
 return body.child(self.printed_view(cx,width));
 }
 if i==0 && self.s.mode!=3{
 if let Some(k)=b.ps.iter().take(150).position(|x|x.text.to_lowercase().starts_with("abstract")||x.text.to_lowercase().starts_with("introduction")){
 if k>0{body=body.child(self.btn(cx,format!("Start at {} →",shorten(&b.ps[k].text,30)),Jump(k),false))}
 }
 }

 let selecting=self.selected_passage().is_some() && !self.passage_selection.dragging;
 let explain=||if selecting{self.btn(cx,"Explain selection   E",Tutor(crate::tutor::Command::Selection),false)}else{self.btn(cx,"Explain   E",Tutor(crate::tutor::Command::Open),false)};
 if !selecting && let Some(index)=j.prior_idea(&b.ps){
 body=body.child(self.idea_cue(&b.ps[index],p));
 }
 let recap=||self.btn(cx,if self.s.explainer.model().is_empty(){"Recap"}else{"AI recap"},Show(Panel::Recap),false).key("recap-button");
 let label_only=b.diagram().is_some_and(|d| d.caption.starts_with(p.text.trim()) && p.text.trim().len()<=d.label.len()+2);
 if self.s.mode==3{
 if !label_only{body=body.child(self.selectable_passage(cx, width).w(width).py(12.));}
 if selecting{body=body.child(self.annotation_tools(cx,explain()))}else{body=self.passage_annotations(cx, body)}
 if b.diagram().is_some(){
 body=body.child(self.diagram_view(cx,width,false));
 return body
 }
 if selecting{return body}
 let action = explain();
 return body.child(row().w(width).justify_center().child(action).when(i>0,|r|r.child(recap())).child(self.got_it(cx)))
 }
 if self.s.mode==2{
 let remainder=j.found.len()%self.s.goal;
 body=body.child(row().child(text(format!("ROUND {}    {}",j.found.len()/self.s.goal+1,"◆ ".repeat(remainder)+&"◇ ".repeat(self.s.goal-remainder)),16.,accent)).child(self.btn(cx,"Find a clue",Show(Panel::Challenge),true)));
 }
 if self.s.prev||j.pin.is_some(){
 if let Some(prev)=j.pin.filter(|x|*x!=i).or_else(||if self.s.prev{i.checked_sub(1).filter(|&n|b.ps[n].text.trim()!=p.heading.trim())}else{None}).filter(|&n|!b.ps[n].printed()){
 let previous_size=(self.s.size as f32*0.78).clamp(16.,22.);
 body=body.child(text(if j.pin==Some(prev){"PINNED"}else{"PREVIOUS"},12.,muted))
 .child(text(&b.ps[prev].text,previous_size,muted)
 .font(TextStyle::new(previous_size,400.).family(rune::Family::Named(FONTS[self.s.font])).lh(previous_size*self.s.space as f32/10.)));
 }}
 if !label_only{body=body.child(rune::row().h(2.).fill(rgb(soft))).child(self.selectable_passage(cx, width).border_sides([0.,0.,0.,4.],rgb(accent)).pl(16.));}
 if b.diagram().is_some(){body=body.child(self.diagram_view(cx,width,false))}
 if let Some(note)=j.notes.get(&i){body=body.child(text(format!("My note   ·   {note}"),16.,ink).fill(rgb(soft)).padding(12.).radius(10.))}
 if selecting{return body.child(self.annotation_tools(cx,explain()))}
 body=self.passage_annotations(cx,body);
 if self.s.mode==1 && b.diagram().is_none(){
 body=body.child(row().justify_center().child(self.got_it(cx)));
 }
 if self.s.mode!=1{
 let mut actions=row().justify_center();
 if b.diagram().is_none()||selecting{actions=actions.child(explain())}
 if i>0&&b.diagram().is_none(){actions=actions.child(recap())}
 if b.diagram().is_none(){actions=actions.child(self.got_it(cx))}
 if self.s.mode==0 {
 actions=actions.child(self.btn(cx,if j.pin.is_some(){"Release pin"}else{"Pin passage"},Pin,false));
 }
 body=body.child(actions)
 }
 }
 Panel::Find|Panel::Note=>{
 if self.panel==Panel::Note && self.annotation_draft.is_some(){return body.child(self.annotation_editor(cx))}
 let find=self.panel==Panel::Find;
 body=body.child(text(if find{"Find words or #page"}else{"A note for this passage"},25.,ink))
 .child(text("Ctrl+A selects all. Enter confirms.",15.,muted))
 .child(self.edit_field(cx))
 .child(self.btn(cx,if find{"Go"}else if self.edit.trim().is_empty() && j.notes.contains_key(&i) {"Remove note"}else{"Save note"},Go,true));
 if find&&!self.edit.trim().is_empty(){
 let q=self.edit.trim().to_lowercase();
 if !q.starts_with('#') {
 let mut results=b.ps.iter().enumerate().filter(|(_,item)|item.text.to_lowercase().contains(&q)).peekable();
 if results.peek().is_none(){body=body.child(text("No matches. Try fewer words.",16.,muted))}
 for(n,_)in results.take(30){body=body.child(nav(n))}
 }
 }else if !find{body=body.child(text(&p.text,17.,muted))}
 }
 Panel::Notes=>{
 body=body.child(text("Annotations & notes",25.,ink)).child(self.annotation_list(cx));
 if j.marks.is_empty()&&j.notes.is_empty()&&j.annotations.is_empty(){body=body.child(text("Select text to highlight, bookmark, comment or add a sticky note. Press B or N without a selection to save the whole passage.",16.,muted))}
 for k in 0..b.ps.len(){if j.marks.contains(&k)||j.notes.contains_key(&k){body=body.child(nav(k));if let Some(note)=j.notes.get(&k){body=body.child(text(note,16.,ink))}}}
 }
 Panel::Help=>{
 if let Some(g)=b.guide(){
 body=body.child(text("In plain language",27.,accent)).child(self.passage(&g.gist,ink))
 .child(text(&g.map,18.,ink).fill(rgb(soft)).radius(20.).padding(16.))
 .child(row().child(self.btn(cx,"Quick check",Tutor(crate::tutor::Command::Check),true)).child(self.btn(cx,"Show context",Reveal,false)).child(self.btn(cx,"Back to reading",Show(Panel::Read),false)));
 if !self.visible{return body}
 }else{
 body=body.child(row().child(self.btn(cx,"Build up the idea",Tutor(crate::tutor::Command::Open),false)).child(self.btn(cx,"Quick check",Tutor(crate::tutor::Command::Check),false)));
 }
 body=body.child(text("Pick up the thread",26.,ink)).child(row().child(self.btn(cx,"Return here",Show(Panel::Read),true)).child(self.btn(cx,"One word",Show(Panel::Pace),false)).child(self.btn(cx,"Read aloud",Speak,false)));
 if i>0{body=body.child(text("JUST BEFORE",12.,accent)).child(text(&b.ps[i-1].text,17.,muted))}
 body=body.child(self.passage(&p.text,ink));
 if !self.visible{return body.child(self.btn(cx,"Find earlier mentions",Reveal,false))}
 body=body.child(text("EARLIER PASSAGES WITH SHARED WORDS",13.,accent)).child(text("These are possible connections. Check the wording before relying on one.",14.,muted));
 for (k,terms) in links(&b.ps,i){body=body.child(col().fill(rgb(soft)).padding(16.).radius(10.).child(text(&b.ps[k].text,16.,ink)).child(self.btn(cx,format!("Page {}  ·  {}",b.ps[k].page+1,shorten(&terms,44)),Jump(k),false)))}
 }
 Panel::Source=>{
 body=body.child(row().child(self.btn(cx,"−",Zoom(-150),false)).child(self.btn(cx,"+",Zoom(150),false)).child(self.btn(cx,"OCR this page",Ocr(false),false)).child(self.btn(cx,"OCR empty pages",Ocr(true),false)));
 if j.ocr.contains_key(&p.page){body=body.child(self.btn(cx,"Restore original text layer",UndoOcr,false))}
 if let Some((path,w,h))=&self.preview{
 let page_width=f32::from(width)*self.zoom as f32/800.;
 body=body.child(rune::row().key(format!("page-scroll-{}",p.page)).scroll_x().w(width).shrink_by(0.).child(diagram_view::source_image(path,page_width,page_width* *h as f32/ *w as f32)));
 }
 }
 Panel::Pace=>{
 let words=p.text.split_whitespace().collect::<Vec<_>>();
 let w=words.get(self.word).copied().unwrap_or("");
 body=body.child(metadata(format!("{} / {}   ·   {} wpm",self.word+1,words.len(),self.s.wpm),14.,muted))
 .child(col().padding(32.).radius(14.).fill(rgb(soft)).items_center().child(text(w,(self.s.size+10)as f32,ink).font(TextStyle::new((self.s.size+10)as f32,400.).family(rune::Family::Named(FONTS[self.s.font])))))
 .child(row().child(self.btn(cx,if self.running{"Pause"}else{"Play"},Play,true)).child(self.btn(cx,"Restart",Show(Panel::Pace),false)).child(self.btn(cx,"Slower",Set("wpm",-25),false)).child(self.btn(cx,"Faster",Set("wpm",25),false)));
 if !self.running{body=body.child(text(&p.text,17.,muted))}
 }
 Panel::Challenge=>{
 if let Some((mask,right,wrong))=challenge(&b.ps,i){
 body=body.child(text("Which word did the author use?",24.,ink));
 if self.visible{body=body.child(self.passage(&p.text,ink)).child(self.btn(cx,"Keep reading",Show(Panel::Read),true))}
 else{
 let swap=blake3::hash(p.text.as_bytes()).as_bytes()[0]%2==0;
 let mut r=row();for yes in [swap,!swap]{r=r.child(self.btn(cx,if yes{right.clone()}else{wrong.clone()},Answer(yes),false))}
 body=body.child(self.passage(&mask,ink)).child(r).child(self.btn(cx,"Show me",Reveal,false))
 }
 }else{body=body.child(text("This passage has no word puzzle.",18.,ink))}
 if let Some(n)=((i+1)..b.ps.len()).find(|n|!j.found.contains(n)&&challenge(&b.ps,*n).is_some()){
 body=body.child(self.btn(cx,"Jump to another clue",Jump(n),false))}
 }
 Panel::Export=>{
 body=body.child(text("Create a reading edition",28.,ink))
 .child(text("Save a self-contained HTML file with the full extracted text, your current typography, page numbers, notes, and the original PDF. Open it in a browser to print or save the reading text as PDF.",18.,ink))
 .child(text("This export is unencrypted. It includes private notes and readable text even if the input PDF is password protected. Check OCR, columns, tables and mathematical notation before sharing.",16.,muted))
 .child(self.btn(cx,"Save reading edition…",Export,true))
 }
 _=>{}
 }
        body
    }
}
