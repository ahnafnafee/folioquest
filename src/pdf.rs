// The PDFium runtime is loaded only from the directory of this executable.
// Calls are serialized, and handles never escape a single locked operation.
use anyhow::{Context as _, Result, bail, ensure};
use libloading::Library;
use std::{
    ffi::{CString, c_char, c_void},
    path::Path,
    ptr, slice,
    sync::Mutex,
};
type Handle = *mut c_void;
static LOCK: Mutex<()> = Mutex::new(());
macro_rules! functions {
 ($($id:ident($($p:ty),*) -> $r:ty;)+) => {
  #[allow(non_snake_case)]
  struct Api { $( $id:unsafe extern "C" fn($($p),*)->$r, )+ _lib:Library }
  impl Api {
    unsafe fn load(path:&Path)->Result<Self>{
      let lib=unsafe{Library::new(path)}.context("Place the supplied pdfium.dll next to FolioQuest.exe")?;
      let api=Self{$($id:unsafe{*lib.get::<unsafe extern "C" fn($($p),*)->$r>(concat!(stringify!($id),"\0").as_bytes())?},)+ _lib:lib};
      unsafe{(api.FPDF_InitLibrary)()};
      Ok(api)
    }
  }
 }
}
functions! {
 FPDF_InitLibrary()->();
 FPDF_DestroyLibrary()->();
 FPDF_LoadMemDocument64(*const c_void,usize,*const c_char)->Handle;
 FPDF_GetLastError()->std::ffi::c_ulong;
 FPDF_GetPageCount(Handle)->i32;
 FPDF_LoadPage(Handle,i32)->Handle;
 FPDF_GetPageWidth(Handle)->f64;
 FPDF_GetPageHeight(Handle)->f64;
 FPDF_ClosePage(Handle)->();
 FPDF_CloseDocument(Handle)->();
 FPDFText_LoadPage(Handle)->Handle;
 FPDF_PageToDevice(Handle,i32,i32,i32,i32,i32,f64,f64,*mut i32,*mut i32)->i32;
 FPDFText_CountChars(Handle)->i32;
 FPDFText_GetUnicode(Handle,i32)->u32;
 FPDFText_GetBoundedText(Handle,f64,f64,f64,f64,*mut u16,i32)->i32;
 FPDFText_ClosePage(Handle)->();
 FPDFText_FindStart(Handle,*const u16,u32,i32)->Handle;
 FPDFText_FindNext(Handle)->i32;
 FPDFText_GetSchResultIndex(Handle)->i32;
 FPDFText_FindClose(Handle)->();
 FPDFText_GetCharBox(Handle,i32,*mut f64,*mut f64,*mut f64,*mut f64)->i32;
 FPDFPage_GetRotation(Handle)->i32;
 FPDFBitmap_Create(i32,i32,i32)->Handle;
 FPDFBitmap_FillRect(Handle,i32,i32,i32,i32,std::ffi::c_ulong)->i32;
 FPDFBitmap_GetBuffer(Handle)->*const u8;
 FPDFBitmap_GetStride(Handle)->i32;
 FPDFBitmap_Destroy(Handle)->();
 FPDF_RenderPageBitmap(Handle,Handle,i32,i32,i32,i32,i32,i32)->();
}
impl Drop for Api {
    fn drop(&mut self) {
        unsafe { (self.FPDF_DestroyLibrary)() }
    }
}
struct Owned(Handle, unsafe extern "C" fn(Handle));
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}
fn with_doc<T>(
    data: &[u8],
    password: &str,
    run: impl FnOnce(&Api, Handle, usize) -> Result<T>,
) -> Result<T> {
    let _lock = LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("PDF engine needs a restart"))?;
    let path = std::env::current_exe()?.with_file_name("pdfium.dll");
    #[cfg(test)]
    let path = std::env::var_os("FOLIO_TEST_DLL")
        .map(std::path::PathBuf::from)
        .unwrap_or(path);
    let api = unsafe { Api::load(&path)? };
    let pass = CString::new(password)?;
    let handle =
        unsafe { (api.FPDF_LoadMemDocument64)(data.as_ptr().cast(), data.len(), pass.as_ptr()) };
    if handle.is_null() {
        if unsafe { (api.FPDF_GetLastError)() } == 4 {
            bail!("PASSWORD")
        }
        bail!("Cannot open this PDF. It may be damaged or unsupported.")
    }
    let doc = Owned(handle, api.FPDF_CloseDocument);
    let len = unsafe { (api.FPDF_GetPageCount)(doc.0) };
    ensure!(len > 0, "No readable pages");
    run(&api, doc.0, len as usize)
}
fn page(a: &Api, d: Handle, n: usize) -> Result<(Owned, f64, f64)> {
    unsafe {
        let raw = (a.FPDF_LoadPage)(d, n as i32);
        ensure!(!raw.is_null(), "Cannot load page {}", n + 1);
        let p = Owned(raw, a.FPDF_ClosePage);
        let (w, h) = ((a.FPDF_GetPageWidth)(raw), (a.FPDF_GetPageHeight)(raw));
        ensure!(
            w.is_finite() && h.is_finite() && w > 0. && h > 0.,
            "Invalid page dimensions"
        );
        Ok((p, w, h))
    }
}
#[cfg(test)]
fn extract(data: &[u8], pass: &str) -> Result<Vec<String>> {
    extract_with_layout(data, pass, true)
}

