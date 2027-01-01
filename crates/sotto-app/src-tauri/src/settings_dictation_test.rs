use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use sotto_core::language::LanguageMode;
use sotto_core::settings::{SettingsStore, UiLanguage};
use sotto_core::strings::text;
use tauri::{AppHandle, Manager, State};

use crate::audio_devices::LevelMeterSlot;
use crate::hotkey_hub::{DictationActivity, HotkeyHub, HotkeyHubMsg, SettingsTestRequest};

/// How long the stop command waits for the orchestrator to return the transcript.
const RESULT_TIMEOUT: Duration = Duration::from_secs(30);

pub struct SettingsDictationTest(Mutex<Option<TestSlot>>);

impl SettingsDictationTest {
    pub fn new() -> SettingsDictationTest {
        SettingsDictationTest(Mutex::new(None))
    }
}

enum TestSlot {
    Recording(Pending),
    Finishing,
}

struct Pending {
    stop_tx: Sender<()>,
    result_rx: Receiver<Result<String, String>>,
}

#[derive(serde::Serialize)]
pub struct SettingsDictationTestResult {
    pub text: String,
}

fn ui_lang() -> UiLanguage {
    SettingsStore::for_app()
        .map(|s| s.load().ui_language)
        .unwrap_or(UiLanguage::DEFAULT)
}

#[tauri::command]
pub(crate) fn settings_dictation_test_active(slot: State<'_, SettingsDictationTest>) -> bool {
    slot.0.lock().expect("settings test").is_some()
}

#[tauri::command]
pub(crate) fn begin_settings_dictation_test(
    app: AppHandle,
    slot: State<'_, SettingsDictationTest>,
    language: String,
) -> Result<(), String> {
    let ui = ui_lang();
    let language = LanguageMode::parse(&language).map_err(|e| e.to_string())?;
    let hub = app.state::<HotkeyHub>();
    let mut guard = slot.0.lock().expect("settings test");
    if guard.is_some() {
        return Err(text(ui, "settings.test_dictation.already_recording").to_owned());
    }
    if hub.activity() == DictationActivity::Active {
        return Err(text(ui, "settings.test_dictation.busy").to_owned());
    }
    #[cfg(target_os = "macos")]
    if !crate::macos::microphone::prepare_for_input_capture(&app) {
        return Err(text(ui, "status.error.mic_denied").to_owned());
    }

    // The level meter holds its own input stream; release it before dictation opens the mic.
    if let Some(mut meter) = app.state::<LevelMeterSlot>().0.lock().expect("meter").take() {
        meter.stop();
    }

    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (result_tx, result_rx) = mpsc::channel::<Result<String, String>>();
    let request = SettingsTestRequest {
        language,
        stop_rx,
        result_tx,
    };
    if !hub.send(HotkeyHubMsg::StartSettingsTest(request)) {
        return Err(text(ui, "settings.test_dictation.no_models").to_owned());
    }
    log::info!("settings test dictation: begin language={language}");
    *guard = Some(TestSlot::Recording(Pending { stop_tx, result_rx }));
    Ok(())
}

#[tauri::command]
pub(crate) fn finish_settings_dictation_test(
    slot: State<'_, SettingsDictationTest>,
) -> Result<SettingsDictationTestResult, String> {
    let ui = ui_lang();
    let pending = {
        let mut guard = slot.0.lock().expect("settings test");
        match guard.take() {
            Some(TestSlot::Recording(pending)) => {
                *guard = Some(TestSlot::Finishing);
                pending
            }
            Some(TestSlot::Finishing) => {
                *guard = Some(TestSlot::Finishing);
                return Err(text(ui, "settings.test_dictation.busy").to_owned());
            }
            None => return Err(text(ui, "settings.test_dictation.not_recording").to_owned()),
        }
    };
    let _ = pending.stop_tx.send(());
    let result = pending.result_rx.recv_timeout(RESULT_TIMEOUT);
    slot.0.lock().expect("settings test").take();
    match result {
        Ok(Ok(text_out)) => {
            log::info!(
                "settings test dictation: finished ({} chars)",
                text_out.chars().count()
            );
            Ok(SettingsDictationTestResult { text: text_out })
        }
        Ok(Err(err)) => {
            log::warn!("settings test dictation failed: {err}");
            Err(err)
        }
        Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
            log::warn!("settings test dictation: no result from the recognizer");
            Err(text(ui, "settings.test_dictation.failed").to_owned())
        }
    }
}

pub(crate) fn cancel_settings_dictation_test(app: &AppHandle) {
    let slot = app.state::<SettingsDictationTest>();
    let Ok(mut guard) = slot.0.lock() else {
        return;
    };
    if let Some(TestSlot::Recording(pending)) = guard.take() {
        let _ = pending.stop_tx.send(());
    }
}
