use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    SetLastError, BOOL, CloseHandle, GetLastError, HANDLE, HWND, LPARAM, WPARAM, WIN32_ERROR,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_ELEVATION,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenElevation, TokenIntegrityLevel,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
    keybd_event,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowThreadProcessId, IsWindow, SendMessageW, SetForegroundWindow, GUITHREADINFO, WM_PASTE,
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
            if send_ctrl_v_input().0 == 4 {
                return true;
            }
            // One retry: input can be transiently blocked by another thread.
            thread::sleep(Duration::from_millis(60));
            let (sent_count, err) = send_ctrl_v_input();
            if sent_count == 4 {
                return true;
            }
            let mut target_pid = 0u32;
            let _ = GetWindowThreadProcessId(target, Some(&mut target_pid));
            log::info!(
                "paste: SendInput inserted {sent_count}/4 err={err} self=(IL {}, elevated={:?}) target_pid={target_pid} (IL {}, elevated={:?})",
                integrity_label(GetCurrentProcessId()),
                is_elevated(GetCurrentProcessId()),
                integrity_label(target_pid),
                is_elevated(target_pid),
            );
            // Legacy path: some input filters block the SendInput call only.
            // It is the path that works on machines where SendInput inserts nothing,
            // so it counts as a successful paste: no WM_PASTE second attempt (that
            // would paste twice into classic edit controls) and no error notification.
            let kb_err = send_ctrl_v_keybd();
            log::info!("paste: keybd_event fallback issued, last_error={kb_err}");
            if kb_err == 0 {
                return true;
            }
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

/// Ctrl+V via the legacy `keybd_event` path; returns the last Win32 error.
fn send_ctrl_v_keybd() -> u32 {
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let down = KEYBD_EVENT_FLAGS(0);
        let up = KEYEVENTF_KEYUP;
        keybd_event(VK_CONTROL.0 as u8, 0, down, 0);
        keybd_event(VK_V.0 as u8, 0, down, 0);
        thread::sleep(Duration::from_millis(15));
        keybd_event(VK_V.0 as u8, 0, up, 0);
        keybd_event(VK_CONTROL.0 as u8, 0, up, 0);
        GetLastError().0
    }
}

/// Returns how many events were inserted and the last Win32 error.
fn send_ctrl_v_input() -> (u32, u32) {
    unsafe {
        let batch = ctrl_v_inputs();
        let sent = SendInput(&batch, std::mem::size_of::<INPUT>() as i32);
        (sent, GetLastError().0)
    }
}

fn open_token(pid: u32) -> Option<HANDLE> {
    unsafe {
        let process = if pid == GetCurrentProcessId() {
            GetCurrentProcess()
        } else {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?
        };
        let mut token = HANDLE::default();
        let ok = OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok();
        if pid != GetCurrentProcessId() {
            let _ = CloseHandle(process);
        }
        ok.then_some(token)
    }
}

fn integrity_label(pid: u32) -> String {
    let Some(token) = open_token(pid) else {
        return "unavailable".to_owned();
    };
    unsafe {
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut needed);
        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(buf.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
        .is_ok();
        let _ = CloseHandle(token);
        if !ok || buf.len() < std::mem::size_of::<TOKEN_MANDATORY_LABEL>() {
            return "unavailable".to_owned();
        }
        let label = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let sid = label.Label.Sid;
        let count_ptr = GetSidSubAuthorityCount(sid);
        if count_ptr.is_null() || *count_ptr == 0 {
            return "unavailable".to_owned();
        }
        let rid = *GetSidSubAuthority(sid, (*count_ptr as u32) - 1);
        let name = match rid {
            0x1000 => "low",
            0x2000 => "medium",
            0x2100 => "medium-plus",
            0x3000 => "high",
            0x4000 => "system",
            _ => "custom",
        };
        format!("{name}/0x{rid:x}")
    }
}

fn is_elevated(pid: u32) -> Option<bool> {
    let token = open_token(pid)?;
    unsafe {
        let mut info = TOKEN_ELEVATION::default();
        let mut needed = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut info as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut needed,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok.then(|| info.TokenIsElevated != 0)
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
        let focused = if GetGUIThreadInfo(thread_id, &mut info).is_ok()
            && !info.hwndFocus.0.is_null()
        {
            Some(info.hwndFocus)
        } else {
            None
        };
        let children = child_windows(target);
        let child_classes: Vec<String> = children
            .iter()
            .map(|(h, c)| format!("{c}@{:x}", h.0 as usize))
            .collect();
        // Chromium renders page content in this child; the top-level frame
        // window ignores WM_PASTE.
        let render_child = children
            .iter()
            .find(|(_, class)| class.eq_ignore_ascii_case("Chrome_RenderWidgetHostHWND"))
            .map(|(h, _)| *h);
        let paste_target = render_child.or(focused).unwrap_or(target);
        let _ = SendMessageW(paste_target, WM_PASTE, WPARAM(0), LPARAM(0));
        log::info!(
            "paste: WM_PASTE sent to {} focused={:?} children={child_classes:?}",
            hwnd_desc(paste_target),
            focused.map(hwnd_desc)
        );
    }
}

fn child_windows(parent: HWND) -> Vec<(HWND, String)> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<(HWND, String)>) };
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, &mut buf) };
        let class = if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            "?".to_owned()
        };
        list.push((hwnd, class));
        BOOL(1)
    }
    let mut list: Vec<(HWND, String)> = Vec::new();
    unsafe {
        let _ = EnumChildWindows(
            parent,
            Some(collect),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list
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
