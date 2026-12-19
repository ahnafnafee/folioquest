use super::*;
use std::{collections::HashMap, path::PathBuf};

// Keep only dimensions in memory. PNGs belong to the book's temporary folder.
#[derive(Default)]
pub(crate) struct DiagramCache {
    folder: PathBuf,
    loading: Option<PathBuf>,
    sizes: HashMap<PathBuf, Option<(u32, u32)>>,
    expanded: Option<PathBuf>,
    zoom: f32,
    offset: (f32, f32),
    drag: Option<gpui::Point<gpui::Pixels>>,
}

// Keep the image point under the pointer fixed until an edge reaches the frame.
fn anchored_offset(offset: f32, pointer: f32, image: f32, frame: f32, ratio: f32) -> f32 {
    let old_limit = ((image - frame) / 2.).max(0.);
    let new_limit = ((image * ratio - frame) / 2.).max(0.);
    let old = offset.clamp(-old_limit, old_limit);
    (old * ratio + pointer * (1. - ratio)).clamp(-new_limit, new_limit)
}

#[test]
fn wheel_keeps_pointer_anchor_and_respects_edges() {
    let shifted = anchored_offset(0., 180., 800., 800., 1.5);
    assert_eq!(shifted, -90.);
    assert_eq!(anchored_offset(shifted, 180., 1200., 800., 2.), -360.);
    assert_eq!(anchored_offset(-360., 180., 2400., 800., 0.5), shifted);
    assert_eq!(anchored_offset(shifted, 180., 1200., 800., 0.5), 0.);
    assert_eq!(anchored_offset(0., 600., 800., 800., 1.5), -200.);
}

impl Reader {
    fn figure_key(&self) -> Option<PathBuf> {
        let book = self.book.as_ref()?;
        let figure = book.diagram()?;
        let caption_id = blake3::hash(figure.caption.as_bytes());
        Some(
            book.temp
                .path()
                .join(format!("diagram-{}-{caption_id}.png", figure.page)),
        )
    }

    // Do not expose a file to a provider while it is still being written.
    pub(crate) fn diagram_path(&self) -> Option<PathBuf> {
        let path = self.figure_key()?;
        self.diagram_cache.sizes.get(&path)?.as_ref()?;
        Some(path)
    }

