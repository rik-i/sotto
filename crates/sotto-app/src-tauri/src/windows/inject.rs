use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SendMessageW, WM_PASTE,
};

static PASTE_TARGET_HWND: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

pub fn remember_paste_target() {
    unsafe {
        let hwnd = GetForegroundWindow();
        PASTE_TARGET_HWND.store(hwnd.0, Ordering::SeqCst);
    }
}

pub fn send_ctrl_v() -> bool {
    thread::sleep(Duration::from_millis(30));
    unsafe {
        let target = paste_target_window();
        if target.0.is_null() {
            return false;
        }
        if send_ctrl_v_input(target) {
            return true;
        }
        send_wm_paste(target)
    }
}

fn paste_target_window() -> HWND {
    unsafe {
        let stored = PASTE_TARGET_HWND.load(Ordering::SeqCst);
        let hwnd = HWND(stored);
        if !stored.is_null() && IsWindow(hwnd).as_bool() {
            return hwnd;
        }
        GetForegroundWindow()
    }
}

fn send_ctrl_v_input(target: HWND) -> bool {
    unsafe {
        let fg_thread = GetWindowThreadProcessId(target, None);
        let our_thread = GetCurrentThreadId();
        let attached =
            fg_thread != our_thread && AttachThreadInput(our_thread, fg_thread, true).as_bool();
        let batch = ctrl_v_inputs();
        let sent = SendInput(&batch, std::mem::size_of::<INPUT>() as i32) == batch.len() as u32;
        if attached {
            let _ = AttachThreadInput(our_thread, fg_thread, false);
        }
        sent
    }
}

fn send_wm_paste(target: HWND) -> bool {
    unsafe {
        if target.0.is_null() {
            return false;
        }
        SendMessageW(target, WM_PASTE, WPARAM(0), LPARAM(0));
        true
    }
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