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
use crate::{Action as Cmd, Panel, Reader, model::*};
use gpui::{AnyElement, Context, Div, KeyDownEvent, Window, div, img, prelude::*, px, rgb};
const TINT: [u32; PALETTES.len()] = [
    0xd2ebd4, 0xc8e3ff, 0xffddc6, 0x333456, 0x253e30, 0xf4e9f6, 0x391d40, 0xddf4ff, 0x142b46,
    0xffffff, 0x000000, 0xd3e7fa, 0x152e48,
];
pub(crate) fn logo_svg(theme: usize, for_gpui: bool) -> String {
    let (_, _, surface, _, _, accent, soft) = PALETTES[theme];
    // GPUI 0.2.2 passes SVG pixels directly to its BGRA texture, unlike PNGs.
    let bgra = |rgb: u32| if for_gpui { rgb.swap_bytes() >> 8 } else { rgb };
    let (surface, accent, soft) = (bgra(surface), bgra(accent), bgra(soft));
    include_str!("../assets/folioquest.svg")
        .replace("#0c5149", &format!("#{accent:06x}"))
        .replace("#fff9e9", &format!("#{surface:06x}"))
        .replace("#b3e7d4", &format!("#{soft:06x}"))
        .replace("#ffbc55", &format!("#{surface:06x}"))
}
pub(crate) fn theme_logo(theme: usize) -> std::sync::Arc<gpui::Image> {
    let svg = logo_svg(theme, true);
    std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Svg,
        svg.into_bytes(),
    ))
}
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
// Keep the same foreground on hover. GPUI can paint the new background
// before it updates inherited text colors.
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
fn home_width(viewport: gpui::Pixels) -> gpui::Pixels {
    px(800.).min(viewport - px(40.))
}

fn panel_geometry(
    viewport: gpui::Pixels,
    requested: i32,
    panel: Panel,
) -> (gpui::Pixels, gpui::Pixels) {
    let inset = if viewport < px(940.) {
        px(20.)
    } else {
        px(32.)
    };
    let width = match panel {
        Panel::Settings | Panel::More | Panel::Library | Panel::Providers | Panel::Models => {
            px(770.)
        }
        _ => px(requested as f32),
    };
    (inset, width.min(viewport - px(40.) - inset - inset))
}

#[test]
fn responsive_panel_matrix() {
    for viewport in [760., 799., 939., 940., 1100., 1440.] {
        let landing = home_width(px(viewport));
        assert!(landing + px(40.) <= px(viewport));
        assert!((px(720.)..=px(800.)).contains(&landing));
        for requested in [460, 770, 1050] {
            for panel in [
                Panel::Read,
                Panel::Recall,
                Panel::Split,
                Panel::Settings,
                Panel::More,
                Panel::Library,
                Panel::Providers,
                Panel::Models,
            ] {
                let (pad, width) = panel_geometry(px(viewport), requested, panel);
                assert!(width + pad + pad + px(40.) <= px(viewport));
                if matches!(panel, Panel::Read | Panel::Recall | Panel::Split) {
                    assert!(width <= px(requested as f32) && width >= px(460.));
                } else {
                    assert!(width >= px(680.));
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
fn icon(name: &'static str, color: u32, size: f32) -> impl IntoElement {
    gpui::svg()
        .path(name)
        .size(px(size))
        .flex_shrink_0()
        .text_color(rgb(color))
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
        Cmd::Library => "book-open",
        Cmd::Home => "house",
        Cmd::Open | Cmd::Folder => "folder-open",
        _ => return None,
    })
}
fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_3().flex_shrink_0()
}
fn metadata(t: impl Into<String>, n: f32, ink: u32) -> Div {
    text(t, n, ink).font_family("Google Sans Mono")
}
fn text(t: impl Into<String>, n: f32, ink: u32) -> Div {
    div()
        .when(n >= 24., |d| d.font_weight(gpui::FontWeight::BOLD))
        .text_size(px(n))
        .line_height(px(n * 1.48))
        .text_color(rgb(ink))
        .child(Into::<String>::into(t))
}
struct Hint(String, usize);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (_, _, surface, ink, _, accent, _) = PALETTES[self.1];
        text(&self.0, 14., ink)
            .max_w(px(460.))
            .p_2()
            .rounded_lg()
            .bg(rgb(surface))
            .border_1()
            .border_color(rgb(accent))
    }
}