// Only reorder prose with a clear full-height gutter and several interleaved
// lines. Reject text loss, duplication and short tabular cells.
fn paired_columns(raw: &str, left: &str, right: &str) -> bool {
    let mut l = left
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .peekable();
    let mut r = right
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .peekable();
    let mut pairs = 0;
    for row in raw.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if l.peek() == Some(&row) {
            l.next();
            continue;
        }
        if r.peek() == Some(&row) {
            r.next();
            continue;
        }
        let (Some(a), Some(b)) = (l.next(), r.next()) else {
            return false;
        };
        if row.strip_prefix(a).map(str::trim_start) != Some(b) {
            return false;
        }
        if a.split_whitespace().count() >= 5 && b.split_whitespace().count() >= 5 {
            pairs += 1
        }
    }
    pairs >= 5 && l.next().is_none() && r.next().is_none()
}
#[cfg(test)]
pub fn extract_with_layout(data: &[u8], pass: &str, columns: bool) -> Result<Vec<String>> {
    extract_for_book(data, pass, columns, None)
}

pub fn extract_for_book(
    data: &[u8],
    pass: &str,
    columns: bool,
    mut previous: Option<&mut Vec<(usize, String)>>,
) -> Result<Vec<String>> {
    with_doc(data, pass, |a, d, count| {
        (0..count)
            .map(|n| {
                let (p, w, h) = page(a, d, n)?;
                unsafe {
                    let raw = (a.FPDFText_LoadPage)(p.0);
                    if raw.is_null() {
                        return Ok(String::new());
                    }
                    let text = Owned(raw, a.FPDFText_ClosePage);
                    let region = |left: f64, right: f64, height: f64| -> Result<String> {
                        let get = |buf, size| {
                            (a.FPDFText_GetBoundedText)(text.0, left, height, right, 0., buf, size)
                        };
                        let size = get(ptr::null_mut(), 0);
                        if size <= 0 {
                            return Ok(String::new());
                        }
                        ensure!(size < 16_000_000, "Excessive text on page {}", n + 1);
                        let mut out = vec![0u16; size as usize + 1];
                        let len = get(out.as_mut_ptr(), size + 1);
                        ensure!(len >= 0 && len <= size + 1, "Invalid page text");
                        Ok(String::from_utf16_lossy(&out[..len as usize]).replace('\0', ""))
                    };
                    // PDFium reports display dimensions, but bounded text uses the
                    // unrotated page coordinate system. The display gutter is also
                    // not a vertical split in that coordinate system.
                    let rotated = matches!((a.FPDFPage_GetRotation)(p.0), 1 | 3);
                    let extract_previous = || -> Result<String> {
                        let full = region(0., w, h)?;
                        if columns
                            && full.len() >= 360
                            && full.lines().take(5).count() == 5
                            && region(w * 0.49, w * 0.51, h)?.trim().is_empty()
                        {
                            let left = region(0., w * 0.5, h)?;
                            let right = region(w * 0.5, w, h)?;
                            if paired_columns(&full, &left, &right) {
                                return Ok(format!(
                                    "{}\n\n{}",
                                    left.trim_end(),
                                    right.trim_start()
                                ));
                            }
                        }
                        Ok(full)
                    };
                    if !rotated {
                        return extract_previous();
                    }
                    let full = region(0., h, w)?;
                    if let Some(old) = previous.as_deref_mut() {
                        let prior = extract_previous()?;
                        if prior != full {
                            old.push((n, prior));
                        }
                    }
                    Ok(full)
                }
            })
            .collect()
    })
}
pub fn raster(data: &[u8], pass: &str, n: usize, target: &Path) -> Result<(u32, u32)> {
    render_figure(data, pass, n, target, None)
}
// Locate the caption in PDF coordinates. A source-page fallback is preferable
// to showing an unrelated diagram on a page with several illustrations.
fn device_point(a: &Api, p: Handle, size: (i32, i32), x: f64, y: f64) -> Option<(i32, i32)> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (mut dx, mut dy) = (0, 0);
    let ok = unsafe { (a.FPDF_PageToDevice)(p, 0, 0, size.0, size.1, 0, x, y, &mut dx, &mut dy) };
    (ok != 0 && (0..=size.0).contains(&dx) && (0..=size.1).contains(&dy)).then_some((dx, dy))
}

