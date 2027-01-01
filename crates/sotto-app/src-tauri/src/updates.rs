//! In-app updates: check the release endpoint, download, verify and install.

use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize, Clone)]
pub(crate) struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub body: Option<String>,
}

#[derive(Serialize, Clone)]
struct UpdateProgress {
    chunk: usize,
    total: Option<u64>,
}

#[tauri::command]
pub(crate) async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await {
        Ok(Some(update)) => {
            log::info!(
                "update: available {} (current {})",
                update.version,
                update.current_version
            );
            Ok(Some(UpdateInfo {
                version: update.version.clone(),
                current_version: update.current_version.clone(),
                body: update.body.clone(),
            }))
        }
        Ok(None) => {
            log::info!("update: up to date");
            Ok(None)
        }
        Err(err) => {
            log::warn!("update: check failed: {err}");
            Err(err.to_string())
        }
    }
}

#[tauri::command]
pub(crate) async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|err| {
        log::warn!("update: check before install failed: {err}");
        err.to_string()
    })?
    else {
        return Ok(());
    };
    log::info!("update: downloading {}", update.version);
    let progress_app = app.clone();
    let mut last_log = Instant::now();
    update
        .download_and_install(
            move |chunk, total| {
                let _ = progress_app.emit("update-progress", UpdateProgress { chunk, total });
                if last_log.elapsed() >= Duration::from_secs(2) {
                    last_log = Instant::now();
                    log::info!("update: downloaded {} of {:?} bytes", chunk, total);
                }
            },
            || log::info!("update: download finished"),
        )
        .await
        .map_err(|err| {
            log::error!("update: install failed: {err}");
            err.to_string()
        })?;
    log::info!("update: installed, restarting");
    app.restart();
}

