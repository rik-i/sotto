#![cfg(target_os = "macos")]

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use sotto_core::hotkey::{HotkeyAction, HotkeyEvent, HotkeyState, RecordingMode};
use sotto_core::language::LanguageMode;
use sotto_core::recognition::Recognizer;
use sotto_core::resample::capture_to_session_rate;
use sotto_core::settings::SettingsStore;
use sotto_core::shortcut::{Key, Modifier, ModifierPress, Shortcut};
use tauri::{AppHandle, Emitter, Manager};

use crate::macos::accessibility::is_trusted;
use crate::macos::escape::EscapeCapture;
use crate::macos::paste::{paste_transcript, PasteResult};
use crate::models_worker::RecognizerSlot;
use crate::{show_status, DictationCancel, ShellState, StatusState, STATUS_WINDOW};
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

fn orchestrator(
    app: AppHandle,
    ptt: Shortcut,
    toggle: Shortcut,
    rt_tx: Sender<RtCommand>,
    partial_rx: Receiver<String>,
    cancel_rx: Receiver<()>,
    cancel_tx: Sender<()>,
) {
    let _ = is_trusted(true);
    let manager = GlobalHotKeyManager::new().expect("hotkeys");
    let ptt_hotkey = shortcut_to_hotkey(ptt).expect("push-to-talk shortcut");
    let toggle_hotkey = shortcut_to_hotkey(toggle).expect("toggle shortcut");
    let ptt_id = ptt_hotkey.id;
    let toggle_id = toggle_hotkey.id;
    let _ = manager.register(ptt_hotkey);
    let _ = manager.register(toggle_hotkey);

    let mut fsm = HotkeyState::idle();
    let mut mic: Option<cpal::Stream> = None;
    let mut escape_capture: Option<EscapeCapture> = None;

    loop {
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
            set_phase(&app, StatusState::Idle);
            update_shell(&app, |shell| {
                shell.partial.clear();
                shell.notice = None;
            });
            emit_refresh(&app);
        }

        while let Ok(partial) = partial_rx.try_recv() {
            update_shell(&app, |shell| {
                if shell.status == StatusState::Recording {
                    shell.partial = partial;
                }
            });
            emit_refresh(&app);
        }

        let event = match GlobalHotKeyEvent::receiver().recv_timeout(Duration::from_millis(30)) {
            Ok(ev) => ev,
            Err(_) => continue,
        };
        let Some(hk) = map_hotkey(event, ptt_id, toggle_id) else { continue };
        let action = fsm.handle(hk);
        match action {
            HotkeyAction::Ignore => {}
            HotkeyAction::StartRecording(mode) => {
                let language = SettingsStore::for_app()
                    .map(|s| s.load().language)
                    .unwrap_or(LanguageMode::DEFAULT);
                let _ = rt_tx.send(RtCommand::Start(language));
                match open_mic(rt_tx.clone()) {
                    Ok(stream) => {
                        mic = Some(stream);
                        escape_capture = EscapeCapture::install(cancel_tx.clone());
                        let global_esc = is_trusted(false) && escape_capture.is_some();
                        show_status(&app);
                        set_recording(&app, mode, global_esc);
                    }
                    Err(err) => {
                        show_error(&app, err);
                        fsm.note_idle();
                    }
                }
            }
            HotkeyAction::StopRecordingCommit => {
                if let Some(esc) = escape_capture.take() {
                    drop(esc);
                }
                mic.take();
                fsm.note_transcribing();
                set_phase(&app, StatusState::Transcribing);
                let (done_tx, done_rx) = mpsc::channel();
                let _ = rt_tx.send(RtCommand::Stop(done_tx));
                let text = done_rx.recv().unwrap_or_default();
                fsm.note_pasting();
                set_phase(&app, StatusState::Pasting);
                finish_paste(&app, &mut fsm, text);
            }
            HotkeyAction::CancelRecording => {
                if let Some(esc) = escape_capture.take() {
                    drop(esc);
                }
                mic.take();
                let _ = rt_tx.send(RtCommand::Cancel);
                fsm.note_idle();
                set_phase(&app, StatusState::Idle);
            }
            _ => {}
        }
    }
}

fn finish_paste(app: &AppHandle, fsm: &mut HotkeyState, raw_text: String) {
    let settings = SettingsStore::for_app().map(|s| s.load()).unwrap_or_default();
    let settings_focused = app
        .webview_windows()
        .values()
        .any(|w| w.label() != STATUS_WINDOW && w.is_focused().unwrap_or(false));
    let result = paste_transcript(&raw_text, &settings, settings_focused);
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

fn open_mic(rt_tx: Sender<RtCommand>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("no microphone")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate().0;
    let channels = config.channels();
    let err_fn = |e| log::error!("mic: {e}");
    let stream = device
        .build_input_stream(
            &config.clone().into(),
            move |data: &[f32], _| {
                let session = capture_to_session_rate(data, channels, rate);
                if !session.is_empty() {
                    let _ = rt_tx.send(RtCommand::Audio(session));
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn shortcut_to_hotkey(shortcut: Shortcut) -> Result<HotKey, String> {
    match shortcut {
        Shortcut::ModifierOnly(_) => Err("modifier-only shortcut not registered yet".into()),
        Shortcut::Combo { modifiers, key } => Ok(HotKey::new(
            Some(shortcut_modifiers(&modifiers)),
            key_to_code(key)?,
        )),
    }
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
        shell.status = status;
        if status != StatusState::Recording {
            shell.recording_mode = None;
        }
    });
    emit_refresh(app);
}

fn show_error(app: &AppHandle, message: String) {
    show_status(app);
    update_shell(app, |shell| {
        shell.status = StatusState::Error;
        shell.error = Some(message);
    });
    emit_refresh(app);
}

fn update_shell(app: &AppHandle, update: impl FnOnce(&mut ShellState)) {
    let state = app.state::<Mutex<ShellState>>();
    update(&mut state.lock().expect("shell"));
}

fn emit_refresh(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
}