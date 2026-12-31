use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;

use sotto_core::language::LanguageMode;
use sotto_core::shortcut::Shortcut;

#[derive(Debug)]
pub(crate) struct SettingsTestRequest {
    pub language: LanguageMode,
    pub stop_rx: Receiver<()>,
    pub result_tx: Sender<Result<String, String>>,
}

#[derive(Debug)]
pub(crate) enum HotkeyHubMsg {
    PauseRegistration,
    ResumeRegistration,
    ApplyShortcuts { push_to_talk: Shortcut, toggle: Shortcut },
    TrayToggle,
    TrayCancel,
    StartSettingsTest(SettingsTestRequest),
    Quit,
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

    /// Returns `false` when the dictation orchestrator is not running yet (models still loading).
    pub fn send(&self, msg: HotkeyHubMsg) -> bool {
        if let Some(tx) = self.tx.lock().expect("hub tx").as_ref() {
            tx.send(msg).is_ok()
        } else {
            false
        }
    }

    pub fn pause_for_capture(&self) {
        self.send(HotkeyHubMsg::PauseRegistration);
    }

    pub fn resume_after_capture(&self) {
        self.send(HotkeyHubMsg::ResumeRegistration);
    }
}

/// Returns `Err` when the combination cannot be registered globally (combo shortcuts only).
pub(crate) fn probe_combo_registration(
    app: &tauri::AppHandle,
    shortcut: &Shortcut,
) -> Result<(), String> {
    let shortcut = shortcut.clone();
    crate::hotkey_main::run_on_main(app, move || crate::hotkey_main::probe(&shortcut))??;
    Ok(())
}

pub fn channel() -> (Sender<HotkeyHubMsg>, Receiver<HotkeyHubMsg>) {
    mpsc::channel()
}