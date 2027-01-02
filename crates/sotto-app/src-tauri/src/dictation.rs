use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::StreamTrait;
use global_hotkey::GlobalHotKeyEvent;
use sotto_core::hotkey::{HotkeyAction, HotkeyEvent, HotkeyState, RecordingMode};
use sotto_core::language::{Language, LanguageMode};
use sotto_core::recognition::{RecognitionError, Recognizer, Transcript, PARTIAL_MIN_INTERVAL_MS};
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
use crate::{language_label, DictationCancel, ShellState, StatusState, STATUS_WINDOW};
use crate::tray_menu::sync_tray_from_app;
use sotto_core::strings::text;

enum RtCommand {
    Start(LanguageMode),
    Audio(Vec<f32>),
    Stop(Sender<Result<Transcript, RecognitionError>>),
    Cancel,
}

struct OverlayState {
    runtime: OverlayRuntime,
    partial: String,
    language: LanguageMode,
    resolved: Option<Language>,
}

impl OverlayState {
    fn new() -> OverlayState {
        OverlayState {
            runtime: OverlayRuntime::new(),
            partial: String::new(),
            language: LanguageMode::DEFAULT,
            resolved: None,
        }
    }
}

/// State of a dictation started from the settings window's test button.
#[derive(Default)]
struct TestState {
    language: Option<LanguageMode>,
    result: Option<Sender<Result<String, String>>>,
    stop_rx: Option<Receiver<()>>,
}

impl TestState {
    fn is_active(&self) -> bool {
        self.result.is_some()
    }

