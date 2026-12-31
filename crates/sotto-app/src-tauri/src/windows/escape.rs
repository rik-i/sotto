use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_UP, MSG, PM_REMOVE, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

pub struct EscapeCapture {
    stop: mpsc::Sender<()>,
    #[allow(dead_code)]
    hook: Arc<AtomicPtr<std::ffi::c_void>>,
    thread: Option<JoinHandle<()>>,
}

impl EscapeCapture {
    pub fn install(cancel_tx: mpsc::Sender<()>) -> Option<Self> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let hook_store = Arc::new(AtomicPtr::new(std::ptr::null_mut()));
        let thread_hook = Arc::clone(&hook_store);
        let thread_cancel = cancel_tx.clone();
        let held_at_start = escape_down();
        let handle = thread::Builder::new()
            .name("sotto-win-esc".into())
            .spawn(move || {
                ESCAPE_HELD.store(held_at_start, Ordering::SeqCst);
                let cancel_ptr = Box::into_raw(Box::new(thread_cancel));
                let hook = unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(escape_hook),
                        HINSTANCE::default(),
                        0,
                    )
                };
                let Ok(hook) = hook else { return };
                thread_hook.store(hook.0 as *mut _, Ordering::SeqCst);
                unsafe {
                    ESCAPE_USER_DATA = cancel_ptr;
                    let mut msg = MSG::default();
                    let hwnd_all = HWND(std::ptr::null_mut());
                    loop {
                        if stop_rx.try_recv().is_ok() {
                            break;
                        }
                        while PeekMessageW(&mut msg, hwnd_all, 0, 0, PM_REMOVE).0 != 0 {
                            DispatchMessageW(&msg);
                        }
                        thread::sleep(std::time::Duration::from_millis(10));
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
static ESCAPE_HELD: AtomicBool = AtomicBool::new(false);

fn null_hook() -> HHOOK {
    HHOOK(std::ptr::null_mut())
}

unsafe extern "system" fn escape_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code as u32 != HC_ACTION {
        return unsafe { CallNextHookEx(null_hook(), code, wparam, lparam) };
    }
    let kbd = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    if kbd.vkCode != VK_ESCAPE.0 as u32 {
        return unsafe { CallNextHookEx(null_hook(), code, wparam, lparam) };
    }
    let key_up = (kbd.flags.0 & LLKHF_UP.0) != 0
        || wparam.0 == windows::Win32::UI::WindowsAndMessaging::WM_KEYUP as usize
        || wparam.0 == windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYUP as usize;
    if key_up {
        ESCAPE_HELD.store(false, Ordering::SeqCst);
        return unsafe { CallNextHookEx(null_hook(), code, wparam, lparam) };
    }
    let keydown = wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize;
    if !keydown {
        return unsafe { CallNextHookEx(null_hook(), code, wparam, lparam) };
    }
    if ESCAPE_HELD.swap(true, Ordering::SeqCst) {
        return LRESULT(1);
    }
    if bare_escape_pressed() {
        unsafe {
            if !ESCAPE_USER_DATA.is_null() {
                let tx = &*ESCAPE_USER_DATA;
                let _ = tx.send(());
            }
        }
        return LRESULT(1);
    }
    unsafe { CallNextHookEx(null_hook(), code, wparam, lparam) }
}

fn escape_down() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 }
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