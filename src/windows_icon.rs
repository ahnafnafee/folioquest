use anyhow::{Result, ensure};
use resvg::{tiny_skia, usvg};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::Com::*,
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{GUID, HSTRING, Interface, PCWSTR, w},
};

fn logo(theme: usize) -> Result<usvg::Tree> {
    Ok(usvg::Tree::from_str(
        &crate::icons::logo_svg(theme),
        &usvg::Options::default(),
    )?)
}

fn image(tree: &usvg::Tree, size: u32) -> Result<Vec<u8>> {
    let mut pixels =
        tiny_skia::Pixmap::new(size, size).ok_or_else(|| anyhow::anyhow!("Invalid icon size"))?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );
    Ok(pixels.encode_png()?)
}

// ICONDIR and ICONDIRENTRY. In an ICO dimension field, zero means 256.
const SIZES: &[u32] = &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
fn ico(tree: &usvg::Tree) -> Result<Vec<u8>> {
    let mut bytes = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut data = vec![];
    for &size in SIZES {
        let frame = image(tree, size)?;
        let offset = 6 + SIZES.len() * 16 + data.len();
        bytes.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        bytes.extend((frame.len() as u32).to_le_bytes());
        bytes.extend((offset as u32).to_le_bytes());
        data.extend(frame);
    }
    bytes.extend(data);
    Ok(bytes)
}

struct OwnedIcon(HICON);
impl OwnedIcon {
    fn new(tree: &usvg::Tree, size: i32) -> Result<Self> {
        ensure!((1..=1024).contains(&size));
        let png = image(tree, size as u32)?;
        // Windows copies the resource before returning a private icon handle.
        Ok(Self(unsafe {
            CreateIconFromResourceEx(&png, true, 0x30000, size, size, LR_DEFAULTCOLOR)?
        }))
    }
}
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

#[derive(Default)]
pub struct WindowIcon {
    applied: Option<(HWND, usize, u32)>,
    handles: Option<[OwnedIcon; 2]>,
    worker: Option<async_channel::Sender<usize>>,
}

fn belongs_to_reader(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid == std::process::id() && GetWindow(hwnd, GW_OWNER).is_err()
    }
}

// Rune creates a top-level RuneWindow before its first visible frame. Avoid
// relying on the foreground window, which may belong to another application.
fn main_window() -> Option<HWND> {
    let mut after = None;
    while let Ok(hwnd) = unsafe { FindWindowExW(None, after, w!("RuneWindow"), PCWSTR::null()) } {
        if belongs_to_reader(hwnd) {
            return Some(hwnd);
        }
        after = Some(hwnd);
    }
    None
}

#[path = "sharing_tray.rs"]
pub mod sharing_tray;

impl WindowIcon {
    pub fn sync_sharing(&self, active: bool) {
        if let (Some((hwnd, ..)), Some(icons)) = (self.applied, &self.handles) {
            sharing_tray::sync(hwnd, icons[0].0, active);
        }
    }

    pub fn sync(&mut self, theme: usize) {
        let Some(hwnd) = self
            .applied
            .map(|s| s.0)
            .filter(|&hwnd| belongs_to_reader(hwnd))
            .or_else(main_window)
        else {
            return;
        };
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 || self.applied == Some((hwnd, theme, dpi)) {
            return;
        }
        let theme_changed = self.applied.map(|s| s.1) != Some(theme);
        if self.install(hwnd, theme, dpi).is_ok() {
            self.applied = Some((hwnd, theme, dpi));
        }
        if theme_changed {
            let sender = self.worker.get_or_insert_with(|| {
                let (tx, rx) = async_channel::bounded(1);
                let _ = std::thread::Builder::new()
                    .name("shortcut-icons".into())
                    .spawn(move || {
                        let _ = shortcut_worker(rx);
                    });
                tx
            });
            // A fast sequence of theme choices only needs the most recent one.
            let _ = sender.force_send(theme);
        }
    }

    fn install(&mut self, hwnd: HWND, theme: usize, dpi: u32) -> Result<()> {
        let tree = logo(theme)?;
        let metrics = |kind| unsafe { GetSystemMetricsForDpi(kind, dpi) };
        let small = OwnedIcon::new(&tree, metrics(SM_CXSMICON))?;
        let big = OwnedIcon::new(&tree, metrics(SM_CXICON))?;
        // Send synchronously on the UI thread. Release only handles we created,
        // after both sizes have been replaced, never the shared class icons.
        for (kind, icon) in [(ICON_SMALL, &small), (ICON_BIG, &big)] {
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0.0 as isize)),
                );
            }
        }
        self.handles = Some([small, big]);
        Ok(())
    }
}

struct Apartment;
impl Apartment {
    fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn folder(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(path?.into())
    }
}

