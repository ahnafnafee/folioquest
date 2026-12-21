use super::*;
use rune::{Cursor, Cx, El, Tx, el};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

thread_local! {
    // The lightbox and its thumbnail share a texture. Keep the last original
    // page as well, without retaining every page of a long paper.
    static IMAGES: RefCell<Vec<(PathBuf,rune::Pixels)>> = const { RefCell::new(Vec::new()) };
}

fn decode(path: &Path) -> Option<rune::Pixels> {
    let mut decoder = png::Decoder::new(std::fs::File::open(path).ok()?);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).ok()?;
    bytes.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgb => bytes
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Rgba => bytes,
        _ => return None,
    };
    Some(rune::Pixels::from_rgba(info.width, info.height, rgba))
}

pub(super) fn source_image(path: &Path, width: f32, height: f32) -> El {
    IMAGES.with_borrow_mut(|cache| {
        let pixels = if let Some(i) = cache.iter().position(|(p, _)| p == path) {
            cache.remove(i).1
        } else if let Some(p) = decode(path) {
            p
        } else {
            return text("Image unavailable", 16., 0x765757);
        };
        let image = el().size(width, height).pixels(&pixels);
        cache.insert(0, (path.to_owned(), pixels));
        cache.truncate(2);
        image
    })
}
type Pending = (PathBuf, mpsc::Receiver<Option<(u32, u32)>>);

#[test]
fn pdf_raster_pixels_keep_rgb_and_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("preview.png");
    for (kind, alpha) in [(png::ColorType::Rgb, 255u8), (png::ColorType::Rgba, 127u8)] {
        let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), 1, 1);
        encoder.set_color(kind);
        let mut writer = encoder.write_header().unwrap();
        let expected = [35, 87, 129, alpha];
        let len = if kind == png::ColorType::Rgb { 3 } else { 4 };
        writer.write_image_data(&expected[..len]).unwrap();
        writer.finish().unwrap();
        assert_eq!(decode(&path).unwrap().rgba(), expected);
    }
}

// Keep dimensions keyed by the PNG files in the book's temporary folder.
#[derive(Default)]
pub(crate) struct DiagramCache {
    folder: PathBuf,
    loading: Option<Pending>,
    sizes: HashMap<PathBuf, Option<(u32, u32)>>,
    expanded: Option<PathBuf>,
    zoom: f32,
    offset: (f32, f32),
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
    // A printed passage is local to the reading panel. Keep it distinct from
    // diagram attachments, even when the sentence also references a figure.
    fn printed_key(&self) -> Option<PathBuf> {
        let b = self.book.as_ref()?;
        (self.panel == Panel::Read && b.current().printed()).then(|| {
            b.temp.path().join(format!(
                "printed-{}-{}-{}.png",
                b.current().page,
                b.journal.at,
                blake3::hash(b.current().text.as_bytes())
            ))
        })
    }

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

