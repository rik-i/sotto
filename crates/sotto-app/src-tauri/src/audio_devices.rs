use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use sotto_core::settings::Settings;
use tauri::{AppHandle, Emitter};

#[derive(serde::Serialize, Clone)]
pub struct InputDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

pub struct LevelMeterHandle {
    stop: Arc<std::sync::atomic::AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LevelMeterHandle {
    pub fn stop(&mut self) {
        if self.thread.is_none() {
            return;
        }
        log::info!("level meter: stopping");
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        log::info!("level meter: stopped");
    }
}

impl Drop for LevelMeterHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub struct LevelMeterSlot(pub Mutex<Option<LevelMeterHandle>>);

/// Stops and clears the settings-window level meter, if one is running.
pub fn stop_level_meter(app: &AppHandle) {
    use tauri::Manager;
    let slot = app.state::<LevelMeterSlot>();
    let taken = match slot.0.lock() {
        Ok(mut guard) => guard.take(),
        Err(_) => None,
    };
    if let Some(mut meter) = taken {
        meter.stop();
    }
}

pub fn list_input_devices() -> Vec<InputDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok());
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let Ok(name) = device.name() else { continue };
            let id = device_id(&name);
            out.push(InputDeviceInfo {
                is_default: default_name.as_deref() == Some(&name),
                name: name.clone(),
                id,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn resolve_input_device(settings: &Settings) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    let note_missing = |wanted: &str| -> Option<cpal::Device> {
        host.input_devices().ok()?.find(|d| {
            d.name()
                .ok()
                .is_some_and(|name| device_id(&name) == wanted || name == wanted)
        })
    };
    if let Some(id) = &settings.input_device {
        if let Some(device) = note_missing(id) {
            log::info!("input device: using selected {id}");
            return Ok(device);
        }
        log::warn!("input device {id} not found; falling back to the default microphone");
        return host
            .default_input_device()
            .ok_or_else(|| "no microphone".to_string());
    }
    host.default_input_device()
        .ok_or_else(|| "no microphone".to_string())
}

pub fn classify_mic_error(err: &str, ui: sotto_core::settings::UiLanguage) -> String {
    let lower = err.to_ascii_lowercase();
    let key = if lower.contains("permission")
        || lower.contains("denied")
        || lower.contains("not authorized")
        || lower.contains("access")
    {
        "status.error.mic_denied"
    } else if lower.contains("no microphone") || lower.contains("not found") {
        "status.error.mic_missing"
    } else {
        "status.error.mic_unavailable"
    };
    sotto_core::strings::text(ui, key).to_owned()
}

pub fn device_fallback_note(
    settings: &Settings,
    ui: sotto_core::settings::UiLanguage,
) -> Option<String> {
    let id = settings.input_device.as_ref()?;
    let host = cpal::default_host();
    let found = host.input_devices().ok()?.any(|d| {
        d.name()
            .ok()
            .is_some_and(|name| device_id(&name) == *id || name == *id)
    });
    if found {
        None
    } else {
        Some(sotto_core::strings::text(ui, "settings.input_device.fallback").to_owned())
    }
}

fn device_id(name: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    name.hash(&mut h);
    format!("{:x}", h.finish())
}

pub fn start_level_meter(app: AppHandle, device: cpal::Device) -> Result<LevelMeterHandle, String> {
    let device_name = device.name().unwrap_or_default();
    log::info!("level meter: spawn thread for device={device_name:?}");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = thread::Builder::new()
        .name("sotto-level".into())
        .spawn(move || {
            let config = match device.default_input_config() {
                Ok(c) => c,
                Err(err) => {
                    log::warn!("level meter: default_input_config: {err}");
                    return;
                }
            };
            let channels = config.channels();
            let rate = config.sample_rate().0;
            let peak = Arc::new(Mutex::new(0.0f32));
            let peak_cb = Arc::clone(&peak);
            let err_fn = |e| log::warn!("level meter stream error: {e}");
            let stream = match device.build_input_stream(
                &config.clone().into(),
                move |data: &[f32], _| {
                    let max = data.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
                    if let Ok(mut g) = peak_cb.lock() {
                        *g = (*g * 0.7 + max * 0.3).clamp(0.0, 1.0);
                    }
                },
                err_fn,
                None,
            ) {
                Ok(s) => s,
                Err(err) => {
                    log::warn!("level meter: build_input_stream: {err}");
                    return;
                }
            };
            if let Err(err) = stream.play() {
                log::warn!("level meter: play: {err}");
                return;
            }
            log::info!(
                "level meter: stream playing device={device_name:?} channels={channels} rate={rate}"
            );
            while !stop_flag.load(std::sync::atomic::Ordering::SeqCst) {
                let level = peak.lock().map(|g| *g).unwrap_or(0.0);
                let _ = app.emit("input-level", level);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = stream.pause();
            drop(stream);
            log::info!("level meter: stream closed device={device_name:?}");
        })
        .map_err(|e| e.to_string())?;
    Ok(LevelMeterHandle {
        stop,
        thread: Some(handle),
    })
}

pub fn open_mic_stream(
    device: cpal::Device,
    on_audio: impl FnMut(&[f32]) + Send + 'static,
    on_error: impl FnMut() + Send + 'static,
) -> Result<cpal::Stream, String> {
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let channels = config.channels();
    let rate = config.sample_rate().0;
    log::info!(
        "mic stream opened: device={:?} channels={channels} rate={rate}",
        device.name().unwrap_or_default()
    );
    let mut on_audio = on_audio;
    let mut on_error = on_error;
    let err_fn = move |e| {
        log::error!("mic: {e}");
        on_error();
    };
    let stream = device
        .build_input_stream(
            &config.clone().into(),
            move |data: &[f32], _| {
                let mono = sotto_core::resample::capture_to_session_rate(data, channels, rate);
                if !mono.is_empty() {
                    on_audio(&mono);
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}