fn anchor(a: &Api, p: Handle, caption: &str, size: (i32, i32)) -> Option<f64> {
    unsafe {
        if (a.FPDFPage_GetRotation)(p) != 0 {
            return None;
        }
        let text = Owned((a.FPDFText_LoadPage)(p), a.FPDFText_ClosePage);
        if text.0.is_null() {
            std::mem::forget(text);
            return None;
        }
        let key: Vec<u16> = caption
            .chars()
            .take(25)
            .collect::<String>()
            .encode_utf16()
            .chain([0])
            .collect();
        let handle = (a.FPDFText_FindStart)(text.0, key.as_ptr(), 0, 0);
        if handle.is_null() {
            return None;
        }
        let search = Owned(handle, a.FPDFText_FindClose);
        if (a.FPDFText_FindNext)(search.0) == 0 {
            return None;
        }
        let i = (a.FPDFText_GetSchResultIndex)(search.0);
        let (mut l, mut r, mut b, mut t) = (0., 0., 0., 0.);
        if (a.FPDFText_GetCharBox)(text.0, i, &mut l, &mut r, &mut b, &mut t) == 0
            || (a.FPDFText_FindNext)(search.0) != 0
        {
            return None;
        }
        Some(device_point(a, p, size, l, t)?.1 as f64)
    }
}
fn band(rgb: &[u8], width: usize, top: f64, scale: f64, table: bool) -> Option<(usize, usize)> {
    let rows = rgb.len() / (width * 3);
    let y = (top * scale) as usize;
    if y >= rows {
        return None;
    }
    let ink = |n: usize| {
        rgb[n * width * 3..(n + 1) * width * 3]
            .chunks_exact(3)
            .filter(|c| c.iter().any(|&x| x < 215))
            .take(4)
            .count()
            == 4
    };
    let px = |v: f64| (v * scale).ceil() as usize;
    // Work away from the caption, stopping after the first substantial whitespace.
    let mut near = None;
    let mut far = 0;
    for d in px(if table { 18.5 } else { 3. })..rows {
        let row = if table {
            y + d
        } else if d <= y {
            y - d
        } else {
            break;
        };
        if row >= rows {
            break;
        }
        if ink(row) {
            if near.is_none() && d > px(78.) {
                return None;
            }
            near.get_or_insert(d);
            far = d;
        } else if near.is_some() && d - far > px(if table { 23. } else { 13. }) {
            break;
        }
    }
    if far - near? < px(30.) {
        return None;
    }
    let (start, end) = if table {
        (y.saturating_sub(px(6.)), y + far + px(8.))
    } else {
        (y.saturating_sub(far + px(7.)), y + px(22.))
    };
    let end = end.min(rows);
    // Padding at the caption edge can cut through a wrapped caption or
    // through a second column. If a short search cannot find a clean edge,
    // keep the page intact. A nearly page-sized crop with content on both
    // sides has little zoom benefit and can lose chart headings or legends.
    let clear = |edge: usize| !(edge.saturating_sub(1)..(edge + 2).min(rows)).any(ink);
    let start = (start.saturating_sub(px(12.))..=start)
        .rev()
        .find(|&n| n == 0 || clear(n))?;
    let end = (end..=(end + px(12.)).min(rows)).find(|&n| n == rows || clear(n))?;
    if (end - start) * 10 >= rows * 7 && (0..start).any(ink) && (end..rows).any(ink) {
        return None;
    }
    Some((start, end))
}

