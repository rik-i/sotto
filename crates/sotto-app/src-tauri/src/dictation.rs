use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use global_hotkey::GlobalHotKeyEvent;
use sotto_core::hotkey::{HotkeyAction, HotkeyEvent, HotkeyState, RecordingMode};
use sotto_core::language::{Language, LanguageMode};
use sotto_core::recognition::{Recognizer, PARTIAL_MIN_INTERVAL_MS};
use sotto_core::postprocess::postprocess;
use sotto_core::settings::SettingsStore;
use sotto_core::shortcut::{ModifierPress, Shortcut};
use tauri::{AppHandle, Emitter, Manager};

use crate::audio_devices::{classify_mic_error, open_mic_stream, resolve_input_device};
use crate::hotkey_hub::{DictationActivity, HotkeyHub, HotkeyHubMsg};
use crate::hotkeys::map_hotkey;
use crate::platform::{
    global_escape_active, overlay_supported, paste_transcript, play_record_start_if_enabled,
    play_record_stop_if_enabled, EscapeCapture, ModifierPttMonitor,
};
use crate::overlay::{
    hide_after_delay, hide_immediate, set_processing, show_recording, OverlayRuntime,
};
use crate::models_worker::RecognizerSlot;
use crate::tray_state::LastTranscript;
use crate::{DictationCancel, ShellState, StatusState, STATUS_WINDOW};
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
    let (partial_tx, partial_rx) = mpsc::channel::<(String, Option<Language>)>();
    let (cancel_tx, cancel_rx) = mpsc::channel::<()>();
    let (mic_err_tx, mic_err_rx) = mpsc::channel::<()>();
    {
        let signals = app.state::<DictationCancel>();
        *signals.0.lock().expect("cancel") = Some(cancel_tx.clone());
    }
    let _ = crate::hotkey_main::init();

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
                mic_err_rx,
                mic_err_tx,
            )
        })
        .expect("orch");
}

