use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

use sotto_core::shortcut::Shortcut;

#[derive(Debug)]
pub(crate) enum HotkeyHubMsg {
    PauseRegistration,
    ResumeRegistration,
    ApplyShortcuts { push_to_talk: Shortcut, toggle: Shortcut },
    TrayToggle,
    TrayCancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DictationActivity {
    Idle,
    Active,
}

pub(crate) struct HotkeyHub {
    tx: Mutex<Option<Sender<HotkeyHubMsg>>>,
    activity: Mutex<DictationActivity>,
    pending: Mutex<Option<(Shortcut, Shortcut)>>,
}

impl HotkeyHub {
    pub fn new() -> HotkeyHub {
        HotkeyHub {
            tx: Mutex::new(None),
            activity: Mutex::new(DictationActivity::Idle),
            pending: Mutex::new(None),
        }
    }

    pub fn bind(&self, tx: Sender<HotkeyHubMsg>) {
        *self.tx.lock().expect("hub tx") = Some(tx);
        if let Some((ptt, toggle)) = self.pending.lock().expect("pending").take() {
            self.send(HotkeyHubMsg::ApplyShortcuts {
                push_to_talk: ptt,
                toggle,
            });
        }
    }

    pub fn set_activity(&self, activity: DictationActivity) {
        *self.activity.lock().expect("activity") = activity;
        if activity == DictationActivity::Idle
            && let Some((ptt, toggle)) = self.pending.lock().expect("pending").take()
        {
            self.send(HotkeyHubMsg::ApplyShortcuts {
                push_to_talk: ptt,
                toggle,
            });
        }
    }

    pub fn activity(&self) -> DictationActivity {
        *self.activity.lock().expect("activity")
    }

    pub fn queue_shortcuts(&self, push_to_talk: Shortcut, toggle: Shortcut) {
        *self.pending.lock().expect("pending") = Some((push_to_talk.clone(), toggle.clone()));
        if self.activity() == DictationActivity::Idle {
            self.send(HotkeyHubMsg::ApplyShortcuts {
                push_to_talk,
                toggle,
            });
            *self.pending.lock().expect("pending") = None;
        }
    }

    pub fn send(&self, msg: HotkeyHubMsg) {
        if let Some(tx) = self.tx.lock().expect("hub tx").as_ref() {
            let _ = tx.send(msg);
        }
    }

    pub fn pause_for_capture(&self) {
        self.send(HotkeyHubMsg::PauseRegistration);
    }

    pub fn resume_after_capture(&self) {
        self.send(HotkeyHubMsg::ResumeRegistration);
    }
}

static PROBE_MANAGER: OnceLock<global_hotkey::GlobalHotKeyManager> = OnceLock::new();

/// Returns `Err` when the combination cannot be registered globally (combo shortcuts only).
pub(crate) fn probe_combo_registration(shortcut: &Shortcut) -> Result<(), String> {
    match shortcut {
        Shortcut::ModifierOnly(_) => Ok(()),
        Shortcut::Combo { .. } => {
            let manager = PROBE_MANAGER.get_or_init(|| {
                global_hotkey::GlobalHotKeyManager::new().expect("probe hotkey manager")
            });
            let hotkey = super::dictation::hotkey_from_shortcut(shortcut)?;
            manager.register(hotkey).map_err(|e| e.to_string())?;
            let _ = manager.unregister(hotkey);
            Ok(())
        }
    }
}

pub fn channel() -> (Sender<HotkeyHubMsg>, Receiver<HotkeyHubMsg>) {
    mpsc::channel()
}