// Keep the printed symbols in context. Only crop when every non-space
// character matches a unique run on the page, including the damaged ones.
fn printed_bounds(
    a: &Api,
    p: Handle,
    passage: &str,
    size: (i32, i32),
) -> Option<(f64, f64, f64, f64)> {
    let visible = |c: char| !c.is_whitespace() && !matches!(c, '\0' | '\u{2}' | '\u{ad}');
    let needle: String = passage.chars().filter(|&c| visible(c)).collect();
    if needle.chars().count() < 4 {
        return None;
    }
    unsafe {
        if (a.FPDFPage_GetRotation)(p) != 0 {
            return None;
        }
        let raw = (a.FPDFText_LoadPage)(p);
        if raw.is_null() {
            return None;
        }
        let layer = Owned(raw, a.FPDFText_ClosePage);
        let count = (a.FPDFText_CountChars)(layer.0);
        if !(1..=250_000).contains(&count) {
            return None;
        }
        let mut line = String::new();
        let mut indices = Vec::new();
        for i in 0..count {
            let c = char::from_u32((a.FPDFText_GetUnicode)(layer.0, i)).unwrap_or('�');
            if visible(c) {
                indices.push((line.len(), i));
                line.push(c);
            }
        }
        let start = line.find(&needle)?;
        if line.rfind(&needle)? != start {
            return None;
        }
        let mut bounds = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for (_, i) in indices
            .into_iter()
            .filter(|(offset, _)| (start..start + needle.len()).contains(offset))
        {
            let (mut l, mut r, mut b, mut t) = (0., 0., 0., 0.);
            if (a.FPDFText_GetCharBox)(layer.0, i, &mut l, &mut r, &mut b, &mut t) == 0
                || ![l, r, b, t].iter().all(|v| v.is_finite())
                || r < l
                || t < b
            {
                return None;
            }
            bounds = (
                bounds.0.min(l),
                bounds.1.min(b),
                bounds.2.max(r),
                bounds.3.max(t),
            );
        }
        let (l, b, r, t) = bounds;
        let (left, top) = device_point(a, p, size, l, t)?;
        let (right, bottom) = device_point(a, p, size, r, b)?;
        (right > left && bottom > top).then_some((
            left as f64,
            top as f64,
            right as f64,
            bottom as f64,
        ))
    }
}

pub fn render_passage(
    data: &[u8],
    pass: &str,
    n: usize,
    target: &Path,
    passage: &str,
) -> Result<(u32, u32)> {
    render_region(data, pass, n, target, None, Some(passage))
}
pub fn render_figure(
    data: &[u8],
    pass: &str,
    n: usize,
    target: &Path,
    figure: Option<(&str, bool)>,
) -> Result<(u32, u32)> {
    render_region(data, pass, n, target, figure, None)
}

