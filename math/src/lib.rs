//! Offline equation rasterization shared by the two readers.
use ratex_types::color::Color;

pub struct Formula {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

// Both PDFs and tutor responses are untrusted. Limit work before parsing as
// well as before allocating pixels. This renderer never runs a TeX executable.
pub fn render(source: &str, pixels: u32, ink: u32) -> Option<Formula> {
    let source = source.trim();
    if source.is_empty()
        || source.len() > 2048
        || source.chars().count() > 512
        || !(8..=96).contains(&pixels)
        || source.matches('\\').count() > 80
        || source.contains('\0')
    {
        return None;
    }
    let mut depth = 0;
    for ch in source.chars() {
        if ch == '{' {
            depth += 1;
            if depth > 16 {
                return None;
            }
        }
        if ch == '}' {
            depth -= 1;
            if depth < 0 {
                return None;
            }
        }
    }
    if depth != 0 {
        return None;
    }
    std::panic::catch_unwind(|| {
        let ast = ratex_parser::parse(source).ok()?;
        let channel = |n: u32| ((ink >> n) & 255) as f32 / 255.;
        let opts = ratex_layout::LayoutOptions::default().with_color(Color::rgb(
            channel(16),
            channel(8),
            channel(0),
        ));
        let layout = ratex_layout::layout(&ast, &opts);
        ratex_layout::validate_layout(&layout).ok()?;
        let list = ratex_layout::to_display_list(&layout);
        let size = pixels as f64;
        let w = list.width * size + 12.;
        let h = list.total_height() * size + 12.;
        if !(12.0..=8192.).contains(&w) || !(12.0..=2048.).contains(&h) || w * h > 2_000_000. {
            return None;
        }
        let options = ratex_render::RenderOptions {
            font_size: pixels as f32,
            padding: 5.,
            background_color: Color::new(0., 0., 0., 0.),
            ..Default::default()
        };
        let bytes = ratex_render::render_to_png(&list, &options).ok()?;
        let mut reader = png::Decoder::new(bytes.as_slice()).read_info().ok()?;
        let mut rgba = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut rgba).ok()?;
        if info.color_type != png::ColorType::Rgba || !rgba.chunks_exact(4).any(|p| p[3] > 0) {
            return None;
        }
        Some(Formula {
            width: info.width,
            height: info.height,
            rgba,
        })
    })
    .ok()
    .flatten()
}
