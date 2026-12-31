use std::os::raw::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

use core_foundation::base::TCFType;
use core_foundation::mach_port::CFMachPortRef;
use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
use core_graphics::event::{
    CGEventFlags, CGEventTapLocation, CGEventTapPlacement, CGEventTapOptions, CGEventTapProxy,
    CGEventType, EventField, KeyCode,
};
use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::{Modifier, ModifierPress};

type CGEventMask = u64;
type CGEventRef = *mut c_void;

const MASK_FLAGS: CGEventMask = 1 << (CGEventType::FlagsChanged as u64);
const MASK_KEY_DOWN: CGEventMask = 1 << (CGEventType::KeyDown as u64);
const MASK_KEY_UP: CGEventMask = 1 << (CGEventType::KeyUp as u64);
const MASK_TAP_DISABLED: CGEventMask = 1 << 63;
const EVENT_MASK: CGEventMask = MASK_FLAGS | MASK_KEY_DOWN | MASK_KEY_UP | MASK_TAP_DISABLED;
const TAP_DISABLED_BY_TIMEOUT: u32 = CGEventType::TapDisabledByTimeout as u32;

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
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
}

type CGEventTapCallBack =
    unsafe extern "C" fn(CGEventTapProxy, CGEventType, CGEventRef, *mut c_void) -> CGEventRef;

struct MonitorState {
    press: ModifierPress,
    event_tx: Sender<HotkeyEvent>,
    tap_port: CFMachPortRef,
    combo_block: Arc<AtomicBool>,
    modifier_down: Arc<AtomicBool>,
}

fn flag_for(press: ModifierPress) -> CGEventFlags {
    match press.modifier {
        Modifier::Ctrl => CGEventFlags::CGEventFlagControl,
        Modifier::Alt | Modifier::Option => CGEventFlags::CGEventFlagAlternate,
        Modifier::Shift => CGEventFlags::CGEventFlagShift,
        Modifier::Cmd => CGEventFlags::CGEventFlagCommand,
    }
}

fn is_non_modifier_keycode(code: u16) -> bool {
    !matches!(
        code,
        KeyCode::CONTROL
            | KeyCode::RIGHT_CONTROL
            | KeyCode::OPTION
            | KeyCode::RIGHT_OPTION
            | KeyCode::SHIFT
            | KeyCode::RIGHT_SHIFT
            | KeyCode::COMMAND
            | KeyCode::RIGHT_COMMAND
            | KeyCode::CAPS_LOCK
            | KeyCode::FUNCTION
    )
}

unsafe extern "C" fn callback(
    _proxy: CGEventTapProxy,
    event_type: CGEventType,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef {
    let state = unsafe { &mut *(user_info as *mut MonitorState) };
    let event_raw = event_type as u32;
    if event_raw == TAP_DISABLED_BY_TIMEOUT {
        unsafe { CGEventTapEnable(state.tap_port, true) };
        return event;
    }
  if event_raw == CGEventType::KeyDown as u32 {
        let code = unsafe { CGEventGetIntegerValueField(event, EventField::KEYBOARD_EVENT_KEYCODE) } as u16;
        if is_non_modifier_keycode(code) {
            state.combo_block.store(true, Ordering::SeqCst);
        }
        return event;
    }
    if event_raw == CGEventType::KeyUp as u32 {
        let code = unsafe { CGEventGetIntegerValueField(event, EventField::KEYBOARD_EVENT_KEYCODE) } as u16;
        if is_non_modifier_keycode(code) {
            state.combo_block.store(false, Ordering::SeqCst);
        }
        return event;
    }
    if event_raw != CGEventType::FlagsChanged as u32 {
        return event;
    }

    let flags = unsafe { CGEventGetFlags(event) };
    let required = flag_for(state.press).bits();
    let mods_mask = CGEventFlags::CGEventFlagShift.bits()
        | CGEventFlags::CGEventFlagControl.bits()
        | CGEventFlags::CGEventFlagAlternate.bits()
        | CGEventFlags::CGEventFlagCommand.bits();
    let has_required = flags & required != 0;
    let only_required = flags & mods_mask == required;

    if has_required && only_required && !state.combo_block.load(Ordering::SeqCst) {
        if !state.modifier_down.swap(true, Ordering::SeqCst) {
            let _ = state.event_tx.send(HotkeyEvent::PushToTalkPress);
        }
    } else if state.modifier_down.swap(false, Ordering::SeqCst) {
        let _ = state.event_tx.send(HotkeyEvent::PushToTalkRelease);
    }
    event
}

pub struct ModifierPttMonitor {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl ModifierPttMonitor {
    pub fn start(press: ModifierPress, event_tx: Sender<HotkeyEvent>) -> Option<ModifierPttMonitor> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let combo_block = Arc::new(AtomicBool::new(false));
        let modifier_down = Arc::new(AtomicBool::new(false));
        let handle = thread::Builder::new()
            .name("sotto-mod-ptt".into())
            .spawn(move || {
                let mut state = MonitorState {
                    press,
                    event_tx,
                    tap_port: std::ptr::null_mut(),
                    combo_block,
                    modifier_down,
                };
                let state_ptr = &mut state as *mut MonitorState;
                let tap_port = unsafe {
                    CGEventTapCreate(
                        CGEventTapLocation::Session,
                        CGEventTapPlacement::HeadInsertEventTap,
                        CGEventTapOptions::Default,
                        EVENT_MASK,
                        callback,
                        state_ptr as *mut c_void,
                    )
                };
                if tap_port.is_null() {
                    log::warn!(
                        "modifier PTT event tap failed (enable Accessibility for Sotto)"
                    );
                    return;
                }
                state.tap_port = tap_port;
                unsafe { CGEventTapEnable(tap_port, true) };

                let run_loop = CFRunLoop::get_current();
                let port = unsafe { core_foundation::mach_port::CFMachPort::wrap_under_create_rule(tap_port) };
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
                }
            })
            .ok()?;
        Some(ModifierPttMonitor {
            stop: stop_tx,
            thread: Some(handle),
        })
    }
}

impl Drop for ModifierPttMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}