fn render_region(
    data: &[u8],
    pass: &str,
    n: usize,
    target: &Path,
    figure: Option<(&str, bool)>,
    passage: Option<&str>,
) -> Result<(u32, u32)> {
    with_doc(data, pass, |a, d, count| {
        ensure!(n < count, "Invalid page");
        let (p, w, h) = page(a, d, n)?;
        let s = (1900. / w).min(3000. / h);
        let (x, y) = (
            (w * s).round().clamp(1., 1900.) as i32,
            (h * s).round().clamp(1., 3000.) as i32,
        );
        unsafe {
            let raw = (a.FPDFBitmap_Create)(x, y, 0);
            ensure!(!raw.is_null(), "Bitmap allocation failed");
            let bitmap = Owned(raw, a.FPDFBitmap_Destroy);
            (a.FPDFBitmap_FillRect)(raw, 0, 0, x, y, 0xffffffff);
            (a.FPDF_RenderPageBitmap)(bitmap.0, p.0, 0, 0, x, y, 0, 1);
            let stride = (a.FPDFBitmap_GetStride)(raw);
            let addr = (a.FPDFBitmap_GetBuffer)(raw);
            ensure!(
                stride >= x * 4 && stride <= x * 4 + 4096 && !addr.is_null(),
                "Invalid render buffer"
            );
            let mut rgb = Vec::with_capacity((x * y * 3) as usize);
            for row in 0..y as usize {
                let buf = slice::from_raw_parts(addr.add(row * stride as usize), x as usize * 4);
                for c in buf.chunks_exact(4) {
                    rgb.extend_from_slice(&[c[2], c[1], c[0]])
                }
            }
            if let Some((l, t, r, b)) =
                passage.and_then(|line| printed_bounds(a, p.0, line, (x, y)))
            {
                let left = (l - 14. * s).floor() as usize;
                let right = ((r + 14. * s).ceil() as usize).min(x as usize);
                // Snap to the nearest whitespace outside the matched glyphs.
                // A fixed margin often bisects the preceding or following line.
                let clear = |y: usize| {
                    let row = y * x as usize;
                    rgb[(row + left) * 3..(row + right) * 3]
                        .iter()
                        .all(|&v| v >= 235)
                };
                let cap = y as usize;
                let radius = (18. * s).ceil() as usize;
                let first = t as usize;
                let last = b as usize;
                let top = (first.saturating_sub(radius)..first)
                    .rev()
                    .find(|&i| clear(i) && i > 0 && clear(i - 1));
                let bottom = (last..(last + radius).min(cap))
                    .find(|&i| clear(i) && i + 1 < cap && clear(i + 1));
                let top = top.unwrap_or(0);
                let bottom = bottom.map(|v| v + 1).unwrap_or(cap);
                if (top == 0 && first > radius) || (bottom == cap && last + radius < cap) {
                    return write_rgb(target, &rgb, x as u32, y as u32);
                }
                if left < right && top < bottom {
                    let mut crop = Vec::with_capacity((right - left) * (bottom - top) * 3);
                    for row in top..bottom {
                        crop.extend_from_slice(
                            &rgb[(row * x as usize + left) * 3..(row * x as usize + right) * 3],
                        );
                    }
                    if crop.iter().any(|&v| v < 235) {
                        return write_rgb(
                            target,
                            &crop,
                            (right - left) as u32,
                            (bottom - top) as u32,
                        );
                    }
                }
            }
            let (start, end) = figure
                .and_then(|(caption, table)| {
                    band(
                        &rgb,
                        x as usize,
                        anchor(a, p.0, caption, (x, y))? / s,
                        s,
                        table,
                    )
                })
                .unwrap_or((0, y as usize));
            let rgb = &rgb[start * x as usize * 3..end * x as usize * 3];
            let y = end - start;
            write_rgb(target, rgb, x as u32, y as u32)
        }
    })
}