    fn reply(&mut self, value: Result<String, String>) {
        self.stop_rx = None;
        if let Some(tx) = self.result.take() {
            let _ = tx.send(value);
        }
    }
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
        .map(|s| s.load_migrated())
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
    let mut chunks: u64 = 0;
    let mut samples: u64 = 0;
    let mut peak: f32 = 0.0;
    let mut logged_partial = false;
    let mut started_at = std::time::Instant::now();
    // Why the running dictation cannot produce a transcript (e.g. the language pack is not
    // installed in automatic mode); reported on Stop instead of an empty transcript.
    let mut pending_error: Option<RecognitionError> = None;
    for cmd in rx {
        match cmd {
            RtCommand::Start(mode) => {
                chunks = 0;
                samples = 0;
                peak = 0.0;
                logged_partial = false;
                pending_error = None;
                started_at = std::time::Instant::now();
                let setup_at = std::time::Instant::now();
                match recognizer.start(mode) {
                    Ok(active) => {
                        log::info!(
                            "recognizer session started: mode={mode:?} pack={} setup={:?}",
                            match mode {
                                LanguageMode::Fixed(lang) => lang.pack(),
                                LanguageMode::Auto => "-",
                            },
                            setup_at.elapsed()
                        );
                        session = Some(active);
                    }
                    Err(err) => {
                        log::error!(
                            "recognizer session failed: mode={mode:?} setup={:?}: {err}",
                            setup_at.elapsed()
                        );
                        pending_error = Some(err);
                        session = None;
                    }
                }
                last_partial_at = std::time::Instant::now()
                    .checked_sub(Duration::from_millis(PARTIAL_MIN_INTERVAL_MS))
                    .unwrap_or_else(std::time::Instant::now);
                last_language = None;
            }
            RtCommand::Audio(chunk) => {
                if chunks == 0 {
                    log::info!("first audio chunk: {} samples", chunk.len());
                }
                chunks += 1;
                samples += chunk.len() as u64;
                for sample in &chunk {
                    peak = peak.max(sample.abs());
                }
                let Some(active) = session.as_mut() else { continue };
                match active.push(&chunk) {
                    Ok(update) => {
                        let partial = update
                            .partial
                            .or_else(|| active.partial().map(str::to_owned))
                            .unwrap_or_default();
                        if !partial.is_empty() && !logged_partial {
                            logged_partial = true;
                            log::info!(
                                "first partial after {:?}: {partial}",
                                started_at.elapsed()
                            );
                        }
                        let language_changed = last_language != Some(update.language);
                        let due = last_partial_at.elapsed()
                            >= Duration::from_millis(PARTIAL_MIN_INTERVAL_MS);
                        if language_changed || due {
                            last_language = Some(update.language);
                            last_partial_at = std::time::Instant::now();
                            let _ = partial_tx.send((partial, update.language));
                        }
                    }
                    Err(err) => {
                        log::error!("recognition push failed: {err}");
                        pending_error = Some(err);
                    }
                }
            }
            RtCommand::Stop(reply) => {
                let finish_at = std::time::Instant::now();
                log::info!(
                    "recognition stop: chunks={chunks} samples={samples} audio={:.3}s peak={peak:.4} session={}",
                    samples as f64 / 16000.0,
                    session.is_some()
                );
                let active = session.take();
                let result = match pending_error.take() {
                    Some(err) => Err(err),
                    None => match active {
                        Some(mut active) => active.finish(),
                        None => Ok(Transcript::default()),
                    },
                };
                match &result {
                    Ok(transcript) => log::info!(
                        "recognition finish={:?} text={} chars language={:?}",
                        finish_at.elapsed(),
                        transcript.text.chars().count(),
                        transcript.language.map(|l| l.code())
                    ),
                    Err(err) => log::warn!(
                        "recognition finish={:?} failed: {err}",
                        finish_at.elapsed()
                    ),
                }
                let _ = reply.send(result);
            }
            RtCommand::Cancel => {
                pending_error = None;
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
    } else {
        log::info!("hotkeys active: push_to_talk={ptt}, toggle={toggle}");
        #[cfg(target_os = "macos")]
        set_macos_hotkey_notices(&app, &toggle);
    }

    let mut fsm = HotkeyState::idle();
    let mut mic: Option<cpal::Stream> = None;
    let mut escape_capture: Option<EscapeCapture> = None;
    let mut active_ptt = ptt;
    let mut active_toggle = toggle;
    let mut paused = false;
    let (overlay_audio_tx, overlay_audio_rx) = mpsc::channel::<Vec<f32>>();
    let mut overlay = OverlayState::new();
    let mut test = TestState::default();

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
                &mut overlay,
                &mut test,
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
                    log::info!("tray toggle requested");
                    let action = fsm.handle(HotkeyEvent::TogglePress);
                    process_hotkey_action(
                        &app,
                        &hub,
                        &mut fsm,
                        &mut mic,
                        &mut escape_capture,
                        &rt_tx,
                        &cancel_tx,
                        &mut overlay,
                        &mut test,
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
                HotkeyHubMsg::StartSettingsTest(request) => {
                    test.stop_rx = Some(request.stop_rx);
                    test.result = Some(request.result_tx);
                    test.language = Some(request.language);
                    let action = fsm.handle(HotkeyEvent::TogglePress);
                    if matches!(action, HotkeyAction::StartRecording(_)) {
                        process_hotkey_action(
                            &app,
                            &hub,
                            &mut fsm,
                            &mut mic,
                            &mut escape_capture,
                            &rt_tx,
                            &cancel_tx,
                            &mut overlay,
                            &mut test,
                            overlay_audio_tx.clone(),
                            mic_err_tx.clone(),
                            action,
                        );
                    } else {
                        let ui = ui_lang(&app);
                        test.reply(Err(text(ui, "settings.test_dictation.busy").to_owned()));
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
                        &mut overlay,
                        &mut test,
                    );
                    bindings.unregister_all(&app);
                    return;
                }
            }
        }

        // The settings window asked to stop its test dictation: commit like a toggle press.
        if test.stop_rx.as_ref().is_some_and(|rx| rx.try_recv().is_ok()) {
            test.stop_rx = None;
            let action = fsm.handle(HotkeyEvent::TogglePress);
            process_hotkey_action(
                &app,
                &hub,
                &mut fsm,
                &mut mic,
                &mut escape_capture,
                &rt_tx,
                &cancel_tx,
                &mut overlay,
                &mut test,
                overlay_audio_tx.clone(),
                mic_err_tx.clone(),
                action,
            );
        }

        if mic.is_some() && mic_err_rx.try_recv().is_ok() {
            discard_recording(
                &app,
                &hub,
                &mut fsm,
                &mut mic,
                &mut escape_capture,
                &rt_tx,
                &mut overlay,
                &mut test,
            );
            let ui = ui_lang(&app);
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
                &mut overlay,
                &mut test,
                overlay_audio_tx.clone(),
                mic_err_tx.clone(),
                action,
            );
        }
        while let Ok(chunk) = overlay_audio_rx.try_recv() {
            let _ = overlay.runtime.push_audio(&chunk);
        }
        while let Ok(()) = cancel_rx.try_recv() {
            if mic.is_none() {
                continue;
            }
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            stop_mic(&mut mic);
            let _ = fsm.handle(HotkeyEvent::Escape);
            let _ = rt_tx.send(RtCommand::Cancel);
            hub.set_activity(DictationActivity::Idle);
            hide_immediate(&app, &mut overlay.runtime);
            overlay.partial.clear();
            test.reply(Ok(String::new()));
            set_phase(&app, StatusState::Idle);
            update_shell(&app, |shell| {
                shell.partial.clear();
                shell.notice = None;
            });
            emit_refresh(&app);
        }