    pub(crate) fn prepare_diagram(&mut self, tx: &mut Tx) -> bool {
        let cache = &mut self.diagram_cache;
        let mut changed = false;
        if let Some((path, rx)) = cache.loading.take() {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    cache.loading = Some((path, rx));
                    tx.wake_after(Duration::from_millis(16));
                    return false;
                }
                result => {
                    if path.parent() == Some(cache.folder.as_path()) {
                        cache.sizes.insert(path, result.ok().flatten());
                        changed = true;
                    }
                }
            }
        }
        if self.panel != Panel::Read && !(self.panel == Panel::Explain && self.tutor.diagram) {
            cache.expanded = None;
            return changed;
        }
        let printed = self.printed_key();
        let Some(path) = printed.clone().or_else(|| self.figure_key()) else {
            self.diagram_cache.expanded = None;
            return changed;
        };
        let Some(book) = &self.book else {
            return changed;
        };
        let cache = &mut self.diagram_cache;
        if cache.folder != book.temp.path() {
            cache.sizes.clear();
            cache.folder = book.temp.path().to_owned();
        }
        if cache.expanded.as_ref() != Some(&path) {
            cache.expanded = None;
        }
        if cache.sizes.contains_key(&path) {
            return changed;
        }
        let figure = book.diagram().cloned();
        let at = book.journal.at;
        let part = printed.map(|_| book.current().clone());
        let bytes = book.data.clone();
        let password = book.password.clone();
        let (sender, rx) = mpsc::channel();
        cache.loading = Some((path.clone(), rx));
        std::thread::spawn(move || {
            let size = if let Some(part) = part {
                if part.blank || figure.as_ref().is_some_and(|d| d.at == at) {
                    crate::pdf::raster(&bytes, &password, part.page, &path)
                } else {
                    crate::pdf::render_passage(&bytes, &password, part.page, &path, &part.text)
                }
            } else if let Some(figure) = figure {
                figure.render(&bytes, &password, &path)
            } else {
                return;
            }
            .ok()
            .filter(|(w, h)| *w > 0 && *h > 0);
            let _ = sender.send(size);
        });
        tx.wake_after(Duration::from_millis(16));
        changed
    }

    pub(super) fn printed_view(&self, cx: &Cx<Self>, width: f32) -> El {
        let Some(path) = self.printed_key() else {
            return el();
        };
        let (_, _, _, ink, muted, accent, _) = PALETTES[self.s.theme];
        let mut body = col().w(width).items_center().gap(10.);
        match self.diagram_cache.sizes.get(&path) {
            Some(Some((w, h))) => {
                let image_width = width.min(*w as f32);
                body = body.child(
                    rune::col()
                        .key("printed-zoom")
                        .items_center()
                        .gap(8.)
                        .cursor(Cursor::Pointer)
                        .label("Enlarge original text")
                        .child(source_image(
                            &path,
                            image_width,
                            image_width * *h as f32 / *w as f32,
                        ))
                        .child(
                            row()
                                .items_center()
                                .child(icon("maximize-2", accent, 16.))
                                .child(text("Enlarge", 14., accent)),
                        )
                        .on_press(move |r: &mut Reader, tx: &mut Tx| {
                            r.diagram_cache.expanded = Some(path.clone());
                            r.lightbox_key("0", tx);
                        }),
                );
            }
            Some(None) => body = body.child(text("Could not display the printed text.", 16., ink)),
            None => body = body.child(text("Loading original text…", 16., muted)),
        }
        body.child(self.btn(cx, "Original page and OCR", Cmd::Show(Panel::Source), false))
    }

    pub(super) fn diagram_view(&self, cx: &Cx<Self>, width: f32, explaining: bool) -> El {
        let Some(book) = &self.book else { return el() };
        let Some(figure) = book.diagram() else {
            return el();
        };
        let Some(path) = self.figure_key() else {
            return el();
        };
        let (_, _, _, ink, muted, accent, _) = PALETTES[self.s.theme];
        let mut body = col().w(width).gap(8.);
        let label = if explaining {
            "Original image".to_owned()
        } else {
            format!("{}   ·   Page {}", figure.label, figure.page + 1)
        };
        match self.diagram_cache.sizes.get(&path) {
            Some(Some((w, h))) => {
                let ratio = *w as f32 / *h as f32;
                let w = width.min(if explaining { 160. } else { 235. } * ratio);
                let cue = if !explaining && figure.page == book.current().page {
                    "Enlarge".to_owned()
                } else {
                    format!("{label}   ·   Enlarge")
                };
                body = body.child(
                    rune::col()
                        .key("diagram-zoom")
                        .label("Enlarge image")
                        .items_center()
                        .w(width)
                        .gap(4.)
                        .cursor(Cursor::Pointer)
                        .child(source_image(&path, w, w / ratio))
                        .child(
                            rune::row()
                                .items_center()
                                .gap(4.)
                                .child(icon("maximize-2", accent, 16.))
                                .child(text(cue, 14., accent)),
                        )
                        .on_press(move |r: &mut Reader, tx: &mut Tx| {
                            r.diagram_cache.expanded = Some(path.clone());
                            r.lightbox_key("0", tx);
                        }),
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
            && !needs_original(&figure.caption)
            && !book.current().text.contains(&figure.caption)
        {
            body = body.child(text(&figure.caption, 16., ink));
        }
        if !explaining {
            body = body.child(
                row()
                    .justify_center()
                    .child(self.btn(
                        cx,
                        "Explain image   E",
                        Cmd::Tutor(crate::tutor::Command::Diagram),
                        false,
                    ))
                    .when(
                        book.journal.at > 0 && self.selected_passage().is_none(),
                        |r| {
                            r.child(
                                self.btn(cx, if self.s.explainer.model().is_empty() {"Recap"}else{"AI recap"}, Cmd::Show(Panel::Recap), false)
                                    .key("recap-button"),
                            )
                        },
                    )
                    .when(self.selected_passage().is_none(), |r| {
                        r.child(self.got_it(cx))
                    }),
            );
        }
        body
    }
}

impl Reader {
    pub(crate) fn lightbox_key(&mut self, key: &str, _tx: &mut Tx) -> bool {
        let cache = &mut self.diagram_cache;
        if cache.expanded.is_none() {
            return false;
        }
        let old = cache.zoom;
        match key {
            "escape" | "Escape" => cache.expanded = None,
            "0" => cache.zoom = 1.,
            "+" | "=" | "add" => cache.zoom = (cache.zoom + 0.5).min(4.),
            "-" | "subtract" => cache.zoom = (cache.zoom - 0.5).max(1.),
            _ => return true,
        }

        if cache.zoom == 1. || old <= 0. {
            cache.offset = (0., 0.)
        } else {
            let scale = cache.zoom / old;
            cache.offset = (cache.offset.0 * scale, cache.offset.1 * scale);
        }

        true
    }

    pub(super) fn lightbox(&self, _cx: &Cx<Self>, viewport: (f32, f32)) -> Option<El> {
        let cache = &self.diagram_cache;
        let path = cache.expanded.as_ref()?;
        let &(iw, ih) = cache.sizes.get(path)?.as_ref()?;
        let book = self.book.as_ref()?;
        let title = if self.printed_key().as_ref() == Some(path) {
            format!("Original    ·    Page {}", book.current().page + 1)
        } else {
            let figure = book.diagram()?;
            format!("{}    ·    Page {}", figure.label, figure.page + 1)
        };
        let (_, _, surface, ink, _, accent, soft) = PALETTES[self.s.theme];
        let frame_w = (viewport.0 - 32.).max(1.);
        let frame_h = (viewport.1 - 96.).max(1.);
        let scale = (frame_w / iw as f32).min(frame_h / ih as f32) * cache.zoom;
        let (w, h) = (iw as f32 * scale, ih as f32 * scale);
        let (mx, my) = (((w - frame_w) / 2.).max(0.), ((h - frame_h) / 2.).max(0.));
        let x = (frame_w - w) / 2. + cache.offset.0.clamp(-mx, mx);
        let y = (frame_h - h) / 2. + cache.offset.1.clamp(-my, my);
        let control = |symbol: &'static str, key: &'static str, label: &'static str| {
            let mut button = rune::row()
                .key(symbol)
                .cursor(Cursor::Pointer)
                .center()
                .gap(8.)
                .radius(21.)
                .px(12.)
                .h(42.)
                .fill(rgb(soft))
                .hover(rgb(surface))
                .child(icon(symbol, accent, 20.))
                .label(if label.is_empty() { symbol } else { label })
                .on_press(move |r: &mut Reader, tx: &mut Tx| {
                    r.lightbox_key(key, tx);
                });
            if !label.is_empty() {
                button = button.child(text(label, 15., ink));
            }
            button
        };
        let toolbar = rune::row()
            .gap(8.)
            .items_center()
            .absolute(16., 10.)
            .size(frame_w, 54.)
            .px(12.)
            .radius(27.)
            .fill(rgb(surface))
            .hit()
            .child(metadata(title, 17., ink).grow(1.))
            .child(control("zoom-out", "-", ""))
            .child(metadata(format!("{:.0}%", cache.zoom * 100.), 16., ink).w(54.))
            .child(control("zoom-in", "+", ""))
            .child(control("rotate-ccw", "0", "Fit"))
            .child(control("x", "escape", "Close"));
        let photo = source_image(path, w, h).absolute(x, y);
        let mut canvas = el()
            .key("lightbox-canvas")
            .absolute(16., 80.)
            .size(frame_w, frame_h)
            .clip_rounded(0.)
            .child(photo)
            .on_wheel(move |r: &mut Reader, e: rune::WheelEvent, _tx: &mut Tx| {
                let c = &mut r.diagram_cache;
                let next = (c.zoom * (e.dy / 180.).exp()).clamp(1., 4.);
                if next != c.zoom {
                    let ratio = next / c.zoom;
                    c.offset = (
                        anchored_offset(c.offset.0, e.x - frame_w / 2., w, frame_w, ratio),
                        anchored_offset(c.offset.1, e.y - frame_h / 2., h, frame_h, ratio),
                    );
                    c.zoom = next;
                }
                true
            });
        if cache.zoom > 1. {
            canvas = canvas.cursor(Cursor::Grab).on_drag(
                move |r: &mut Reader, d: &mut rune::Drag, _tx: &mut Tx| {
                    let c = &mut r.diagram_cache;
                    if matches!(d.phase, rune::Phase::Down) {
                        d.set_data_xy([c.offset.0.clamp(-mx, mx), c.offset.1.clamp(-my, my)]);
                    }
                    let [start_x, start_y] = d.data_xy();
                    c.offset = (
                        (start_x + d.dx).clamp(-mx, mx),
                        (start_y + d.dy).clamp(-my, my),
                    );
                    if d.cancelled() {
                        c.offset = (start_x, start_y);
                    }
                },
            );
        }
        let mut overlay = el()
            .key("figure-overlay")
            .modal(false, |r: &mut Reader| r.diagram_cache.expanded = None)
            .key_layer(|r: &mut Reader, e, tx| match &e.key {
                rune::Key::Text(key) => r.lightbox_key(key, tx),
                rune::Key::Escape => r.lightbox_key("escape", tx),
                _ => false,
            })
            .absolute(0., 0.)
            .size(viewport.0, viewport.1)
            .hit()
            .fill(rgb(0x0c1219).alpha(0.93))
            .child(canvas);
        for (i, (left, top, width, height)) in [
            (0., 0., viewport.0, 80. + y.max(0.)),
            (0., 80. + (y + h).min(frame_h), viewport.0, 16. + y.max(0.)),
            (0., 80., 16. + x.max(0.), frame_h),
            (16. + (x + w).min(frame_w), 80., 16. + x.max(0.), frame_h),
        ]
        .into_iter()
        .enumerate()
        {
            overlay = overlay.child(
                el().key(format!("dismiss-figure-{i}"))
                    .absolute(left, top)
                    .size(width, height)
                    .wheel_passes_below()
                    .on_press(|r: &mut Reader, tx: &mut Tx| {
                        r.lightbox_key("escape", tx);
                    }),
            );
        }
        Some(overlay.child(toolbar))
    }
}