impl Reader {
    fn remove_recent_button(
        &self,
        cx: &Context<Self>,
        path: &std::path::Path,
        index: usize,
    ) -> impl IntoElement + use<> {
        let theme = self.s.theme;
        let path = path.to_owned();
        let (_, _, _, ink, muted, _, soft) = PALETTES[theme];
        row()
            .id(("remove-recent", index))
            .size(px(36.))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .child(icon("x", muted, 17.))
            .hover(move |d| d.bg(rgb(soft)).border_1().border_color(rgb(ink)))
            .tooltip(move |_, cx| {
                cx.new(|_| Hint("Remove from recent papers".into(), theme))
                    .into()
            })
            .on_click(cx.listener(move |r, _, _, cx| r.action(Cmd::RemoveRecent(path.clone()), cx)))
    }
    fn btn(
        &self,
        cx: &Context<Self>,
        label: impl Into<String>,
        a: Cmd,
        active: bool,
    ) -> AnyElement {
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
        let content = if let Some(name) = glyph {
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .when(!trailing, |d| d.child(icon(name, glyph_color, 18.)))
                .when(!caption.is_empty(), |d| d.child(caption.to_owned()))
                .when(trailing, |d| d.child(icon(name, glyph_color, 18.)))
                .into_any_element()
        } else {
            label.into_any_element()
        };
        div()
            .id(("control", id))
            .max_w_full()
            .when(title, |d| {
                d.w_full().min_w(px(0.)).flex_shrink_0().whitespace_normal()
            })
            .cursor_pointer()
            .rounded(px(if item {
                12.
            } else if toggle && !active {
                9.
            } else {
                26.
            }))
            .px(if toggle || glyph.is_some() {
                px(12.)
            } else {
                px(16.)
            })
            .py_2()
            .min_h(px(42.))
            .text_size(px(if item { 16. } else { 14. }))
            .line_height(px(23.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .border_1()
            .when(outlined, |d| d.border_2())
            .border_color(rgb(edge))
            .bg(rgb(normal))
            .text_color(rgb(fg))
            .hover(move |s| s.border_color(rgb(outline)).bg(rgb(hover)))
            .active(move |s| s.border_color(rgb(outline)).bg(rgb(pressed)))
            .on_click(cx.listener(move |v, _, _, cx| v.action(a.clone(), cx)))
            .child(content)
            .into_any_element()
    }
    fn section_button(&self, cx: &Context<Self>, title: &'static str, detail: &str) -> AnyElement {
        let (_, _, _, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let hover = TINT[self.s.theme];
        let expanded = self.section == Some(title);
        row()
            .id(title)
            .cursor_pointer()
            .rounded_lg()
            .px_3()
            .py_2()
            .min_h(px(48.))
            .bg(rgb(soft))
            .border_1()
            .border_color(rgb(accent))
            .hover(move |d| d.bg(rgb(hover)))
            .child(
                text(title, 17., ink)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .flex_1(),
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
            ))
            .on_click(cx.listener(move |r, _, _, cx| r.action(Cmd::Section(title), cx)))
            .into_any_element()
    }
    fn settings(&self, cx: &Context<Self>) -> Div {
        use Cmd::*;
        let (_, _, _, ink, muted, _, _) = PALETTES[self.s.theme];
        let s = &self.s;
        let mut settings = col().child(text("Customize", 28., ink));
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
            return settings.child(row().child(self.btn(cx, "Reset appearance", Reset, false)));
        }
        if self.section == Some("Theme") {
            let mut groups = row().items_start();
            for light in [true, false] {
                let mut column = col().gap_1().flex_1().min_w(px(170.)).child(text(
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
                    column =
                        column.child(
                            row()
                                .id(("theme", i))
                                .cursor_pointer()
                                .rounded_lg()
                                .px_3()
                                .py_2()
                                .bg(rgb(paper))
                                .border_2()
                                .border_color(rgb(if selected { color } else { paper }))
                                .hover(move |d| d.border_color(rgb(fg)))
                                .child(div().rounded_full().size(px(16.)).bg(rgb(color)))
                                .child(text(label, 15., fg).flex_1())
                                .when(selected, |d| d.child(icon("check", color, 18.)))
                                .on_click(cx.listener(move |r, _, _, cx| {
                                    r.action(Set("theme", i as i32), cx)
                                })),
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
        let mut fonts = row().gap_1();
        for (i, f) in FONTS.iter().enumerate() {
            fonts = fonts.child(self.btn(cx, *f, Set("font", i as i32), i == s.font))
        }
        let mut modes = row().gap_1();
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
                let mut interval = row().gap_1().child(text("Recall", 15., muted).mr_2());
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
                    .gap_1()
                    .child(text("Clues per round", 15., muted).mr_2());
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
                    .child(text(label, 15., ink).w(px(200.)))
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
    fn passage(&self, t: &str, ink: u32) -> Div {
        text(t, self.s.size as f32, ink)
            .min_w(px(0.))
            .max_w_full()
            .whitespace_normal()
            .font_family(FONTS[self.s.font])
            .font_weight(gpui::FontWeight::NORMAL)
            .flex_shrink_0()
            .line_height(px(self.s.size as f32 * self.s.space as f32 / 10.))
    }
    fn display(&self, cx: &Context<Self>, width: gpui::Pixels) -> Div {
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
            let snippet = if p.blank {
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
            let theme = self.s.theme;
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
                    .p_6()
                    .rounded(px(28.))
                    .bg(rgb(TINT[self.s.theme]));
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
                                        .font_weight(gpui::FontWeight::SEMIBOLD),
                                )
                                .child(self.remove_recent_button(cx, path, 0)),
                        )
                        .child(
                            text(&title, if width < px(760.) { 23. } else { 26. }, ink)
                                .font_weight(gpui::FontWeight::BOLD)
                                .line_height(px(34.))
                                .w_full()
                                .truncate()
                                .id("latest-title")
                                .tooltip(move |_, cx| {
                                    cx.new(|_| Hint(title.clone(), theme)).into()
                                }),
                        );
                    if let Some(place) = self.s.recent_places.get(path) {
                        card = card.child(metadata(place.label(), 14., muted));
                    }
                    card = card.child(
                        row()
                            .mt_2()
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
                            .mt_2()
                            .child(
                                text("Other recent papers", 18., ink)
                                    .font_weight(gpui::FontWeight::SEMIBOLD),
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
                    let mut title = col().gap_1().min_w(px(0.)).flex_1().child(
                        text(&full, 17., ink)
                            // Account for both actions, row padding and the open indicator
                            // before GPUI measures the ellipsis inside this flexible row.
                            .w(width - px(if same { 162. } else { 114. }))
                            .truncate(),
                    );
                    if let Some(place) = self.s.recent_places.get(path) {
                        title = title.child(metadata(place.label(), 14., muted));
                    }
                    body =
                        body.child(
                            row()
                                .w_full()
                                .flex_nowrap()
                                .pr_2()
                                .rounded(px(18.))
                                .bg(rgb(PALETTES[self.s.theme].2))
                                .child(
                                    row()
                                        .id(("recent", index))
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex_nowrap()
                                        .p_4()
                                        .rounded(px(18.))
                                        .cursor_pointer()
                                        .hover(move |d| d.bg(rgb(soft)))
                                        .tooltip(move |_, cx| {
                                            cx.new(|_| Hint(full.clone(), theme)).into()
                                        })
                                        .child(title)
                                        .when(same, |d| d.child(text("Open", 14., accent)))
                                        .child(icon("chevron-right", accent, 18.))
                                        .on_click(cx.listener(move |r, _, _, cx| {
                                            r.action(action.clone(), cx)
                                        })),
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
        if self.panel == Panel::Map {
            return self.page_picker(cx, width);
        }
        if self.panel == Panel::More {
            let group = |_: &str| col().gap_1();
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
                div()
                    .id(("control", id))
                    .w_full()
                    .cursor_pointer()
                    .px_3()
                    .py_2()
                    .rounded(px(10.))
                    .bg(rgb(soft))
                    .hover(move |s| s.bg(rgb(tint)))
                    .active(move |s| s.bg(rgb(surface)))
                    .on_click(cx.listener(move |v, _, _, cx| v.action(action.clone(), cx)))
                    .flex()
                    .items_center()
                    .when(stacked, |d| d.justify_center())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .when(stacked, |d| d.w(px(208.)).max_w_full())
                            .when(text_only, |d| d.child(div().size(px(18.))))
                            .when(!text_only, |d| d.child(icon(glyph, accent, 18.)))
                            .child(text(label, 15., ink).when(stacked, |d| d.flex_1())),
                    )
            };
            let mut reading = if p.blank {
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
                .find(|q| !q.blank && q.text != q.heading)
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
                            .bg(rgb(soft))
                            .rounded(px(16.))
                            .p_3()
                            .child(text(
                                format!("Previous idea   ·   Page {}", previous.page + 1),
                                15.,
                                accent,
                            ))
                            .child(self.passage(&previous.text, ink)),
                    );
                }
            }
            if self.s.mode == 1 && !p.blank {
                reading = reading.child(if b.diagram().is_some() {
                    entry("Explain figure   E", Tutor(crate::tutor::Command::Diagram))
                } else {
                    entry("Explain   E", Tutor(crate::tutor::Command::Open))
                });
            }
            if self.return_at.is_some() {
                reading = reading.child(entry("Return to place", Return));
            }
            if self.s.mode != 3 && !p.blank {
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
                .child(entry("Saved notes", Show(Panel::Notes)))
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
                    .child(self.btn(cx, "Customize", Show(Panel::Settings), false)),
            );
        }
        if matches!(
            self.panel,
            Panel::Explain | Panel::Models | Panel::Providers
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
            && p.heading != p.text
            && heading_key != pages::header_key(&b.title)
            && !pages::running_titles(&b.ps).contains(&heading_key);
        body = body.child(
            row()
                .justify_center()
                .gap_4()
                .when(show_heading, |d| {
                    d.child(text(shorten(&p.heading, 55), 24., accent).text_center())
                })
                .child(metadata(label, 14., muted)),
        );
        match self.panel{
 Panel::Split=>{
 let parts=phrases(&p.text);
 body=body.child(metadata(format!("Part {} of {}",self.word+1,parts.len()),16.,accent));
 for (n,part) in parts.iter().enumerate().take(self.word+1){
 body=body.child(if n==self.word{self.passage(part,ink).border_l_4().border_color(rgb(accent)).pl_4()}else{text(part,17.,muted)})
 }
 body=body.child(row().child(self.btn(cx,"← Back",Next(-1),false)).child(self.btn(cx,if self.word+1==parts.len(){"Full sentence →"}else{"Next part →"},Next(1),true)).child(self.btn(cx,"Explain this part   E",Tutor(crate::tutor::Command::Open),false)).child(self.btn(cx,"Find a term",Show(Panel::Find),false)));
 }
 Panel::Read=>{
 if p.blank {
 return body.child(text("No text was found on this page. Open the original to read it or run OCR.",18.,ink).text_center())
 .child(row().justify_center().child(self.btn(cx,"View original page   Enter",Show(Panel::Source),true)))
 }
 if i==0 && self.s.mode!=3{
 if let Some(k)=b.ps.iter().take(150).position(|x|x.text.to_lowercase().starts_with("abstract")||x.text.to_lowercase().starts_with("introduction")){
 if k>0{body=body.child(self.btn(cx,format!("Start at {} →",shorten(&b.ps[k].text,30)),Jump(k),false))}
 }
 }

 let selecting=self.selected_passage().is_some() && !self.passage_selection.dragging;
 let explain=||if selecting{self.btn(cx,"Explain selection   E",Tutor(crate::tutor::Command::Selection),false)}else{self.btn(cx,"Explain   E",Tutor(crate::tutor::Command::Open),false)};
 let label_only=b.diagram().is_some_and(|d| d.caption.starts_with(p.text.trim()) && p.text.trim().len()<=d.label.len()+2);
 if self.s.mode==3{
 if !label_only{body=body.child(self.selectable_passage(cx).w(width).py_3());}
 if b.diagram().is_some(){if selecting{body=body.child(row().justify_center().child(explain()))}return body.child(self.diagram_view(cx,width,false))}
 let action = explain();
 return body.child(row().w(width).justify_center().child(action))
 }
 if self.s.mode==2{
 let remainder=j.found.len()%self.s.goal;
 body=body.child(row().child(text(format!("ROUND {}    {}",j.found.len()/self.s.goal+1,"◆ ".repeat(remainder)+&"◇ ".repeat(self.s.goal-remainder)),16.,accent)).child(self.btn(cx,"Find a clue",Show(Panel::Challenge),true)));
 }
 if self.s.prev||j.pin.is_some(){
 if let Some(prev)=j.pin.filter(|x|*x!=i).or_else(||if self.s.prev{i.checked_sub(1).filter(|&n|b.ps[n].text.trim()!=p.heading.trim())}else{None}){
 let previous_size=(self.s.size as f32*0.78).clamp(16.,22.);
 body=body.child(text(if j.pin==Some(prev){"PINNED"}else{"PREVIOUS"},12.,muted))
 .child(text(&b.ps[prev].text,previous_size,muted)
 .font_family(FONTS[self.s.font]).font_weight(gpui::FontWeight::NORMAL)
 .line_height(px(previous_size*self.s.space as f32/10.)));
 }}
 if !label_only{body=body.child(div().h(px(2.)).bg(rgb(soft))).child(self.selectable_passage(cx).border_l_4().border_color(rgb(accent)).pl_4());}
 if b.diagram().is_some(){body=body.child(self.diagram_view(cx,width,false))}
 if let Some(note)=j.notes.get(&i){body=body.child(text(format!("My note   ·   {note}"),16.,ink).bg(rgb(soft)).p_3().rounded_lg())}
 if self.s.mode!=1||selecting{
 let mut actions=row().justify_center();
 if b.diagram().is_none()||selecting{actions=actions.child(explain())}
 if self.s.mode==0 {
 actions=actions.child(self.btn(cx,"I'm lost   H",Show(Panel::Help),false)).child(self.btn(cx,if j.pin.is_some(){"Release pin"}else{"Pin passage"},Pin,false));
 }
 body=body.child(actions)
 }
 }
 Panel::Find|Panel::Note=>{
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
 body=body.child(text("Saved places & notes",25.,ink));
 if j.marks.is_empty()&&j.notes.is_empty(){body=body.child(text("While reading, press B to bookmark a passage or N to write a note.",16.,muted))}
 for k in 0..b.ps.len(){if j.marks.contains(&k)||j.notes.contains_key(&k){body=body.child(nav(k));if let Some(note)=j.notes.get(&k){body=body.child(text(note,16.,ink))}}}
 }
 Panel::Help=>{
 if let Some(g)=b.guide(){
 body=body.child(text("In plain language",27.,accent)).child(self.passage(&g.gist,ink))
 .child(text(&g.map,18.,ink).bg(rgb(soft)).rounded(px(20.)).p_4())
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
 for (k,terms) in links(&b.ps,i){body=body.child(col().bg(rgb(soft)).p_4().rounded_lg().child(text(&b.ps[k].text,16.,ink)).child(self.btn(cx,format!("Page {}  ·  {}",b.ps[k].page+1,shorten(&terms,44)),Jump(k),false)))}
 }
 Panel::Source=>{
 body=body.child(row().child(self.btn(cx,"−",Zoom(-150),false)).child(self.btn(cx,"+",Zoom(150),false)).child(self.btn(cx,"OCR this page",Ocr(false),false)).child(self.btn(cx,"OCR empty pages",Ocr(true),false)));
 if j.ocr.contains_key(&p.page){body=body.child(self.btn(cx,"Restore original text layer",UndoOcr,false))}
 if let Some((path,w,h))=&self.preview{
 let page_width=f32::from(width)*self.zoom as f32/800.;
 body=body.child(div().id(("page-scroll",p.page)).overflow_x_scroll().w(width).flex_shrink_0().child(img(path.clone()).flex_shrink_0().w(px(page_width)).h(px(page_width* *h as f32/ *w as f32))));
 }
 }
 Panel::Pace=>{
 let words=p.text.split_whitespace().collect::<Vec<_>>();
 let w=words.get(self.word).copied().unwrap_or("");
 body=body.child(metadata(format!("{} / {}   ·   {} wpm",self.word+1,words.len(),self.s.wpm),14.,muted))
 .child(col().p_8().rounded_xl().bg(rgb(soft)).items_center().child(text(w,(self.s.size+10)as f32,ink).font_family(FONTS[self.s.font])))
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
impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(windows)]
        self.window_icon.sync(window, self.s.theme);
        use Cmd::*;
        self.prepare_diagram(cx);
        self.serial.set(0);
        let (_, bg, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let home = self.book.is_none() && self.panel == Panel::Read;
        let compact = window.viewport_size().width < px(940.);
        let brand = row()
            .child(img(self.logos[self.s.theme].clone()).size(px(32.)))
            .child(
                text("FolioQuest", 19., wordmark(self.s.theme))
                    .font_family("Google Sans")
                    .font_weight(gpui::FontWeight::BOLD)
                    .mr_2(),
            );
        let side = px(160.);
        let brand = brand.when(self.book.is_some(), |d| d.w(side).flex_nowrap());
        let mut head = row().px_3().child(brand.id("home-link").when(
            self.book.is_some() && matches!(self.panel, Panel::Read | Panel::More),
            |d| {
                d.cursor_pointer()
                    .rounded(px(12.))
                    .hover(move |d| d.bg(rgb(soft)))
                    .on_click(cx.listener(|r, _, _, cx| r.action(Home, cx)))
            },
        ));
        let mut foot = row();
        let mut progress = 0.;
        if let Some(b) = &self.book {
            head = head.flex_nowrap().gap_4().child(
                text(shorten(&b.title, if compact { 44 } else { 76 }), 14., muted)
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_center(),
            );
            head = head.child(
                row()
                    .w(side)
                    .justify_end()
                    .when(self.panel == Panel::Read, |d| {
                        d.child(self.btn(cx, "More", Show(Panel::More), false))
                    }),
            );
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
                        metadata(format!("Recall group  {step} / {total}"), 14., muted).mx_2(),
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
        } else {
            head = head.justify_between().child(
                row()
                    .child(self.btn(cx, "Library", Library, self.panel == Panel::Library))
                    .when(!home, |d| {
                        d.child(self.btn(
                            cx,
                            "Recent",
                            Show(Panel::Recent),
                            self.panel == Panel::Recent,
                        ))
                    })
                    .child(self.btn(
                        cx,
                        "Customize",
                        Show(Panel::Settings),
                        self.panel == Panel::Settings,
                    ))
                    .when(!home, |d| d.child(self.btn(cx, "Open PDF", Open, true))),
            );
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
                    "Back to Customize   Esc"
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
        let mut center = col().w_full().items_center().p_5();
        // Let long passages grow beyond the viewport so the first line stays reachable.
        if self.book.is_some()
            && matches!(
                self.panel,
                Panel::Read | Panel::Recall | Panel::Split | Panel::Pace | Panel::Challenge
            )
        {
            center = center.flex_grow().justify_center();
        }
        if !self.status.is_empty() {
            center = center.child(
                text(&self.status, 15., ink)
                    .bg(rgb(soft))
                    .rounded_lg()
                    .p_3(),
            )
        }
        let pos = self.book.as_ref().map(|b| b.journal.at).unwrap_or(0);
        let document = self
            .book
            .as_ref()
            .and_then(|b| b.save_path.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let scroll_id = gpui::SharedString::from(format!(
            "scroll-{document}-{:?}-{pos}-{}-{}",
            self.panel,
            match self.panel {
                Panel::Explain => format!(
                    "{}-{}-{}-{}-{}-{:?}-{}-{:?}",
                    self.s.explainer.task,
                    self.tutor.shown,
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
                Panel::Split => self.word.to_string(),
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
        ));
        // Resolve width before GPUI measures the wrapped passage. Percentage
        // widths with a max-width can undercount lines during flex layout.
        let (inset, width) = if home {
            (px(0.), home_width(window.viewport_size().width))
        } else {
            panel_geometry(window.viewport_size().width, self.s.width, self.panel)
        };
        center = center.child(
            col()
                .p(inset)
                .w(width + inset + inset)
                .rounded(px(40.))
                .bg(rgb(match self.panel {
                    Panel::Read if home => bg,
                    Panel::Read | Panel::Pace | Panel::Split | Panel::Recall | Panel::Challenge => {
                        TINT[self.s.theme]
                    }
                    Panel::Library => bg,
                    _ => surface,
                }))
                .child(self.display(cx, width)),
        );
        let head = head.p_3().flex_shrink_0().bg(rgb(bg));
        let head = if home {
            row()
                .w_full()
                .justify_center()
                .child(head.w(width + px(24.)))
        } else {
            head
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(bg))
            .font_family("Google Sans")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|r, e: &KeyDownEvent, _, cx| r.key(e, cx)))
            .child(head)
            .when(self.book.is_some() && self.panel == Panel::Read, |d| {
                d.child(
                    div()
                        .h(px(4.))
                        .w_full()
                        .bg(rgb(soft))
                        .child(div().h_full().bg(rgb(accent)).w(gpui::relative(progress))),
                )
            })
            .child(
                div()
                    .id(scroll_id)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(center),
            )
            .child(
                col()
                    .items_center()
                    .gap_1()
                    .p_3()
                    .bg(rgb(bg))
                    .child(foot.w_full().justify_center()),
            )
            .relative()
            .children(self.lightbox(cx, window.viewport_size()))
    }
}
