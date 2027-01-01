use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow,
    SendMessageW, SetForegroundWindow, GUITHREADINFO, WM_PASTE,
};

static PASTE_TARGET_HWND: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

pub fn remember_paste_target() {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || is_own_window(hwnd) {
            return;
        }
        PASTE_TARGET_HWND.store(hwnd.0, Ordering::SeqCst);
    }
}

pub fn send_ctrl_v() -> bool {
    // Hotkey modifiers (Ctrl+Shift+Space / Ctrl+Alt+Space) may still be held when
    // the stop key is released. Injecting while they are down turns Ctrl+V into
    // Ctrl+Shift+V / Ctrl+Alt+V, which most apps ignore.
    let modifiers_wait = wait_for_modifiers_release(Duration::from_millis(400));
    thread::sleep(Duration::from_millis(30));
    unsafe {
        let target = paste_target_window();
        if target.0.is_null() || is_own_window(target) {
            log::info!(
                "paste: no foreign target window modifiers_wait={modifiers_wait:?} fg={}",
                hwnd_desc(GetForegroundWindow())
            );
            return false;
        }
        if GetForegroundWindow() != target {
            let _ = SetForegroundWindow(target);
            let deadline = Instant::now() + Duration::from_millis(150);
            while GetForegroundWindow() != target && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
        }
        let fg = GetForegroundWindow();
        log::info!(
            "paste: target={} fg={} own_fg={} modifiers_wait={modifiers_wait:?}",
            hwnd_desc(target),
            hwnd_desc(fg),
            is_own_window(fg)
        );
        // SendInput delivers to the foreground window's input queue, so only
        // inject when the foreground is not one of our own windows.
        if fg == target || !is_own_window(fg) {
            let (sent, err) = send_ctrl_v_input();
            if sent {
                return true;
            }
            log::info!("paste: SendInput failed ({err})");
        }
        wm_paste_fallback(target);
        false
    }
}

fn paste_target_window() -> HWND {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() && !is_own_window(fg) {
            return fg;
        }
        let stored = PASTE_TARGET_HWND.load(Ordering::SeqCst);
        let hwnd = HWND(stored);
        if !stored.is_null() && IsWindow(hwnd).as_bool() && !is_own_window(hwnd) {
            return hwnd;
        }
        HWND(std::ptr::null_mut())
    }
}

unsafe fn is_own_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

fn wait_for_modifiers_release(max: Duration) -> Duration {
    let start = Instant::now();
    while start.elapsed() < max && any_modifier_down() {
        thread::sleep(Duration::from_millis(10));
    }
    start.elapsed()
}

fn any_modifier_down() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 })
}

/// Returns whether all four events were inserted and the last Win32 error.
fn send_ctrl_v_input() -> (bool, u32) {
    unsafe {
        let batch = ctrl_v_inputs();
        let sent = SendInput(&batch, std::mem::size_of::<INPUT>() as i32);
        if sent == batch.len() as u32 {
            (true, 0)
        } else {
            (false, GetLastError().0)
        }
    }
}

/// WM_PASTE only works for classic edit controls; send it to the focused child
/// of the target thread rather than to the top-level window.
fn wm_paste_fallback(target: HWND) {
    unsafe {
        let thread_id = GetWindowThreadProcessId(target, None);
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let focus = if GetGUIThreadInfo(thread_id, &mut info).is_ok() && !info.hwndFocus.0.is_null()
        {
            info.hwndFocus
        } else {
            target
        };
        let _ = SendMessageW(focus, WM_PASTE, WPARAM(0), LPARAM(0));
        log::info!(
            "paste: WM_PASTE sent to {}",
            hwnd_desc(focus)
        );
    }
}

fn hwnd_desc(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return "null".to_owned();
    }
    let mut name = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut name) };
    let class = if len > 0 {
        String::from_utf16_lossy(&name[..len as usize])
    } else {
        "?".to_owned()
    };
    let mut pid = 0u32;
    let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    format!("0x{:x}:{class}(pid {pid})", hwnd.0 as usize)
}

fn ctrl_v_inputs() -> [INPUT; 4] {
    let key_down = KEYBD_EVENT_FLAGS(0);
    let key_up = KEYEVENTF_KEYUP;
    [
        key_input(VK_CONTROL.0, key_down),
        key_input(VK_V.0, key_down),
        key_input(VK_V.0, key_up),
        key_input(VK_CONTROL.0, key_up),
    ]
}

fn key_input(vk: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}
