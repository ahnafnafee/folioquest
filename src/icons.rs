use rune::{Color, El, Icon, OwnedIcon};
use std::cell::RefCell;

// Compile the reader's symbols into the EXE so it works from any folder.
macro_rules! symbols {
    ($($name:literal),* $(,)?) => {
        static ICONS: &[Icon] = &[
            $(Icon::svg($name, include_str!(concat!("../assets/lucide/", $name, ".svg"))),)*
        ];
    };
}
symbols![
    "a-arrow-down",
    "a-arrow-up",
    "arrow-left",
    "arrow-right",
    "book-open",
    "bookmark",
    "brain",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevron-up",
    "circle-question-mark",
    "columns-2",
    "ellipsis",
    "eye",
    "file-text",
    "folder-open",
    "history",
    "house",
    "image",
    "layers",
    "lightbulb",
    "link",
    "list-tree",
    "list",
    "maximize-2",
    "minus",
    "monitor",
    "notebook",
    "pause",
    "pencil",
    "pin",
    "play",
    "plus",
    "refresh-cw",
    "rotate-ccw",
    "scan-qr-code",
    "scan-text",
    "search",
    "settings",
    "share",
    "split",
    "sticky-note",
    "text-cursor",
    "undo-2",
    "unplug",
    "volume-2",
    "x",
    "zoom-in",
    "zoom-out",
];

pub fn icon(name: &'static str, ink: u32, size: f32) -> El {
    match ICONS.iter().find(|symbol| symbol.name == name) {
        Some(symbol) => rune::icon(symbol, size).color(Color::srgb(ink)),
        None => rune::el().size(size, size),
    }
}

pub fn logo_svg(theme: usize) -> String {
    if theme == crate::model::DEFAULT_THEME {
        return include_str!("../assets/folioquest.svg").to_owned();
    }
    let (_, _, surface, _, _, accent, soft) = crate::model::PALETTES[theme];
    include_str!("../assets/folioquest.svg")
        .replace("#003f78", &format!("#{accent:06x}"))
        .replace("#fafdff", &format!("#{surface:06x}"))
        .replace("#b4dbff", &format!("#{soft:06x}"))
        .replace("#ffbc55", &format!("#{surface:06x}"))
}

pub fn logo(svg: String, size: f32) -> El {
    // Keep the handle stable across renders so Rune can reuse its rasterized icon.
    thread_local! {
        static LOGO: RefCell<Option<OwnedIcon>> = const { RefCell::new(None) };
    }
    LOGO.with_borrow_mut(|cached| {
        if let Some(mark) = cached.as_ref().filter(|mark| mark.body() == svg) {
            return rune::icon(mark, size);
        }
        let mark = cached.insert(OwnedIcon::svg("folioquest", svg));
        rune::icon(&*mark, size)
    })
}

#[test]
fn embedded_lucide_assets() {
    for symbol in ICONS {
        assert_eq!(
            symbol.view_box(),
            Some([0., 0., 24., 24.]),
            "{}",
            symbol.name
        );
        assert!(symbol.body.contains("currentColor"), "{}", symbol.name);
    }
}

#[test]
fn themed_logo_preserves_rgb_channels() {
    for (i, &(_, _, surface, _, _, accent, soft)) in crate::model::PALETTES.iter().enumerate() {
        let svg = logo_svg(i);
        if i == crate::model::DEFAULT_THEME {
            assert_eq!(svg, include_str!("../assets/folioquest.svg"));
        } else {
            for expected in [surface, accent, soft] {
                assert!(svg.contains(&format!("#{expected:06x}")));
            }
        }
        assert_eq!(
            OwnedIcon::svg("folioquest", svg).view_box(),
            Some([0., 0., 128., 128.])
        );
    }
}