fn recognition_thread(
    recognizer: Arc<Recognizer>,
    rx: Receiver<RtCommand>,
    partial_tx: Sender<(String, Option<Language>)>,
) {
    let mut session = None;
    let mut last_partial_at = std::time::Instant::now()
        .checked_sub(Duration::from_millis(PARTIAL_MIN_INTERVAL_MS))
        .unwrap_or_else(std::time::Instant::now);
    let mut last_language: Option<Option<Language>> = None;
    for cmd in rx {
        match cmd {
            RtCommand::Start(mode) => {
                session = recognizer.start(mode).ok();
                last_partial_at = std::time::Instant::now()
                    .checked_sub(Duration::from_millis(PARTIAL_MIN_INTERVAL_MS))
                    .unwrap_or_else(std::time::Instant::now);
                last_language = None;
            }
            RtCommand::Audio(chunk) => {
                let Some(active) = session.as_mut() else { continue };
                if let Ok(update) = active.push(&chunk) {
                    let partial = update
                        .partial
                        .or_else(|| active.partial().map(str::to_owned))
                        .unwrap_or_default();
                    let language_changed = last_language != Some(update.language);
                    let due = last_partial_at.elapsed()
                        >= Duration::from_millis(PARTIAL_MIN_INTERVAL_MS);
                    if language_changed || due {
                        last_language = Some(update.language);
                        last_partial_at = std::time::Instant::now();
                        let _ = partial_tx.send((partial, update.language));
                    }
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
    partial_rx: Receiver<(String, Option<Language>)>,
    cancel_rx: Receiver<()>,
    cancel_tx: Sender<()>,
    hub_rx: Receiver<HotkeyHubMsg>,
    mic_err_rx: Receiver<()>,
    mic_err_tx: Sender<()>,
) {
    #[cfg(target_os = "macos")]
    let _ = crate::macos::accessibility::is_trusted(true);
    let hub = app.state::<HotkeyHub>();
    let mut bindings = HotkeyBindings::new();
    let (mod_tx, mod_rx) = mpsc::channel::<HotkeyEvent>();
    bindings.wire_modifier_channel(mod_tx);
    if let Err(err) = bindings.apply(&app, &ptt, &toggle) {
        show_shortcut_error(&app, &err);
    }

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
    let mut overlay_resolved: Option<Language> = None;

    loop {
        if app
            .state::<crate::Quitting>()
            .0
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            discard_recording(
                &app,
                &hub,
                &mut fsm,
                &mut mic,
                &mut escape_capture,
                &rt_tx,
                &mut overlay_runtime,
            );
            bindings.unregister_all(&app);
            break;
        }
        while let Ok(msg) = hub_rx.try_recv() {
            match msg {
                HotkeyHubMsg::PauseRegistration => {
                    bindings.pause(&app);
                    paused = true;
                }
                HotkeyHubMsg::ResumeRegistration => {
                    if let Err(err) = bindings.apply(&app, &active_ptt, &active_toggle) {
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
                        &mut overlay_resolved,
                        overlay_audio_tx.clone(),
                        mic_err_tx.clone(),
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
                    if let Err(err) = bindings.apply(&app, &active_ptt, &active_toggle) {
                        show_shortcut_error(&app, &err);
                    }
                }
                HotkeyHubMsg::Quit => {
                    discard_recording(
                        &app,
                        &hub,
                        &mut fsm,
                        &mut mic,
                        &mut escape_capture,
                        &rt_tx,
                        &mut overlay_runtime,
                    );
                    bindings.unregister_all(&app);
                    return;
                }
            }
        }

        if mic.is_some() && mic_err_rx.try_recv().is_ok() {
            discard_recording(
                &app,
                &hub,
                &mut fsm,
                &mut mic,
                &mut escape_capture,
                &rt_tx,
                &mut overlay_runtime,
            );
            let ui = app
                .state::<Mutex<ShellState>>()
                .lock()
                .expect("shell")
                .ui_language;
            show_error_forced(&app, text(ui, "status.error.mic_disconnected").to_owned());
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
                &mut overlay_resolved,
                overlay_audio_tx.clone(),
                mic_err_tx.clone(),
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

        while let Ok((partial, language)) = partial_rx.try_recv() {
            if !partial.is_empty() {
                overlay_partial = partial.clone();
            }
            overlay_resolved = language;
            update_shell(&app, |shell| {
                if shell.status == StatusState::Recording && !partial.is_empty() {
                    shell.partial = partial;
                }
            });
            emit_refresh(&app);
            let _ = overlay_runtime.tick_emit(&app, &overlay_partial, overlay_language, overlay_resolved);
        }
        let _ = overlay_runtime.tick_emit(&app, &overlay_partial, overlay_language, overlay_resolved);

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
            &mut overlay_resolved,
            overlay_audio_tx.clone(),
            mic_err_tx.clone(),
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
    overlay_resolved: &mut Option<Language>,
    overlay_audio_tx: Sender<Vec<f32>>,
    mic_err_tx: Sender<()>,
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
            *overlay_resolved = match language {
                LanguageMode::Fixed(lang) => Some(lang),
                LanguageMode::Auto => None,
            };
            let _ = rt_tx.send(RtCommand::Start(language));
            match open_mic(rt_tx.clone(), overlay_audio_tx, mic_err_tx.clone()) {
                Ok(stream) => {
                    *mic = Some(stream);
                    *escape_capture = EscapeCapture::install(cancel_tx.clone());
                    let global_esc = global_escape_active(escape_capture);
                    play_record_start_if_enabled();
                    if overlay_supported() {
                        show_recording(app, overlay_runtime, language);
                    }
                    set_recording(app, mode, global_esc);
                }
                Err(err) => {
                    hub.set_activity(DictationActivity::Idle);
                    show_error_forced(app, err);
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
            set_processing(
                app,
                overlay_runtime,
                overlay_partial,
                *overlay_language,
                *overlay_resolved,
            );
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
    crate::shell_report::enter_error(app, err.to_owned(), true);
    sync_tray_from_app(app);
}

struct HotkeyBindings {
    ptt_id: u32,
    toggle_id: u32,
    modifier_ptt: Option<ModifierPttMonitor>,
    modifier_press: Option<ModifierPress>,
    mod_tx: Option<Sender<HotkeyEvent>>,
    #[cfg(all(unix, not(target_os = "macos")))]
    portal: Option<crate::linux::PortalHotkeys>,
}

impl HotkeyBindings {
    fn new() -> HotkeyBindings {
        HotkeyBindings {
            ptt_id: 0,
            toggle_id: 0,
            modifier_ptt: None,
            modifier_press: None,
            mod_tx: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            portal: None,
        }
    }

    fn wire_modifier_channel(&mut self, tx: Sender<HotkeyEvent>) {
        self.mod_tx = Some(tx);
    }

    fn pause(&mut self, app: &AppHandle) {
        self.unregister_all(app);
    }

    fn apply(&mut self, app: &AppHandle, ptt: &Shortcut, toggle: &Shortcut) -> Result<(), String> {
        self.unregister_all(app);
        #[cfg(all(unix, not(target_os = "macos")))]
        if crate::linux::session::is_wayland()
            && let Some(tx) = self.mod_tx.clone()
        {
            match crate::linux::PortalHotkeys::start(ptt, toggle, tx) {
                Ok(portal) => {
                    self.portal = Some(portal);
                    clear_wayland_notice(app);
                    return Ok(());
                }
                Err(err) => {
                    log::warn!("Wayland portal shortcuts unavailable: {err}");
                    set_wayland_notice(app);
                    let ui = app
                        .state::<Mutex<ShellState>>()
                        .lock()
                        .expect("shell")
                        .ui_language;
                    return Err(text(ui, "status.error.shortcut_not_registered").to_owned());
                }
            }
        }
        let ptt_combo = match ptt {
            Shortcut::ModifierOnly(press) => {
                self.modifier_press = Some(*press);
                let tx = self
                    .mod_tx
                    .clone()
                    .ok_or_else(|| "modifier channel missing".to_string())?;
                self.modifier_ptt = Some(
                    ModifierPttMonitor::start(*press, tx)
                        .ok_or_else(|| {
                            let ui = app
                                .state::<Mutex<ShellState>>()
                                .lock()
                                .expect("shell")
                                .ui_language;
                            text(ui, "status.error.modifier_ptt_unavailable").to_owned()
                        })?,
                );
                None
            }
            Shortcut::Combo { .. } => Some(ptt.clone()),
        };
        let toggle = toggle.clone();
        let ids = crate::hotkey_main::run_on_main(app, move || {
            crate::hotkey_main::apply_combos(ptt_combo.as_ref(), &toggle)
        })?;
        match ids {
            Ok(ids) => {
                self.ptt_id = ids.0;
                self.toggle_id = ids.1;
                Ok(())
            }
            Err(_) => {
                let ui = app
                    .state::<Mutex<ShellState>>()
                    .lock()
                    .expect("shell")
                    .ui_language;
                Err(text(ui, "status.error.shortcut_not_registered").to_owned())
            }
        }
    }

    fn unregister_all(&mut self, app: &AppHandle) {
        let _ = crate::hotkey_main::run_on_main(app, crate::hotkey_main::pause);
        self.modifier_ptt.take();
        self.modifier_press = None;
        self.ptt_id = 0;
        self.toggle_id = 0;
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            self.portal.take();
        }
    }

    fn map_global(&self, event: GlobalHotKeyEvent) -> Option<HotkeyEvent> {
        map_hotkey(event, self.ptt_id, self.toggle_id)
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
    let result = paste_transcript(&committed, settings_focused);
    crate::paste_messages::report_paste_result(app, &result);
    fsm.note_idle();
    hub.set_activity(DictationActivity::Idle);
    hide_after_delay(app.clone(), overlay_runtime);
}

fn open_mic(
    rt_tx: Sender<RtCommand>,
    overlay_tx: Sender<Vec<f32>>,
    mic_err_tx: Sender<()>,
) -> Result<cpal::Stream, String> {
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let ui = settings.ui_language;
    #[cfg(target_os = "macos")]
    if crate::macos::microphone::is_denied() {
        return Err(text(ui, "status.error.mic_denied").to_owned());
    }
    let device = resolve_input_device(&settings).map_err(|err| classify_mic_error(&err, ui))?;
    open_mic_stream(
        device,
        move |chunk| {
            let _ = rt_tx.send(RtCommand::Audio(chunk.to_vec()));
            let _ = overlay_tx.send(chunk.to_vec());
        },
        move || {
            let _ = mic_err_tx.send(());
        },
    )
    .map_err(|err| classify_mic_error(&err, ui))
}

fn discard_recording(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    mic: &mut Option<cpal::Stream>,
    escape_capture: &mut Option<EscapeCapture>,
    rt_tx: &Sender<RtCommand>,
    overlay_runtime: &mut OverlayRuntime,
) {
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

fn show_error_forced(app: &AppHandle, message: String) {
    crate::shell_report::enter_error(app, message, true);
    sync_tray_from_app(app);
}

#[cfg(all(unix, not(target_os = "macos")))]
fn set_wayland_notice(app: &AppHandle) {
    update_shell(app, |shell| {
        shell.notice = Some(text(shell.ui_language, "status.wayland.hotkeys").to_owned());
    });
    emit_refresh(app);
}

#[cfg(all(unix, not(target_os = "macos")))]
fn clear_wayland_notice(app: &AppHandle) {
    update_shell(app, |shell| {
        if shell.notice.as_deref() == Some(text(shell.ui_language, "status.wayland.hotkeys")) {
            shell.notice = None;
        }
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
    sync_tray_from_app(app);
}