        while let Ok((partial, language)) = partial_rx.try_recv() {
            if !partial.is_empty() {
                overlay.partial = partial.clone();
            }
            overlay.resolved = language;
            update_shell(&app, |shell| {
                if shell.status == StatusState::Recording && !partial.is_empty() {
                    shell.partial = partial;
                }
            });
            emit_refresh(&app);
            if test.is_active() {
                let _ = app.emit_to(
                    crate::SETTINGS_WINDOW,
                    "settings-test-partial",
                    overlay.partial.clone(),
                );
            }
            let _ = overlay.runtime.tick_emit(&app, &overlay.partial, overlay.language, overlay.resolved);
        }
        let _ = overlay.runtime.tick_emit(&app, &overlay.partial, overlay.language, overlay.resolved);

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
            &mut overlay,
            &mut test,
            overlay_audio_tx.clone(),
            mic_err_tx.clone(),
            action,
        );
    }
}

fn ui_lang(app: &AppHandle) -> sotto_core::settings::UiLanguage {
    app.state::<Mutex<ShellState>>()
        .lock()
        .expect("shell")
        .ui_language
}

/// Stops the capture stream explicitly.
///
/// On macOS cpal's input stream can stay alive after being dropped: for a non-default
/// device it registers a disconnect listener that holds a clone of the stream, forming a
/// reference cycle, so the audio unit keeps delivering callbacks forever. `pause()` stops
/// the audio unit, which ends the callbacks regardless.
fn stop_mic(mic: &mut Option<cpal::Stream>) {
    if let Some(stream) = mic.take() {
        let _ = stream.pause();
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
    overlay: &mut OverlayState,
    test: &mut TestState,
    overlay_audio_tx: Sender<Vec<f32>>,
    mic_err_tx: Sender<()>,
    action: HotkeyAction,
) {
    match action {
        HotkeyAction::Ignore => {}
        HotkeyAction::StartRecording(mode) => {
            #[cfg(target_os = "windows")]
            crate::windows::remember_paste_target();
            let start_at = std::time::Instant::now();
            hub.set_activity(DictationActivity::Active);
            let language = test.language.take().unwrap_or_else(|| {
                SettingsStore::for_app()
                    .map(|s| s.load().language)
                    .unwrap_or(LanguageMode::DEFAULT)
            });
            overlay.language = language;
            overlay.resolved = match language {
                LanguageMode::Fixed(lang) => Some(lang),
                LanguageMode::Auto => None,
            };
            let _ = rt_tx.send(RtCommand::Start(language));
            #[cfg(target_os = "macos")]
            log::info!(
                "microphone authorization: {:?}",
                crate::macos::microphone::is_granted()
            );
            let mic_at = std::time::Instant::now();
            match open_mic(app, rt_tx.clone(), overlay_audio_tx, mic_err_tx.clone()) {
                Ok(stream) => {
                    let mic_open_elapsed = mic_at.elapsed();
                    *mic = Some(stream);
                    *escape_capture = EscapeCapture::install(cancel_tx.clone());
                    let global_esc = global_escape_active(escape_capture);
                    play_record_start_if_enabled();
                    if overlay_supported() {
                        show_recording(app, &mut overlay.runtime, language);
                    }
                    set_recording(app, mode, global_esc);
                    log::info!(
                        "dictation started: mode={mode:?} mic_open={:?} total={:?}",
                        mic_open_elapsed,
                        start_at.elapsed()
                    );
                }
                Err(err) => {
                    hub.set_activity(DictationActivity::Idle);
                    test.reply(Err(err.clone()));
                    show_error_forced(app, err);
                    fsm.note_idle();
                }
            }
        }
        HotkeyAction::StopRecordingCommit => {
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            stop_mic(mic);
            play_record_stop_if_enabled();
            set_processing(
                app,
                &mut overlay.runtime,
                &overlay.partial,
                overlay.language,
                overlay.resolved,
            );
            fsm.note_transcribing();
            set_phase(app, StatusState::Transcribing);
            let stop_at = std::time::Instant::now();
            let (done_tx, done_rx) = mpsc::channel();
            let _ = rt_tx.send(RtCommand::Stop(done_tx));
            let result = done_rx.recv().unwrap_or_else(|_| Ok(Transcript::default()));
            let transcript = match result {
                Ok(transcript) => transcript,
                Err(RecognitionError::PackMissing(language)) => {
                    let ui = ui_lang(app);
                    let message = text(ui, "status.error.pack_missing").replace(
                        "{language}",
                        &language_label(ui, LanguageMode::Fixed(language)),
                    );
                    log::warn!(
                        "recognition stopped: language pack missing: language={} pack={}",
                        language.code(),
                        language.pack()
                    );
                    finish_pack_missing(app, hub, fsm, test, overlay, message);
                    return;
                }
                Err(err) => {
                    log::error!("recognition failed: {err}");
                    Transcript::default()
                }
            };
            let text = transcript.text;
            let language = transcript.language.or(overlay.resolved);
            log::info!(
                "dictation stopped: raw={} chars recognition={:?}",
                text.chars().count(),
                stop_at.elapsed()
            );
            if let Some(reply) = test.result.take() {
                test.stop_rx = None;
                finish_test(app, hub, fsm, text, language, overlay, reply);
            } else {
                fsm.note_pasting();
                set_phase(app, StatusState::Pasting);
                finish_paste(app, hub, fsm, text, language, &mut overlay.runtime);
            }
        }
        HotkeyAction::CancelRecording => {
            if let Some(esc) = escape_capture.take() {
                drop(esc);
            }
            stop_mic(mic);
            let _ = rt_tx.send(RtCommand::Cancel);
            hub.set_activity(DictationActivity::Idle);
            hide_immediate(app, &mut overlay.runtime);
            test.reply(Ok(String::new()));
            fsm.note_idle();
            set_phase(app, StatusState::Idle);
        }
        _ => {}
    }
}

/// Finishes a settings-window test dictation: hands the text back to the settings window
/// instead of pasting it into the focused app.
fn finish_test(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    raw_text: String,
    language: Option<Language>,
    overlay: &mut OverlayState,
    reply: Sender<Result<String, String>>,
) {
    let settings = SettingsStore::for_app().map(|s| s.load()).unwrap_or_default();
    let committed = postprocess(&raw_text, &settings, language);
    if settings.log_transcript {
        log::info!(
            "settings test dictation finished: raw={} chars, text={} chars, transcript={:?}",
            raw_text.chars().count(),
            committed.chars().count(),
            committed
        );
    } else {
        log::info!(
            "settings test dictation finished: raw={} chars, text={} chars (text not logged)",
            raw_text.chars().count(),
            committed.chars().count()
        );
    }
    let _ = reply.send(Ok(committed));
    fsm.note_idle();
    hub.set_activity(DictationActivity::Idle);
    hide_after_delay(app.clone(), &mut overlay.runtime);
    overlay.partial.clear();
    set_phase(app, StatusState::Idle);
    update_shell(app, |shell| shell.partial.clear());
    emit_refresh(app);
}

/// Ends a dictation whose language pack is not installed: the recording is discarded, the
/// user sees how to download the pack, and nothing is pasted.
fn finish_pack_missing(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    test: &mut TestState,
    overlay: &mut OverlayState,
    message: String,
) {
    hub.set_activity(DictationActivity::Idle);
    hide_immediate(app, &mut overlay.runtime);
    overlay.partial.clear();
    test.stop_rx = None;
    test.reply(Err(message.clone()));
    fsm.note_idle();
    update_shell(app, |shell| shell.partial.clear());
    show_error_forced(app, message);
    emit_refresh(app);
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
    language: Option<Language>,
    overlay_runtime: &mut OverlayRuntime,
) {
    let settings = SettingsStore::for_app().map(|s| s.load()).unwrap_or_default();
    let committed = postprocess(&raw_text, &settings, language);
    if settings.log_transcript {
        log::info!(
            "transcript: raw={} chars, text={} chars, text={:?}",
            raw_text.chars().count(),
            committed.chars().count(),
            committed
        );
    } else {
        log::info!(
            "transcript: raw={} chars, text={} chars (text not logged)",
            raw_text.chars().count(),
            committed.chars().count()
        );
    }
    if !committed.trim().is_empty() {
        *app.state::<LastTranscript>().0.lock().expect("last") = Some(committed.clone());
    }
    let settings_focused = crate::settings_window_focused(app);
    let paste_at = std::time::Instant::now();
    let result = paste_transcript(&committed, settings_focused);
    log::info!(
        "paste: result={result:?} settings_focused={settings_focused} text={} chars took={:?}",
        committed.chars().count(),
        paste_at.elapsed()
    );
    crate::paste_messages::report_paste_result(app, &result);
    fsm.note_idle();
    hub.set_activity(DictationActivity::Idle);
    hide_after_delay(app.clone(), overlay_runtime);
}

fn open_mic(
    #[allow(unused_variables)] app: &AppHandle,
    rt_tx: Sender<RtCommand>,
    overlay_tx: Sender<Vec<f32>>,
    mic_err_tx: Sender<()>,
) -> Result<cpal::Stream, String> {
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let ui = settings.ui_language;
    #[cfg(target_os = "macos")]
    if !crate::macos::microphone::prepare_for_input_capture(app) {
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

#[allow(clippy::too_many_arguments)]
fn discard_recording(
    app: &AppHandle,
    hub: &HotkeyHub,
    fsm: &mut HotkeyState,
    mic: &mut Option<cpal::Stream>,
    escape_capture: &mut Option<EscapeCapture>,
    rt_tx: &Sender<RtCommand>,
    overlay: &mut OverlayState,
    test: &mut TestState,
) {
    if let Some(esc) = escape_capture.take() {
        drop(esc);
    }
    stop_mic(mic);
    let _ = rt_tx.send(RtCommand::Cancel);
    hub.set_activity(DictationActivity::Idle);
    hide_immediate(app, &mut overlay.runtime);
    overlay.partial.clear();
    test.reply(Ok(String::new()));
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
    #[cfg(target_os = "windows")]
    {
        crate::shell_report::enter_error(app, message, false);
    }
    #[cfg(not(target_os = "windows"))]
    {
        crate::shell_report::enter_error(app, message, true);
    }
    sync_tray_from_app(app);
}

#[cfg(target_os = "macos")]
fn set_macos_hotkey_notices(app: &AppHandle, toggle: &Shortcut) {
    update_shell(app, |shell| {
        let ui = shell.ui_language;
        let mut lines = Vec::new();
        if !crate::macos::accessibility::is_trusted(false) {
            lines.push(text(ui, "status.notice.macos_accessibility").to_owned());
        }
        if toggle.to_string() == "Option+Space" {
            lines.push(text(ui, "status.notice.macos_option_space").to_owned());
        }
        if !lines.is_empty() {
            shell.notice = Some(lines.join("\n\n"));
        }
    });
    emit_refresh(app);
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