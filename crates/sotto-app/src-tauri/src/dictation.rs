#![cfg(target_os = "macos")]

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use sotto_core::hotkey::{HotkeyAction, HotkeyEvent, HotkeyState, RecordingMode};
use sotto_core::language::LanguageMode;
use sotto_core::recognition::Recognizer;
use sotto_core::postprocess::postprocess;
use sotto_core::settings::SettingsStore;
use sotto_core::shortcut::{Key, Modifier, ModifierPress, Shortcut};
use tauri::{AppHandle, Emitter, Manager};

use crate::audio_devices::{open_mic_stream, resolve_input_device};
use crate::hotkey_hub::{DictationActivity, HotkeyHub, HotkeyHubMsg};
use crate::macos::accessibility::is_trusted;
use crate::macos::escape::EscapeCapture;
use crate::macos::modifier_ptt::ModifierPttMonitor;
use crate::macos::paste::{paste_transcript, PasteResult};
use crate::macos::sound::{play_record_start_if_enabled, play_record_stop_if_enabled};
use crate::overlay::{
    hide_after_delay, hide_immediate, set_processing, show_recording, OverlayRuntime,
};
use crate::models_worker::RecognizerSlot;
use crate::tray_state::LastTranscript;
use crate::{show_status, DictationCancel, ShellState, StatusState, STATUS_WINDOW};
#[cfg(target_os = "macos")]
use crate::tray_menu::sync_tray_from_app;
use sotto_core::strings::text;

enum RtCommand {
    Start(LanguageMode),
    Audio(Vec<f32>),
    Stop(Sender<String>),
    Cancel,
}

pub fn start(app: &AppHandle) {
    let Some(recognizer) = app
        .state::<RecognizerSlot>()
        .0
        .lock()
        .expect("recognizer")
        .clone()
    else {
        return;
    };

    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();

    let (rt_tx, rt_rx) = mpsc::channel::<RtCommand>();
    let (partial_tx, partial_rx) = mpsc::channel::<String>();
    let (cancel_tx, cancel_rx) = mpsc::channel::<()>();
    {
        let signals = app.state::<DictationCancel>();
        *signals.0.lock().expect("cancel") = Some(cancel_tx.clone());
    }

    thread::Builder::new()
        .name("sotto-rt".into())
        .spawn(move || recognition_thread(recognizer, rt_rx, partial_tx))
        .expect("rt");

    let (hub_tx, hub_rx) = crate::hotkey_hub::channel();
    app.state::<HotkeyHub>().bind(hub_tx);

    let app = app.clone();
    thread::Builder::new()
        .name("sotto-orch".into())
        .spawn(move || {
            orchestrator(
                app,
                settings.push_to_talk_shortcut,
                settings.toggle_shortcut,
                rt_tx,
                partial_rx,
                cancel_rx,
                cancel_tx,
                hub_rx,
            )
        })
        .expect("orch");
}

