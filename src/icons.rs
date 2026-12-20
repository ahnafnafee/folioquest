use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

pub struct Lucide;

// Compile the reader's symbols into the EXE so it works from any folder.
macro_rules! symbols {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../assets/lucide/", $name, ".svg"))),)*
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

impl AssetSource for Lucide {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

#[test]
fn embedded_lucide_assets() {
    for (name, _) in ICONS {
        let data = Lucide.load(name).unwrap().unwrap();
        let xml = std::str::from_utf8(&data).unwrap();
        assert!(xml.contains("<svg") && xml.contains("</svg>"), "{name}");
    }
    assert!(Lucide.load("missing").unwrap().is_none());
}
