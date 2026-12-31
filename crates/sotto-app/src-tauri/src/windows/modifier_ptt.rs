use std::sync::mpsc;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};

use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::{Modifier, ModifierPress};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

pub struct ModifierPttMonitor {
    stop: mpsc::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl ModifierPttMonitor {
    pub fn start(press: ModifierPress, event_tx: Sender<HotkeyEvent>) -> Option<ModifierPttMonitor> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sotto-win-mod-ptt".into())
            .spawn(move || {
                let mut armed = false;
                while stop_rx.recv_timeout(std::time::Duration::from_millis(12)).is_err() {
                    let alone = modifier_alone(press);
                    let combo = modifier_in_combo(press);
                    if alone && !armed {
                        armed = true;
                        let _ = event_tx.send(HotkeyEvent::PushToTalkPress);
                    } else if armed && (!alone || combo) {
                        armed = false;
                        let _ = event_tx.send(HotkeyEvent::PushToTalkRelease);
                    }
                }
            })
            .ok()?;
        Some(ModifierPttMonitor {
            stop: stop_tx,
            thread: Some(thread),
        })
    }
}

impl Drop for ModifierPttMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = self.thread.take().unwrap().join();
    }
}

fn vk_for(press: ModifierPress) -> u16 {
    match press.modifier {
        Modifier::Ctrl => if press.right { 0xA3 } else { 0xA2 },
        Modifier::Alt | Modifier::Option => if press.right { 0xA5 } else { 0xA4 },
        Modifier::Shift => if press.right { 0xA1 } else { 0xA0 },
        Modifier::Cmd => if press.right { 0x5C } else { 0x5B },
    }
}

fn modifier_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

fn modifier_alone(press: ModifierPress) -> bool {
    let vk = vk_for(press);
    if !modifier_down(vk) {
        return false;
    }
    let checks: &[(u16, u16)] = &[
        (0xA2, 0xA3),
        (0xA4, 0xA5),
        (0xA0, 0xA1),
        (0x5B, 0x5C),
    ];
    for &(left, right) in checks {
        if left != vk && modifier_down(left) {
            return false;
        }
        if right != vk && modifier_down(right) {
            return false;
        }
    }
  for alpha in 0x41u16..=0x5A {
        if modifier_down(alpha) {
            return false;
        }
    }
    modifier_down(vk)
}

fn modifier_in_combo(press: ModifierPress) -> bool {
    let vk = vk_for(press);
    if !modifier_down(vk) {
        return false;
    }
    for alpha in 0x41u16..=0x5A {
        if modifier_down(alpha) {
            return true;
        }
    }
    false
}