use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::OnceLock;
use std::thread::ThreadId;

use global_hotkey::hotkey::HotKey;
use global_hotkey::GlobalHotKeyManager;
use sotto_core::shortcut::Shortcut;
use tauri::AppHandle;

use crate::hotkeys::hotkey_from_shortcut;

static HOTKEY_UI_THREAD: OnceLock<ThreadId> = OnceLock::new();

thread_local! {
    static MANAGER: RefCell<Option<MainHotkeys>> = const { RefCell::new(None) };
}

fn on_hotkey_ui_thread() -> bool {
    HOTKEY_UI_THREAD.get() == Some(&std::thread::current().id())
}

struct MainHotkeys {
    manager: GlobalHotKeyManager,
    ptt: Option<HotKey>,
    toggle: Option<HotKey>,
}

impl MainHotkeys {
    fn new() -> Result<Self, String> {
        Ok(MainHotkeys {
            manager: GlobalHotKeyManager::new().map_err(|e| e.to_string())?,
            ptt: None,
            toggle: None,
        })
    }

    fn unregister_all(&mut self) {
        if let Some(h) = self.ptt.take() {
            let _ = self.manager.unregister(h);
        }
        if let Some(h) = self.toggle.take() {
            let _ = self.manager.unregister(h);
        }
    }
}

pub fn init() -> Result<(), String> {
    let _ = HOTKEY_UI_THREAD.get_or_init(|| std::thread::current().id());
    MANAGER.with(|slot| {
        if slot.borrow().is_none() {
            *slot.borrow_mut() = Some(MainHotkeys::new()?);
        }
        Ok(())
    })
}

pub fn pause() {
    MANAGER.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.unregister_all();
        }
    });
}

pub fn apply_combos(ptt: Option<&Shortcut>, toggle: &Shortcut) -> Result<(u32, u32), String> {
    MANAGER.with(|slot| {
        let mut guard = slot.borrow_mut();
        let state = guard
            .as_mut()
            .ok_or_else(|| "hotkey manager is not initialized".to_owned())?;
        state.unregister_all();
        if let Some(ptt) = ptt {
            let hotkey = hotkey_from_shortcut(ptt)?;
            state
                .manager
                .register(hotkey)
                .map_err(|e| format!("push-to-talk: {e}"))?;
            state.ptt = Some(hotkey);
        }
        let toggle_key = hotkey_from_shortcut(toggle)?;
        state
            .manager
            .register(toggle_key)
            .map_err(|e| format!("toggle: {e}"))?;
        state.toggle = Some(toggle_key);
        Ok((
            state.ptt.map(|h| h.id).unwrap_or(0),
            state.toggle.map(|h| h.id).unwrap_or(0),
        ))
    })
}

pub fn probe(shortcut: &Shortcut) -> Result<(), String> {
    match shortcut {
        Shortcut::ModifierOnly(_) => Ok(()),
        Shortcut::Combo { .. } => MANAGER.with(|slot| {
            let mut guard = slot.borrow_mut();
            let state = guard
                .as_mut()
                .ok_or_else(|| "hotkey manager is not initialized".to_owned())?;
            let hotkey = hotkey_from_shortcut(shortcut)?;
            state.manager.register(hotkey).map_err(|e| e.to_string())?;
            let _ = state.manager.unregister(hotkey);
            Ok(())
        }),
    }
}

pub fn run_on_main<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    if on_hotkey_ui_thread() {
        return Ok(f());
    }
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|_| "main thread dropped hotkey work".to_owned())
}

/// Run hotkey hub side effects on the next main-loop turn so invoke handlers can return first.
pub fn defer_on_main_loop<F>(app: &AppHandle, f: F)
where
    F: FnOnce() + Send + 'static,
{
    let app = app.clone();
    let _ = app.run_on_main_thread(f);
}