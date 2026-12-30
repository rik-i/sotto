use std::os::raw::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

use core_foundation::base::TCFType;
use core_foundation::mach_port::CFMachPortRef;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
use core_graphics::event::{
    CGEventFlags, CGEventTapLocation, CGEventTapPlacement, CGEventTapOptions, CGEventTapProxy,
    CGEventType, EventField, KeyCode,
};
use core_graphics::event_source::CGEventSourceStateID;

type CGEventRef = *mut c_void;
type CGEventMask = u64;

const MASK_KEY_DOWN: CGEventMask = 1 << (CGEventType::KeyDown as u64);
const MASK_KEY_UP: CGEventMask = 1 << (CGEventType::KeyUp as u64);
const MASK_TAP_DISABLED: CGEventMask = 1 << 63;
const EVENT_MASK: CGEventMask = MASK_KEY_DOWN | MASK_KEY_UP | MASK_TAP_DISABLED;
const TAP_DISABLED_BY_TIMEOUT: u32 = CGEventType::TapDisabledByTimeout as u32;
const KEY_DOWN: u32 = CGEventType::KeyDown as u32;
const KEY_UP: u32 = CGEventType::KeyUp as u32;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreate(
        tap: CGEventTapLocation,
        place: CGEventTapPlacement,
        options: CGEventTapOptions,
        events_of_interest: CGEventMask,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;

    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}

type CGEventTapCallBack =
    unsafe extern "C" fn(CGEventTapProxy, CGEventType, CGEventRef, *mut c_void) -> CGEventRef;

struct TapUserData {
    cancel_tx: mpsc::Sender<()>,
    suppress_until_release: Arc<AtomicBool>,
    tap_port: CFMachPortRef,
}

unsafe extern "C" fn tap_callback(
    _proxy: CGEventTapProxy,
    event_type: CGEventType,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef {
    let data = unsafe { &*(user_info as *const TapUserData) };
    let event_raw = event_type as u32;
    if event_raw == TAP_DISABLED_BY_TIMEOUT {
        unsafe { CGEventTapEnable(data.tap_port, true) };
        return event;
    }
    if event_raw == KEY_UP
        && unsafe { CGEventGetIntegerValueField(event, EventField::KEYBOARD_EVENT_KEYCODE) }
            == KeyCode::ESCAPE as i64
    {
        data.suppress_until_release.store(false, Ordering::SeqCst);
        return event;
    }
    if event_raw != KEY_DOWN {
        return event;
    }
    if unsafe { CGEventGetIntegerValueField(event, EventField::KEYBOARD_EVENT_KEYCODE) }
        != KeyCode::ESCAPE as i64
    {
        return event;
    }
    if unsafe { CGEventGetIntegerValueField(event, EventField::KEYBOARD_EVENT_AUTOREPEAT) } != 0 {
        return event;
    }
    let flags = unsafe { CGEventGetFlags(event) };
    let mods = CGEventFlags::CGEventFlagShift.bits()
        | CGEventFlags::CGEventFlagControl.bits()
        | CGEventFlags::CGEventFlagAlternate.bits()
        | CGEventFlags::CGEventFlagCommand.bits();
    if flags & mods != 0 {
        return event;
    }
    if data.suppress_until_release.load(Ordering::SeqCst) {
        return event;
    }
  let _ = data.cancel_tx.send(());
    std::ptr::null_mut()
}

fn escape_down_at_install() -> bool {
    unsafe {
        CGEventSourceKeyState(CGEventSourceStateID::CombinedSessionState as i32, KeyCode::ESCAPE)
    }
}

/// Global Escape capture while this guard is alive (requires Accessibility).
pub struct EscapeCapture {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl EscapeCapture {
    pub fn install(cancel_tx: mpsc::Sender<()>) -> Option<EscapeCapture> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let suppress = Arc::new(AtomicBool::new(escape_down_at_install()));

        let handle = thread::Builder::new()
            .name("sotto-esc".into())
            .spawn(move || {
                let boxed = Box::new(TapUserData {
                    cancel_tx,
                    suppress_until_release: suppress,
                    tap_port: std::ptr::null_mut(),
                });
                let user_ptr = Box::into_raw(boxed);

                let tap_port = unsafe {
                    CGEventTapCreate(
                        CGEventTapLocation::Session,
                        CGEventTapPlacement::HeadInsertEventTap,
                        CGEventTapOptions::Default,
                        EVENT_MASK,
                        tap_callback,
                        user_ptr as *mut c_void,
                    )
                };
                if tap_port.is_null() {
                    unsafe {
                        let _ = Box::from_raw(user_ptr);
                    }
                    return;
                }
                unsafe {
                    (*user_ptr).tap_port = tap_port;
                    CGEventTapEnable(tap_port, true);
                }

                let run_loop = CFRunLoop::get_current();
                let port = unsafe { core_foundation::mach_port::CFMachPort::wrap_under_get_rule(tap_port) };
                if let Ok(source) = port.create_runloop_source(0) {
                    unsafe {
                        run_loop.add_source(&source, kCFRunLoopCommonModes);
                    }
                }

                while stop_rx.recv_timeout(std::time::Duration::from_millis(100)).is_err() {
                    let _ = unsafe {
                        CFRunLoop::run_in_mode(
                            core_foundation::runloop::kCFRunLoopDefaultMode,
                            std::time::Duration::from_millis(100),
                            false,
                        )
                    };
                }
                unsafe {
                    CGEventTapEnable(tap_port, false);
                    let _ = Box::from_raw(user_ptr);
                }
            })
            .ok()?;

        Some(EscapeCapture {
            stop: stop_tx,
            thread: Some(handle),
        })
    }
}

impl Drop for EscapeCapture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
