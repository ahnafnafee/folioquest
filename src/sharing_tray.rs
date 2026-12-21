use super::*;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::{HANDLE, LRESULT};

// Keep the bridge pipes and provider worker in the original process. Only
// explicitly shared windows participate in shortcut activation.
const ACTIVE: PCWSTR = w!("FolioQuest.Sharing.v1");
const TRAY: u32 = WM_APP + 429;
const REOPEN: u32 = TRAY + 1;
thread_local! {
    // One reader per UI thread. Window messages can arrive while Rune is
    // not polling, so dispatch directly through the session's writer queue.
    static CONTROL: RefCell<Option<Sender<Option<String>>>> = const { RefCell::new(None) };
    static PAUSED: Cell<bool> = const { Cell::new(false) };
    static CLOSED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn bind(writer: Option<Sender<Option<String>>>) {
    let _ = CONTROL.try_with(|slot| slot.replace(writer));
    let _ = PAUSED.try_with(|slot| slot.set(false));
}

fn set_paused(hwnd: HWND, paused: bool) {
    if PAUSED.replace(paused) == paused {
        return;
    }
    CONTROL.with_borrow(|writer| {
        if let Some(tx) = writer {
            let _ = tx.send(Some(if paused { "pause" } else { "resume" }.into()));
        }
    });
    unsafe {
        notify(hwnd, HICON(GetPropW(hwnd, ACTIVE).0), NIM_MODIFY);
    }
}

pub fn take_closed() -> bool {
    CLOSED.replace(false)
}

pub fn restore_existing() -> bool {
    restore_window(w!("RuneWindow"))
}

fn restore_window(class: PCWSTR) -> bool {
    let mut after = None;
    unsafe {
        while let Ok(hwnd) = FindWindowExW(None, after, class, PCWSTR::null()) {
            after = Some(hwnd);
            if GetPropW(hwnd, ACTIVE).0.is_null() {
                continue;
            }
            let mut restored = 0;
            let _ = SendMessageTimeoutW(
                hwnd,
                REOPEN,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                1500,
                Some(&mut restored),
            );
            if restored == 1 {
                let _ = SetForegroundWindow(hwnd);
                return true;
            }
        }
    }
    false
}

fn notify(hwnd: HWND, icon: HICON, action: NOTIFY_ICON_MESSAGE) {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: icon,
        ..Default::default()
    };
    let tip = if PAUSED.get() {
        "FolioQuest · Sharing paused · Click to resume"
    } else {
        "FolioQuest · Phone sharing active · Click to open"
    };
    for (slot, ch) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
        *slot = ch;
    }
    unsafe {
        let _ = Shell_NotifyIconW(action, &data);
    }
}

fn detach(hwnd: HWND) {
    unsafe {
        let _ = RemovePropW(hwnd, ACTIVE);
        let _ = RemoveWindowSubclass(hwnd, Some(callback), TRAY as usize);
    }
    notify(hwnd, HICON::default(), NIM_DELETE);
}

pub(super) fn sync(hwnd: HWND, icon: HICON, active: bool) {
    unsafe {
        let previous = GetPropW(hwnd, ACTIVE);
        if !active {
            if !previous.0.is_null() {
                detach(hwnd);
                // A bridge failure must never strand an invisible reader.
                if !IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
            }
        } else if previous.0 != icon.0 {
            let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
            if SetWindowSubclass(hwnd, Some(callback), TRAY as usize, taskbar as usize).as_bool() {
                if SetPropW(hwnd, ACTIVE, Some(HANDLE(icon.0))).is_err() {
                    detach(hwnd);
                    return;
                }
                notify(
                    hwnd,
                    icon,
                    if previous.0.is_null() {
                        NIM_ADD
                    } else {
                        NIM_MODIFY
                    },
                );
            }
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    taskbar: usize,
) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE => {
                set_paused(hwnd, true);
                CLOSED.set(true);
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            WM_NCDESTROY => detach(hwnd),
            REOPEN | TRAY => {
                if msg == REOPEN || matches!(lp.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP | NIN_SELECT)
                {
                    let _ = ShowWindow(
                        hwnd,
                        if IsIconic(hwnd).as_bool() {
                            SW_RESTORE
                        } else {
                            SW_SHOW
                        },
                    );
                    set_paused(hwnd, false);
                    let _ = SetForegroundWindow(hwnd);
                    return LRESULT(1);
                }
                return LRESULT(0);
            }
            _ if taskbar != 0 && msg as usize == taskbar => {
                notify(hwnd, HICON(GetPropW(hwnd, ACTIVE).0), NIM_ADD);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

#[test]
fn close_preserves_sharing_until_explicit_stop() -> Result<()> {
    exercise_close(|| {})
}

#[cfg(test)]
pub(crate) fn exercise_close(while_hidden: impl FnOnce()) -> Result<()> {
    unsafe {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!(""),
            WS_OVERLAPPED,
            -30000,
            -30000,
            16,
            16,
            None,
            None,
            None,
            None,
        )?;
        let icon = OwnedIcon::new(&logo(crate::model::DEFAULT_THEME)?, 16)?;
        sync(hwnd, icon.0, true);
        let _ = SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(take_closed());
        assert!(IsWindow(Some(hwnd)).as_bool());
        assert!(!IsWindowVisible(hwnd).as_bool());
        while_hidden();
        assert!(restore_window(w!("STATIC")));
        assert!(IsWindowVisible(hwnd).as_bool());
        sync(hwnd, icon.0, false);
        assert!(GetPropW(hwnd, ACTIVE).0.is_null());
        let _ = SendMessageW(hwnd, WM_CLOSE, None, None);
        assert!(!IsWindow(Some(hwnd)).as_bool());
    }
    Ok(())
}
