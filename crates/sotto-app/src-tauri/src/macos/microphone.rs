use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, Bool};
use objc2_foundation::NSString;
use tauri::AppHandle;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

pub fn is_granted() -> Option<bool> {
    match authorization_status() {
        0 => None,
        3 => Some(true),
        _ => Some(false),
    }
}

/// CPAL/Core Audio opens the device before TCC settles; use AVFoundation first.
pub fn prepare_for_input_capture(app: &AppHandle) -> bool {
    match is_granted() {
        Some(true) => true,
        Some(false) => false,
        None if on_main_thread() => request_access_blocking(),
        None => request_access_on_main(app),
    }
}

fn on_main_thread() -> bool {
    let Some(cls) = AnyClass::get(c"NSThread") else {
        return true;
    };
    let on_main: Bool = unsafe { msg_send![cls, isMainThread] };
    on_main.as_bool()
}

fn request_access_on_main(app: &AppHandle) -> bool {
    let (tx, rx) = mpsc::channel();
    let runner = app.clone();
    let _ = app.run_on_main_thread(move || {
        let granted = request_access_blocking();
        let _ = tx.send(granted);
    });
    drop(runner);
    rx.recv_timeout(Duration::from_secs(300)).unwrap_or(false)
}

pub fn may_open_input_stream() -> bool {
    is_granted() == Some(true)
}

fn authorization_status() -> i64 {
    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else {
        log::warn!("AVCaptureDevice unavailable");
        return 0;
    };
    let media = audio_media_type();
    let status: i64 = unsafe { msg_send![cls, authorizationStatusForMediaType: &*media] };
    log::debug!("microphone TCC status={status}");
    status
}

fn request_access_blocking() -> bool {
    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else {
        return false;
    };
    let media = audio_media_type();
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move |granted: Bool| {
        let _ = tx.send(granted.as_bool());
    });
    let handler = RcBlock::as_ptr(&block);
    unsafe {
        let _: () = msg_send![
            cls,
            requestAccessForMediaType: &*media,
            completionHandler: handler
        ];
    }
    let granted = rx.recv_timeout(Duration::from_secs(300)).unwrap_or(false);
    log::info!(
        "microphone access prompt result: {granted} (TCC status={})",
        authorization_status()
    );
    granted
}

fn audio_media_type() -> Retained<NSString> {
    NSString::from_str("soun")
}