fn recognition_thread(recognizer: Arc<Recognizer>, rx: Receiver<RtCommand>, partial_tx: Sender<String>) {
    let mut session = None;
    for cmd in rx {
        match cmd {
            RtCommand::Start(mode) => {
                session = recognizer.start(mode).ok();
            }
            RtCommand::Audio(chunk) => {
                let Some(active) = session.as_mut() else { continue };
                if let Ok(update) = active.push(&chunk)
                    && let Some(partial) = update.partial.or_else(|| active.partial().map(str::to_owned))
                {
                    let _ = partial_tx.send(partial);
                }
            }
            RtCommand::Stop(reply) => {
                let text = session
                    .take()
                    .and_then(|mut active| active.finish().ok())
                    .map(|t| t.text)
                    .unwrap_or_default();
                let _ = reply.send(text);
            }
            RtCommand::Cancel => {
                if let Some(mut active) = session.take() {
                    active.cancel();
                    let _ = active.finish();
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn orchestrator(
    app: AppHandle,
    ptt: Shortcut,
    toggle: Shortcut,
    rt_tx: Sender<RtCommand>,
    partial_rx: Receiver<String>,
    cancel_rx: Receiver<()>,
    cancel_tx: Sender<()>,
    hub_rx: Receiver<HotkeyHubMsg>,
) {
    let _ = is_trusted(true);
    let hub = app.state::<HotkeyHub>();
    let mut bindings = HotkeyBindings::new();
    if let Err(err) = bindings.apply(&ptt, &toggle) {
        show_shortcut_error(&app, &err);
    }
    let (mod_tx, mod_rx) = mpsc::channel::<HotkeyEvent>();
    bindings.wire_modifier_channel(mod_tx);

    let mut fsm = HotkeyState::idle();
    let mut mic: Option<cpal::Stream> = None;
    let mut escape_capture: Option<EscapeCapture> = None;
    let mut active_ptt = ptt;
    let mut active_toggle = toggle;
    let mut paused = false;
    let (overlay_audio_tx, overlay_audio_rx) = mpsc::channel::<Vec<f32>>();
    let mut overlay_runtime = OverlayRuntime::new();
    let mut overlay_partial = String::new();
    let mut overlay_language = LanguageMode::DEFAULT;

    loop {
        while let Ok(msg) = hub_rx.try_recv() {
            match msg {
                HotkeyHubMsg::PauseRegistration => {
                    bindings.pause();
                    paused = true;
                }
                HotkeyHubMsg::ResumeRegistration => {
                    if let Err(err) = bindings.apply(&active_ptt, &active_toggle) {
                        show_shortcut_error(&app, &err);
                    }
                    paused = false;
                }
                HotkeyHubMsg::TrayToggle => {
                    let action = fsm.handle(HotkeyEvent::TogglePress);
                    process_hotkey_action(
                        &app,
                        &hub,
                        &mut fsm,
                        &mut mic,
                        &mut escape_capture,
                        &rt_tx,
                        &cancel_tx,
                        &mut overlay_runtime,
                        &overlay_partial,
                        &mut overlay_language,
                        overlay_audio_tx.clone(),
                        action,
                    );
                }
                HotkeyHubMsg::TrayCancel => {
                    if mic.is_some() {
                        let _ = cancel_tx.send(());
                    }
                }
                HotkeyHubMsg::ApplyShortcuts {
                    push_to_talk,
                    toggle: new_toggle,
                } => {
                    active_ptt = push_to_talk;
                    active_toggle = new_toggle;
                    if paused {
                        continue;
                    }
                    if let Err(err) = bindings.apply(&active_ptt, &active_toggle) {
                        show_shortcut_error(&app, &err);
                    }
                }
            }
        }

        while let Ok(event) = mod_rx.try_recv() {
            let action = fsm.handle(event);
            process_hotkey_action(
                &app,
                &hub,
                &mut fsm,
                &mut mic,
                &mut escape_capture,
                &rt_tx,
                &cancel_tx,
                &mut overlay_runtime,
                &overlay_partial,
                &mut overlay_language,
                overlay_audio_tx.clone(),
                action,
            );
        }
        while let Ok(chunk) = overlay_audio_rx.try_recv() {
            let _ = overlay_runtime.push_audio(&chunk);
        }
        while let Ok(()) = cancel_rx.try_recv() {
            if mic.is_none() {
                continue;
            }
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            mic.take();
            let _ = fsm.handle(HotkeyEvent::Escape);
            let _ = rt_tx.send(RtCommand::Cancel);
            hub.set_activity(DictationActivity::Idle);
            hide_immediate(&app, &mut overlay_runtime);
            overlay_partial.clear();
            set_phase(&app, StatusState::Idle);
            update_shell(&app, |shell| {
                shell.partial.clear();
                shell.notice = None;
            });
            emit_refresh(&app);
        }

        while let Ok(partial) = partial_rx.try_recv() {
            overlay_partial = partial.clone();
            update_shell(&app, |shell| {
                if shell.status == StatusState::Recording {
                    shell.partial = partial;
                }
            });
            emit_refresh(&app);
            let _ = overlay_runtime.tick_emit(&app, &overlay_partial, overlay_language);
        }
        let _ = overlay_runtime.tick_emit(&app, &overlay_partial, overlay_language);

        let event = match GlobalHotKeyEvent::receiver().recv_timeout(Duration::from_millis(30)) {
            Ok(ev) => ev,
            Err(_) => continue,
        };
        let Some(hk) = bindings.map_global(event) else { continue };
        let action = fsm.handle(hk);
        process_hotkey_action(
            &app,
            &hub,
            &mut fsm,
            &mut mic,
            &mut escape_capture,
            &rt_tx,
            &cancel_tx,
            &mut overlay_runtime,
            &overlay_partial,
            &mut overlay_language,
            overlay_audio_tx.clone(),
            action,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn process_hotkey_action(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    mic: &mut Option<cpal::Stream>,
    escape_capture: &mut Option<EscapeCapture>,
    rt_tx: &Sender<RtCommand>,
    cancel_tx: &Sender<()>,
    overlay_runtime: &mut OverlayRuntime,
    overlay_partial: &str,
    overlay_language: &mut LanguageMode,
    overlay_audio_tx: Sender<Vec<f32>>,
    action: HotkeyAction,
) {
    match action {
        HotkeyAction::Ignore => {}
        HotkeyAction::StartRecording(mode) => {
            hub.set_activity(DictationActivity::Active);
            let language = SettingsStore::for_app()
                .map(|s| s.load().language)
                .unwrap_or(LanguageMode::DEFAULT);
            *overlay_language = language;
            let _ = rt_tx.send(RtCommand::Start(language));
            match open_mic(rt_tx.clone(), overlay_audio_tx) {
                Ok(stream) => {
                    *mic = Some(stream);
                    *escape_capture = EscapeCapture::install(cancel_tx.clone());
                    let global_esc = is_trusted(false) && escape_capture.is_some();
                    play_record_start_if_enabled();
                    show_recording(app, overlay_runtime, language);
                    show_status(app);
                    set_recording(app, mode, global_esc);
                }
                Err(err) => {
                    hub.set_activity(DictationActivity::Idle);
                    show_error(app, err);
                    fsm.note_idle();
                }
            }
        }
        HotkeyAction::StopRecordingCommit => {
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            mic.take();
            play_record_stop_if_enabled();
            set_processing(app, overlay_runtime, overlay_partial, *overlay_language);
            fsm.note_transcribing();
            set_phase(app, StatusState::Transcribing);
            let (done_tx, done_rx) = mpsc::channel();
            let _ = rt_tx.send(RtCommand::Stop(done_tx));
            let text = done_rx.recv().unwrap_or_default();
            fsm.note_pasting();
            set_phase(app, StatusState::Pasting);
            finish_paste(app, hub, fsm, text, overlay_runtime);
        }
        HotkeyAction::CancelRecording => {
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            mic.take();
            let _ = rt_tx.send(RtCommand::Cancel);
            hub.set_activity(DictationActivity::Idle);
            hide_immediate(app, overlay_runtime);
            fsm.note_idle();
            set_phase(app, StatusState::Idle);
        }
        _ => {}
    }
}

fn show_shortcut_error(app: &AppHandle, err: &str) {
    show_status(app);
    update_shell(app, |shell| {
        shell.status = StatusState::Error;
        shell.error = Some(err.to_owned());
    });
    emit_refresh(app);
}

struct HotkeyBindings {
    manager: GlobalHotKeyManager,
    ptt_combo: Option<HotKey>,
    toggle_combo: Option<HotKey>,
    ptt_id: u32,
    toggle_id: u32,
    modifier_ptt: Option<ModifierPttMonitor>,
    modifier_press: Option<ModifierPress>,
    mod_tx: Option<Sender<HotkeyEvent>>,
}

impl HotkeyBindings {
    fn new() -> HotkeyBindings {
        HotkeyBindings {
            manager: GlobalHotKeyManager::new().expect("hotkeys"),
            ptt_combo: None,
            toggle_combo: None,
            ptt_id: 0,
            toggle_id: 0,
            modifier_ptt: None,
            modifier_press: None,
            mod_tx: None,
        }
    }

    fn wire_modifier_channel(&mut self, tx: Sender<HotkeyEvent>) {
        self.mod_tx = Some(tx);
    }

    fn pause(&mut self) {
        self.unregister_all();
    }

    fn apply(&mut self, ptt: &Shortcut, toggle: &Shortcut) -> Result<(), String> {
        self.unregister_all();
        match ptt {
            Shortcut::ModifierOnly(press) => {
                self.modifier_press = Some(*press);
                let tx = self
                    .mod_tx
                    .clone()
                    .ok_or_else(|| "modifier channel missing".to_string())?;
                self.modifier_ptt = Some(
                    ModifierPttMonitor::start(*press, tx)
                        .ok_or_else(|| "modifier push-to-talk unavailable".to_string())?,
                );
            }
            Shortcut::Combo { .. } => {
                let hotkey = hotkey_from_shortcut(ptt)?;
                self.ptt_id = hotkey.id;
                self.manager
                    .register(hotkey)
                    .map_err(|e| format!("push-to-talk: {e}"))?;
                self.ptt_combo = Some(hotkey);
            }
        }
        let toggle_key = hotkey_from_shortcut(toggle)?;
        self.toggle_id = toggle_key.id;
        self.manager
            .register(toggle_key)
            .map_err(|e| format!("toggle: {e}"))?;
        self.toggle_combo = Some(toggle_key);
        Ok(())
    }

    fn unregister_all(&mut self) {
        if let Some(h) = self.ptt_combo.take() {
            let _ = self.manager.unregister(h);
        }
        if let Some(h) = self.toggle_combo.take() {
            let _ = self.manager.unregister(h);
        }
        self.modifier_ptt.take();
        self.modifier_press = None;
        self.ptt_id = 0;
        self.toggle_id = 0;
    }

    fn map_global(&self, event: GlobalHotKeyEvent) -> Option<HotkeyEvent> {
        map_hotkey(event, self.ptt_id, self.toggle_id)
    }
}

pub(crate) fn hotkey_from_shortcut(shortcut: &Shortcut) -> Result<HotKey, String> {
    match shortcut {
        Shortcut::ModifierOnly(_) => Err("use modifier monitor".into()),
        Shortcut::Combo { modifiers, key } => Ok(HotKey::new(
            Some(shortcut_modifiers(modifiers)),
            key_to_code(*key)?,
        )),
    }
}

fn finish_paste(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    raw_text: String,
    overlay_runtime: &mut OverlayRuntime,
) {
    let settings = SettingsStore::for_app().map(|s| s.load()).unwrap_or_default();
    let committed = postprocess(&raw_text, &settings);
    if !committed.trim().is_empty() {
        *app.state::<LastTranscript>().0.lock().expect("last") = Some(committed.clone());
    }
    let settings_focused = app
        .webview_windows()
        .values()
        .any(|w| w.label() != STATUS_WINDOW && w.is_focused().unwrap_or(false));
    let result = paste_transcript(&committed, &settings, settings_focused);
    let error = match result {
        PasteResult::Nothing => None,
        PasteResult::Pasted => None,
        PasteResult::SkippedAppFocused => {
            Some("Paste skipped: a Sotto window is focused. Transcript is on the clipboard.".into())
        }
        PasteResult::LeftOnClipboard => Some("Paste injection failed. Transcript is on the clipboard.".into()),
        PasteResult::Blocked(msg) => Some(msg),
    };
    update_shell(app, |shell| {
        shell.status = StatusState::Idle;
        shell.recording_mode = None;
        shell.partial.clear();
        shell.error = error;
    });
    emit_refresh(app);
    fsm.note_idle();
    hub.set_activity(DictationActivity::Idle);
    hide_after_delay(app.clone(), overlay_runtime);
}

fn map_hotkey(event: GlobalHotKeyEvent, ptt_id: u32, toggle_id: u32) -> Option<HotkeyEvent> {
    match event.id {
        id if id == ptt_id => Some(match event.state {
            HotKeyState::Pressed => HotkeyEvent::PushToTalkPress,
            HotKeyState::Released => HotkeyEvent::PushToTalkRelease,
        }),
        id if id == toggle_id => Some(match event.state {
            HotKeyState::Pressed => HotkeyEvent::TogglePress,
            HotKeyState::Released => HotkeyEvent::ToggleRelease,
        }),
        _ => None,
    }
}

fn open_mic(rt_tx: Sender<RtCommand>, overlay_tx: Sender<Vec<f32>>) -> Result<cpal::Stream, String> {
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let device = resolve_input_device(&settings)?;
    open_mic_stream(device, move |chunk| {
        let _ = rt_tx.send(RtCommand::Audio(chunk.to_vec()));
        let _ = overlay_tx.send(chunk.to_vec());
    })
}

fn shortcut_modifiers(modifiers: &[ModifierPress]) -> Modifiers {
    let mut out = Modifiers::empty();
    for press in modifiers {
        match press.modifier {
            Modifier::Ctrl => out |= Modifiers::CONTROL,
            Modifier::Alt | Modifier::Option => out |= Modifiers::ALT,
            Modifier::Shift => out |= Modifiers::SHIFT,
            Modifier::Cmd => out |= Modifiers::SUPER,
        }
    }
    out
}

fn key_to_code(key: Key) -> Result<Code, String> {
    Ok(match key {
        Key::Space => Code::Space,
        Key::Letter(c) => match c.to_ascii_lowercase() {
            'a' => Code::KeyA,
            'b' => Code::KeyB,
            'c' => Code::KeyC,
            'd' => Code::KeyD,
            'e' => Code::KeyE,
            'f' => Code::KeyF,
            'g' => Code::KeyG,
            'h' => Code::KeyH,
            'i' => Code::KeyI,
            'j' => Code::KeyJ,
            'k' => Code::KeyK,
            'l' => Code::KeyL,
            'm' => Code::KeyM,
            'n' => Code::KeyN,
            'o' => Code::KeyO,
            'p' => Code::KeyP,
            'q' => Code::KeyQ,
            'r' => Code::KeyR,
            's' => Code::KeyS,
            't' => Code::KeyT,
            'u' => Code::KeyU,
            'v' => Code::KeyV,
            'w' => Code::KeyW,
            'x' => Code::KeyX,
            'y' => Code::KeyY,
            'z' => Code::KeyZ,
            _ => return Err(format!("unsupported key {c}")),
        },
        other => return Err(format!("unsupported key {other:?}")),
    })
}

fn set_recording(app: &AppHandle, mode: RecordingMode, global_escape: bool) {
    update_shell(app, |shell| {
        shell.status = StatusState::Recording;
        shell.recording_mode = Some(mode);
        shell.error = None;
        shell.notice = if global_escape {
            None
        } else {
            Some(text(shell.ui_language, "status.escape.local_only").to_owned())
        };
    });
    emit_refresh(app);
}

fn set_phase(app: &AppHandle, status: StatusState) {
    update_shell(app, |shell| {
        let from = shell.status;
        shell.status = status;
        if status != StatusState::Recording {
            shell.recording_mode = None;
        }
        crate::shell_report::log_status_change(from, status);
    });
    emit_refresh(app);
}

fn show_error(app: &AppHandle, message: String) {
    crate::shell_report::enter_error(app, message, false);
    #[cfg(target_os = "macos")]
    sync_tray_from_app(app);
}

fn update_shell(app: &AppHandle, update: impl FnOnce(&mut ShellState)) {
    let state = app.state::<Mutex<ShellState>>();
    update(&mut state.lock().expect("shell"));
}

fn emit_refresh(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
    #[cfg(target_os = "macos")]
    sync_tray_from_app(app);
}