    pub(super) fn prepare_diagram(&mut self, cx: &mut Context<Self>) {
        if self.panel != Panel::Read && !(self.panel == Panel::Explain && self.tutor.diagram) {
            return;
        }
        let Some(book) = &self.book else { return };
        let Some(path) = self.figure_key() else {
            self.diagram_cache.expanded = None;
            return;
        };
        let cache = &mut self.diagram_cache;
        if cache.folder != book.temp.path() {
            cache.sizes.clear();
            cache.folder = book.temp.path().to_owned();
        }
        if cache.expanded.as_ref() != Some(&path) {
            cache.expanded = None;
        }
        // Coalesce rapid passage changes instead of queuing every skipped page.
        if cache.loading.is_some() || cache.sizes.contains_key(&path) {
            return;
        }
        let Some(figure) = book.diagram().cloned() else {
            return;
        };
        let bytes = book.data.clone();
        let password = book.password.clone();
        let target = path.clone();
        cache.loading = Some(path.clone());
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let size = figure
                .render(&bytes, &password, &target)
                .ok()
                .filter(|(w, h)| *w > 0 && *h > 0);
            let _ = tx.send_blocking(size);
        });
        cx.spawn(async move |this, cx| {
            let size = rx.recv().await.ok().flatten();
            let _ = this.update(cx, |r, cx| {
                let cache = &mut r.diagram_cache;
                cache.loading = None;
                if path.parent() == Some(cache.folder.as_path()) {
                    cache.sizes.insert(path, size);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn diagram_view(
        &self,
        cx: &Context<Self>,
        width: gpui::Pixels,
        explaining: bool,
    ) -> Div {
        let Some(book) = &self.book else { return div() };
        let Some(figure) = book.diagram() else {
            return div();
        };
        let Some(path) = self.figure_key() else {
            return div();
        };
        let (_, _, _, ink, muted, accent, _) = PALETTES[self.s.theme];
        let mut body = col().w(width).gap_2();
        let label = if explaining {
            "Original image".to_owned()
        } else {
            format!("{}   ·   Page {}", figure.label, figure.page + 1)
        };
        match self.diagram_cache.sizes.get(&path) {
            Some(Some((w, h))) => {
                let ratio = *w as f32 / *h as f32;
                let w = f32::from(width).min(if explaining { 160. } else { 235. } * ratio);
                let cue = if !explaining && figure.page == book.current().page {
                    "Enlarge".to_owned()
                } else {
                    format!("{label}   ·   Enlarge")
                };
                body = body.child(
                    div()
                        .id("diagram-zoom")
                        .flex()
                        .flex_col()
                        .items_center()
                        .w(width)
                        .flex_shrink_0()
                        .gap_1()
                        .cursor_pointer()
                        .child(img(path.clone()).w(px(w)).h(px(w / ratio)).flex_shrink_0())
                        .child(
                            row()
                                .gap_1()
                                .child(icon("maximize-2", accent, 16.))
                                .child(text(cue, 14., accent)),
                        )
                        .on_click(cx.listener(move |r, _, _, cx| {
                            r.diagram_cache.expanded = Some(path.clone());
                            r.lightbox_key("0", cx);
                        })),
                );
            }
            Some(None) => {
                body = body.child(text(
                    format!("{label}   ·   Preview unavailable"),
                    15.,
                    muted,
                ));
                if !explaining {
                    let action = if figure.page == book.current().page {
                        Cmd::Show(Panel::Source)
                    } else {
                        Cmd::Jump(figure.at)
                    };
                    body = body.child(row().justify_center().child(self.btn(
                        cx,
                        "Go to original",
                        action,
                        false,
                    )));
                }
            }
            None => body = body.child(text(format!("Loading {label}…"), 15., muted)),
        }
        if !explaining
            && !figure.caption.is_empty()
            && !book.current().text.contains(&figure.caption)
        {
            body = body.child(text(&figure.caption, 16., ink).text_center());
        }
        if !explaining {
            body = body.child(row().justify_center().child(self.btn(
                cx,
                "Explain image   E",
                Cmd::Tutor(crate::tutor::Command::Diagram),
                false,
            )));
        }
        body
    }
}

impl Reader {
    pub(crate) fn lightbox_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let cache = &mut self.diagram_cache;
        if cache.expanded.is_none() {
            return false;
        }
        let old = cache.zoom;
        match key {
            "escape" => cache.expanded = None,
            "0" => cache.zoom = 1.,
            "+" | "=" | "add" => cache.zoom = (cache.zoom + 0.5).min(4.),
            "-" | "subtract" => cache.zoom = (cache.zoom - 0.5).max(1.),
            _ => return true,
        }
        cache.drag = None;
        if cache.zoom == 1. || old <= 0. {
            cache.offset = (0., 0.)
        } else {
            let scale = cache.zoom / old;
            cache.offset = (cache.offset.0 * scale, cache.offset.1 * scale);
        }
        cx.notify();
        true
    }

    pub(super) fn lightbox(
        &self,
        cx: &Context<Self>,
        viewport: gpui::Size<gpui::Pixels>,
    ) -> Option<Div> {
        use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent, ScrollWheelEvent};
        let cache = &self.diagram_cache;
        let path = cache.expanded.as_ref()?;
        let &(iw, ih) = cache.sizes.get(path)?.as_ref()?;
        let figure = self.book.as_ref()?.diagram()?;
        let (_, _, surface, ink, _, accent, soft) = PALETTES[self.s.theme];
        let frame_w = (f32::from(viewport.width) - 32.).max(1.);
        let frame_h = (f32::from(viewport.height) - 96.).max(1.);
        let scale = (frame_w / iw as f32).min(frame_h / ih as f32) * cache.zoom;
        let (w, h) = (iw as f32 * scale, ih as f32 * scale);
        let (mx, my) = (((w - frame_w) / 2.).max(0.), ((h - frame_h) / 2.).max(0.));
        let x = (frame_w - w) / 2. + cache.offset.0.clamp(-mx, mx);
        let y = (frame_h - h) / 2. + cache.offset.1.clamp(-my, my);
        let control = |symbol: &'static str, key: &'static str, label: &'static str| {
            div()
                .id(symbol)
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .rounded_full()
                .px_3()
                .h(px(42.))
                .bg(rgb(soft))
                .hover(move |s| s.border_1().border_color(rgb(accent)))
                .child(icon(symbol, accent, 20.))
                .when(!label.is_empty(), |d| d.child(text(label, 15., ink)))
                .on_click(cx.listener(move |r, _, _, cx| {
                    r.lightbox_key(key, cx);
                }))
        };
        let toolbar = row()
            .flex_nowrap()
            .absolute()
            .top(px(10.))
            .left(px(16.))
            .w(px(frame_w))
            .h(px(54.))
            .px_3()
            .rounded_full()
            .bg(rgb(surface))
            .child(
                metadata(
                    format!("{}    ·    Page {}", figure.label, figure.page + 1),
                    17.,
                    ink,
                )
                .flex_1(),
            )
            .child(control("zoom-out", "-", ""))
            .child(
                metadata(format!("{:.0}%", cache.zoom * 100.), 16., ink)
                    .w(px(54.))
                    .text_center(),
            )
            .child(control("zoom-in", "+", ""))
            .child(control("rotate-ccw", "0", "Fit"))
            .child(control("x", "escape", "Close"));
        let photo = div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(w))
            .h(px(h))
            .when(cache.zoom > 1., |d| {
                d.cursor(if cache.drag.is_some() {
                    gpui::CursorStyle::ClosedHand
                } else {
                    gpui::CursorStyle::OpenHand
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|r, e: &MouseDownEvent, _, cx| {
                        r.diagram_cache.drag = Some(e.position);
                        cx.notify();
                    }),
                )
            })
            .child(img(path.clone()).size_full());
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .bg(gpui::rgba(0x0c1219ed))
                .on_scroll_wheel(cx.listener(move |r, e: &ScrollWheelEvent, _, cx| {
                    cx.stop_propagation();
                    let dy = f32::from(e.delta.pixel_delta(px(16.)).y);
                    let c = &mut r.diagram_cache;
                    let next = (c.zoom * (dy / 180.).exp()).clamp(1., 4.);
                    if next != c.zoom {
                        let ratio = next / c.zoom;
                        let px = f32::from(e.position.x) - 16. - frame_w / 2.;
                        let py = f32::from(e.position.y) - 80. - frame_h / 2.;
                        c.offset = (
                            anchored_offset(c.offset.0, px, w, frame_w, ratio),
                            anchored_offset(c.offset.1, py, h, frame_h, ratio),
                        );
                        c.zoom = next;
                        cx.notify();
                    }
                }))
                .on_mouse_move(cx.listener(move |r, e: &MouseMoveEvent, _, cx| {
                    let c = &mut r.diagram_cache;
                    if !e.dragging() {
                        c.drag = None;
                        return;
                    }
                    if let Some(last) = c.drag {
                        c.offset.0 = (c.offset.0.clamp(-mx, mx) + f32::from(e.position.x - last.x))
                            .clamp(-mx, mx);
                        c.offset.1 = (c.offset.1.clamp(-my, my) + f32::from(e.position.y - last.y))
                            .clamp(-my, my);
                        c.drag = Some(e.position);
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|r, _, _, cx| {
                        if r.diagram_cache.drag.take().is_some() {
                            cx.notify()
                        }
                    }),
                )
                // Backdrop hit areas exclude the image without occluding its drag or wheel events.
                .children(
                    [
                        (0., 64., frame_w + 32., 16. + y.max(0.)),
                        (
                            0.,
                            80. + (y + h).min(frame_h),
                            frame_w + 32.,
                            16. + y.max(0.),
                        ),
                        (0., 80., 16. + x.max(0.), frame_h),
                        (16. + (x + w).min(frame_w), 80., 16. + x.max(0.), frame_h),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (left, top, width, height))| {
                        div()
                            .id(("lightbox-background", i))
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(width))
                            .h(px(height))
                            .on_click(cx.listener(|r, _, _, cx| {
                                r.lightbox_key("escape", cx);
                            }))
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(16.))
                        .top(px(80.))
                        .w(px(frame_w))
                        .h(px(frame_h))
                        .overflow_hidden()
                        .child(photo),
                )
                .child(toolbar.occlude()),
        )
    }
}
