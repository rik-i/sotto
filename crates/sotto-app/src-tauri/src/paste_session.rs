use std::sync::Mutex;

use sotto_core::paste::{restore_after_settle, RestoreDecision};

use crate::clipboard_snap::{self, ClipboardSnapshot};

#[derive(Clone)]
struct InFlightPaste {
    transcript: String,
    snapshot: Option<ClipboardSnapshot>,
    snapshot_taken: bool,
    inject_ok: bool,
}

static IN_FLIGHT: Mutex<Option<InFlightPaste>> = Mutex::new(None);

pub fn begin(transcript: String, snapshot: Option<ClipboardSnapshot>, inject_ok: bool) {
    let snapshot_taken = snapshot.is_some();
    *IN_FLIGHT.lock().expect("paste inflight") = Some(InFlightPaste {
        transcript,
        snapshot,
        snapshot_taken,
        inject_ok,
    });
}

pub fn finish() {
    *IN_FLIGHT.lock().expect("paste inflight") = None;
}

pub fn restore_if_needed() {
    let Some(flight) = IN_FLIGHT.lock().expect("paste inflight").clone() else {
        return;
    };
    let after = clipboard_snap::get_text().unwrap_or_default();
    if restore_after_settle(
        &flight.transcript,
        &after,
        flight.snapshot_taken,
        flight.inject_ok,
    ) == RestoreDecision::RestoreSnapshot
        && let Some(snapshot) = flight.snapshot
    {
        let _ = clipboard_snap::restore(&snapshot);
    }
    finish();
}