fn shortcut_worker(rx: async_channel::Receiver<usize>) -> Result<()> {
    let exe = std::env::current_exe()?;
    let _com = Apartment::new()?;
    let links = [FOLDERID_Desktop, FOLDERID_Programs]
        .into_iter()
        .filter_map(|id| folder(&id).ok())
        .map(|dir| dir.join("FolioQuest.lnk"))
        .collect::<Vec<_>>();
    let cache = crate::system::home().join("icons");
    while let Ok(theme) = rx.recv_blocking() {
        for path in &links {
            if path.is_file() {
                let _ = update_link(path, &exe, &cache, theme);
            }
        }
    }
    Ok(())
}

// Called only from the shortcut worker's private COM apartment. Never resolve a
// broken shortcut, create a new shortcut, or modify another installation.
fn update_link(path: &Path, exe: &Path, cache: &Path, theme: usize) -> Result<bool> {
    let path16 = HSTRING::from(path);
    let shell: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)? };
    let persist: IPersistFile = shell.cast()?;
    let mut buf = vec![0u16; 32768];
    unsafe {
        persist.Load(&path16, STGM_READ)?;
        shell.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
    }
    let value = |s: &[u16]| {
        String::from_utf16_lossy(&s[..s.iter().position(|&n| n == 0).unwrap_or(s.len())])
    };
    if !value(&buf).eq_ignore_ascii_case(&exe.to_string_lossy()) {
        return Ok(false);
    }
    let svg = crate::icons::logo_svg(theme);
    let dest = cache.join(format!(
        "FolioQuest-{}.ico",
        &blake3::hash(svg.as_bytes()).to_hex()[..16]
    ));
    if !dest.is_file() {
        fs::create_dir_all(cache)?;
        let mut tmp = tempfile::NamedTempFile::new_in(cache)?;
        tmp.write_all(&ico(&logo(theme)?)?)?;
        tmp.persist(&dest)?;
    }
    let mut index = 0;
    unsafe {
        shell.GetIconLocation(&mut buf, &mut index)?;
        if index == 0 && value(&buf).eq_ignore_ascii_case(&dest.to_string_lossy()) {
            return Ok(false);
        }
        shell.SetIconLocation(&HSTRING::from(dest.as_path()), 0)?;
        persist.Save(&path16, true)?;
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(path16.as_ptr().cast()),
            None,
        );
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_window_tracks_theme_and_dpi() -> Result<()> {
        // A private, never-shown HWND exercises the same synchronous icon
        // messages as Rune without touching the user's desktop or shortcuts.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(""),
                WS_OVERLAPPED,
                0,
                0,
                16,
                16,
                None,
                None,
                None,
                None,
            )?
        };
        let mut icon = WindowIcon::default();
        for (theme, dpi) in [(0, 96), (2, 144), (3, 192)] {
            icon.install(hwnd, theme, dpi)?;
            let pair = icon.handles.as_ref().unwrap();
            for (kind, expected) in [(ICON_SMALL, &pair[0]), (ICON_BIG, &pair[1])] {
                let actual =
                    unsafe { SendMessageW(hwnd, WM_GETICON, Some(WPARAM(kind as usize)), None) };
                assert_eq!(actual.0, expected.0.0 as isize);
            }
        }
        unsafe { DestroyWindow(hwnd)? };
        Ok(())
    }
    #[test]
    fn theme_frames() -> Result<()> {
        for i in 0..crate::model::PALETTES.len() {
            let tree = logo(i)?;
            let bytes = ico(&tree)?;
            for (j, size) in SIZES.iter().enumerate() {
                let at = 6 + 16 * j;
                let field =
                    |n: usize| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap()) as usize;
                let start = field(at + 12);
                let frame = &bytes[start..start + field(at + 8)];
                let png = png::Decoder::new(frame).read_info()?;
                assert_eq!(png.info().size(), (*size, *size));
                let _icon = OwnedIcon::new(&tree, *size as i32)?;
            }
        }
        Ok(())
    }
    #[test]
    fn shortcut_only_updates_matching_target() -> Result<()> {
        let _com = Apartment::new()?;
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("FolioQuest.lnk");
        let cache = tmp.path().join("icons");
        let exe = std::env::current_exe()?;
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe.as_path()))?;
            let file: IPersistFile = link.cast()?;
            file.Save(&HSTRING::from(path.as_path()), true)?;
        }
        let before = fs::read(&path)?;
        assert!(!update_link(
            &path,
            &tmp.path().join("other.exe"),
            &cache,
            1
        )?);
        assert_eq!(fs::read(&path)?, before);
        assert!(update_link(&path, &exe, &cache, 1)?);
        assert!(!update_link(&path, &exe, &cache, 1)?);
        assert!(update_link(&path, &exe, &cache, 2)?);
        assert_eq!(fs::read_dir(cache)?.count(), 2);
        Ok(())
    }
}
