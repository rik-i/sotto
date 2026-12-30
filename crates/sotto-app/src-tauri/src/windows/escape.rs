use std::sync::mpsc;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION,
    HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

pub struct EscapeCapture {
    stop: mpsc::Sender<()>,
    hook: AtomicPtr<std::ffi::c_void>,
    thread: Option<JoinHandle<()>>,
}

impl EscapeCapture {
    pub fn install(cancel_tx: mpsc::Sender<()>) -> Option<Self> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let hook_store = AtomicPtr::new(std::ptr::null_mut());
        let thread_hook = hook_store.clone();
        let thread_cancel = cancel_tx.clone();
        let handle = thread::Builder::new()
            .name("sotto-win-esc".into())
            .spawn(move || {
                let cancel_ptr = Box::into_raw(Box::new(thread_cancel));
                let hook = unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(escape_hook),
                        GetModuleHandleW(None).ok(),
                        0,
                    )
                };
                let Ok(hook) = hook else { return };
                thread_hook.store(hook.0 as *mut _, Ordering::SeqCst);
                unsafe {
                    ESCAPE_USER_DATA = cancel_ptr;
                    let mut msg = MSG::default();
                    loop {
                        if stop_rx.recv_timeout(std::time::Duration::from_millis(50)).is_ok() {
                            break;
                        }
                        while GetMessageW(&mut msg, HWND(0), 0, 0).as_bool() {
                            DispatchMessageW(&msg);
                        }
                    }
                    let _ = UnhookWindowsHookEx(hook);
                    let _ = Box::from_raw(cancel_ptr);
                    ESCAPE_USER_DATA = std::ptr::null_mut();
                }
            })
            .ok()?;
        Some(EscapeCapture {
            stop: stop_tx,
            hook: hook_store,
            thread: Some(handle),
        })
    }
}

impl Drop for EscapeCapture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

static mut ESCAPE_USER_DATA: *mut mpsc::Sender<()> = std::ptr::null_mut();

unsafe extern "system" fn escape_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code as u32 != HC_ACTION {
        return CallNextHookEx(HHOOK(0), code, wparam, lparam);
    }
    let kbd = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
    let keydown = wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize;
    if keydown && kbd.vkCode == VK_ESCAPE.0 as u32 && bare_escape_pressed() {
        if !ESCAPE_USER_DATA.is_null() {
            let tx = &*ESCAPE_USER_DATA;
            let _ = tx.send(());
        }
        return LRESULT(1);
    }
    CallNextHookEx(HHOOK(0), code, wparam, lparam)
}

fn bare_escape_pressed() -> bool {
    unsafe {
        let ctrl = GetAsyncKeyState(0x11) as u16 & 0x8000 != 0;
        let alt = GetAsyncKeyState(0x12) as u16 & 0x8000 != 0;
        let shift = GetAsyncKeyState(0x10) as u16 & 0x8000 != 0;
        let win = GetAsyncKeyState(0x5B) as u16 & 0x8000 != 0
            || GetAsyncKeyState(0x5C) as u16 & 0x8000 != 0;
        !(ctrl || alt || shift || win)
    }
}