fn write_rgb(target: &Path, rgb: &[u8], x: u32, y: u32) -> Result<(u32, u32)> {
    let mut png = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(target)?),
        x,
        y,
    );
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    png.set_compression(png::Compression::Fast);
    let mut writer = png.write_header()?;
    writer.write_image_data(rgb)?;
    writer.finish()?;
    Ok((x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Generate target/papers with tools/paper_fixtures.py and set FOLIO_TEST_DLL"]
    fn paper_matrix() -> Result<()> {
        use crate::model::{Journal, abstract_start, parse};
        let mut paths = vec![];
        for id in [
            "01-prose",
            "02-columns",
            "03-equations",
            "04-figures",
            "05-scan",
            "06-links",
            "07-landscape",
            "08-mixed",
        ] {
            paths.push(std::path::PathBuf::from(format!("target/papers/{id}.pdf")));
        }
        if let Some(extra) = std::env::var_os("FOLIO_TEST_PAPERS") {
            paths.extend(std::env::split_paths(&extra));
        }
        let temp = tempfile::tempdir()?;
        for (n, path) in paths.iter().enumerate() {
            let bytes = std::fs::read(path)?;
            let raw = extract_with_layout(&bytes, "", true)?;
            let legacy = extract_with_layout(&bytes, "", false)?;
            let ps = parse(
                &raw,
                &Journal {
                    layout: 1,
                    ..Default::default()
                },
            );
            let blank = ps.iter().filter(|p| p.blank).count();
            let changed = raw.iter().zip(&legacy).filter(|(a, b)| a != b).count();
            println!(
                "case {}: {} pages, {} passages, {} blank, {} reordered, abstract={}",
                n + 1,
                raw.len(),
                ps.len(),
                blank,
                changed,
                abstract_start(&ps).is_some()
            );
            ensure!(ps.windows(2).all(|p| p[0].page <= p[1].page));
            for page in 0..raw.len() {
                ensure!(
                    ps.iter()
                        .any(|p| p.page == page && !p.text.trim().is_empty())
                );
                if n < 8 || page == 0 {
                    let (w, h) = raster(&bytes, "", page, &temp.path().join("page.png"))?;
                    ensure!(w > 0 && h > 0);
                }
            }
            if n < 8 {
                assert_eq!(blank, if n == 4 || n == 7 { 2 } else { 0 });
                if n != 4 {
                    ensure!(abstract_start(&ps).is_some())
                }
                if n != 1 {
                    assert_eq!(changed, 0);
                }
            }
            if n == 2 {
                ensure!(
                    ps.iter()
                        .any(|p| p.text == "||x|| = sqrt(x_1^2 + x_2^2 + ... + x_n^2)")
                );
                ensure!(
                    ps.iter()
                        .any(|p| p.text == "cos(theta) = (x . y) / (||x|| * ||y||)")
                );
            }
            if n == 5 {
                ensure!(
                    ps.iter()
                        .any(|p| p.text.starts_with("https://") && !p.text.contains(' '))
                );
            }
            if n == 1 {
                let hits = ["LeftAlpha", "LeftBeta", "RightAlpha", "RightBeta"]
                    .map(|word| ps.iter().position(|p| p.text.contains(word)).unwrap());
                ensure!(
                    hits.windows(2).all(|p| p[0] < p[1]),
                    "interleaved columns: {hits:?}"
                );
            }
        }
        Ok(())
    }
    #[test]
    fn windows_pdfium_smoke() -> Result<()> {
        if std::env::var_os("FOLIO_TEST_DLL").is_none() {
            return Ok(());
        }
        let mut previous = Vec::new();
        let rotated = extract_for_book(
            include_bytes!("../tests/rotated.pdf"),
            "",
            true,
            Some(&mut previous),
        )?;
        assert_eq!(previous.len(), 2);
        assert!(
            previous
                .iter()
                .all(|(_, text)| !text.contains("Right edge text."))
        );
        assert_eq!(rotated.len(), 2);
        assert!(rotated.iter().all(|text| text.contains("Right edge text.")));
        let data = include_bytes!("../tests/layout.pdf");
        let raw = extract(data, "")?;
        assert_eq!(raw.len(), 3);
        assert!(raw[0].contains("LEFT COLUMN") && raw[0].contains("RIGHT COLUMN"));
        assert!(raw[1].trim().is_empty());
        assert!(raw[2].contains("FINAL PAGE"));
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("page.png");
        let full = raster(data, "", 0, &target)?;
        let snippet = render_passage(data, "", 0, &target, "LEFT COLUMN")?;
        assert!(snippet.0 < full.0 && snippet.1 < full.1);
        for ambiguous in ["COLUMN", "not printed here", ""] {
            assert_eq!(render_passage(data, "", 0, &target, ambiguous)?, full);
        }
        let size = raster(data, "", 1, &target)?;
        assert!(size.0 > 0 && size.1 > 0);
        assert!(std::fs::metadata(target)?.len() > 100);
        let locked = include_bytes!("../tests/locked.pdf");
        assert_eq!(extract(locked, "").unwrap_err().to_string(), "PASSWORD");
        assert!(extract(locked, "paper")?[0].contains("Protected test"));
        assert!(extract(b"broken", "").is_err());
        Ok(())
    }
}

#[cfg(test)]
#[path = "corpus_tests.rs"]
mod corpus_tests;
