use std::time::{Duration, Instant};

use serde::Serialize;
use sotto_core::language::{Language, LanguageMode};
use sotto_core::settings::SettingsStore;
use sotto_core::overlay_spectrum::SpectrumSmoother;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::overlay_place::position_overlay;

pub const OVERLAY_WINDOW: &str = "overlay";

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPhase {
    Recording,
    Processing,
    Hidden,
}

#[derive(Clone, Debug, Serialize)]
pub struct OverlayView {
    phase: OverlayPhase,
    levels: [f32; 5],
    words: String,
    language_badge: Option<String>,
    visible: bool,
    fade: bool,
}

pub struct OverlayRuntime {
    smoother: SpectrumSmoother,
    last_emit: Instant,
    phase: OverlayPhase,
    frozen_levels: [f32; 5],
}

impl OverlayRuntime {
    pub fn new() -> OverlayRuntime {
        OverlayRuntime {
            smoother: SpectrumSmoother::default(),
            last_emit: Instant::now() - Duration::from_millis(100),
            phase: OverlayPhase::Hidden,
            frozen_levels: [0.0; 5],
        }
    }

    pub fn push_audio(&mut self, samples: &[f32]) -> Option<[f32; 5]> {
        if self.phase != OverlayPhase::Recording {
            return None;
        }
        Some(self.smoother.push_samples(samples))
    }

    pub fn tick_emit(
        &mut self,
        app: &AppHandle,
        partial: &str,
        language: LanguageMode,
        resolved: Option<Language>,
    ) -> bool {
        if self.phase == OverlayPhase::Hidden {
            return false;
        }
        if self.last_emit.elapsed() < Duration::from_millis(50) {
            return false;
        }
        self.last_emit = Instant::now();
        let levels = if self.phase == OverlayPhase::Recording {
            self.smoother.levels()
        } else {
            self.frozen_levels
        };
        publish(
            app,
            OverlayView {
                phase: self.phase,
                levels,
                words: tail_words(partial, 3),
                language_badge: language_badge(language, resolved),
                visible: true,
                fade: false,
            },
        );
        true
    }
}

pub fn overlay_enabled() -> bool {
    SettingsStore::for_app()
        .map(|s| s.load().overlay_enabled)
        .unwrap_or(true)
}

pub fn show_recording(app: &AppHandle, runtime: &mut OverlayRuntime, language: LanguageMode) {
    if !overlay_enabled() {
        return;
    }
    runtime.phase = OverlayPhase::Recording;
    runtime.smoother = SpectrumSmoother::default();
    with_overlay_window(app, |window| {
        let _ = window.set_ignore_cursor_events(true);
        let _ = window.set_always_on_top(true);
        let _ = window.set_focusable(false);
        let _ = window.set_visible_on_all_workspaces(true);
        let _ = position_overlay(app, window);
        let _ = window.show();
        publish(
            app,
            OverlayView {
                phase: OverlayPhase::Recording,
                levels: [0.0; 5],
                words: "…".to_owned(),
                language_badge: language_badge(language, None),
                visible: true,
                fade: false,
            },
        );
    });
}

pub fn set_processing(
    app: &AppHandle,
    runtime: &mut OverlayRuntime,
    partial: &str,
    language: LanguageMode,
    resolved: Option<Language>,
) {
    if !overlay_enabled() || runtime.phase == OverlayPhase::Hidden {
        return;
    }
    runtime.smoother.collapse_to_processing();
    runtime.frozen_levels = runtime.smoother.levels();
    runtime.phase = OverlayPhase::Processing;
    publish(
        app,
        OverlayView {
            phase: OverlayPhase::Processing,
            levels: runtime.frozen_levels,
            words: tail_words(partial, 3),
            language_badge: language_badge(language, resolved),
            visible: true,
            fade: false,
        },
    );
}

pub fn hide_immediate(app: &AppHandle, runtime: &mut OverlayRuntime) {
    runtime.phase = OverlayPhase::Hidden;
    with_overlay_window(app, |window| {
        let _ = window.hide();
    });
    let _ = app.emit_to(OVERLAY_WINDOW, "overlay-state", hidden_view());
}

pub fn hide_after_delay(app: AppHandle, runtime: &mut OverlayRuntime) {
    if runtime.phase == OverlayPhase::Hidden {
        return;
    }
    publish(
        &app,
        OverlayView {
            phase: runtime.phase,
            levels: runtime.frozen_levels,
            words: String::new(),
            language_badge: None,
            visible: true,
            fade: true,
        },
    );
    runtime.phase = OverlayPhase::Hidden;
    let app2 = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        if let Some(window) = app2.get_webview_window(OVERLAY_WINDOW) {
            let _ = window.hide();
        }
        let _ = app2.emit_to(OVERLAY_WINDOW, "overlay-state", hidden_view());
    });
}

fn hidden_view() -> OverlayView {
    OverlayView {
        phase: OverlayPhase::Hidden,
        levels: [0.0; 5],
        words: String::new(),
        language_badge: None,
        visible: false,
        fade: false,
    }
}

fn tail_words(text: &str, count: usize) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    if words.is_empty() {
        return "…".to_owned();
    }
    let tail: Vec<_> = words.into_iter().rev().take(count).collect::<Vec<_>>().into_iter().rev().collect();
    let joined = tail.join(" ");
    if joined.len() > 48 {
        format!("…{}", &joined[joined.len().saturating_sub(45)..])
    } else {
        joined
    }
}

fn language_badge(mode: LanguageMode, resolved: Option<Language>) -> Option<String> {
    match mode {
        LanguageMode::Auto => Some(
            resolved
                .map(|lang| lang.code().to_uppercase())
                .unwrap_or_else(|| "…".to_owned()),
        ),
        LanguageMode::Fixed(lang) => Some(lang.code().to_uppercase()),
    }
}

fn publish(app: &AppHandle, view: OverlayView) {
    let _ = app.emit_to(OVERLAY_WINDOW, "overlay-state", view);
}

fn with_overlay_window(app: &AppHandle, f: impl FnOnce(&WebviewWindow)) {
    let Some(window) = app.get_webview_window(OVERLAY_WINDOW) else {
        return;
    };
    f(&window);
}