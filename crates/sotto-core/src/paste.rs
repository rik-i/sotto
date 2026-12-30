//! Paste decision and clipboard-restore policy (platform-agnostic).

pub const PASTE_SETTLE_MS: u64 = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteDecision {
    /// Empty committed text: no clipboard access.
    SkipEmpty,
    /// Settings (app) window focused: put text on clipboard, do not inject.
    SkipAppFocused { transcript: String },
    /// Run the platform paste chord after writing plain text.
    Execute { transcript: String },
}

pub fn decide_paste(transcript: &str, settings_window_focused: bool) -> PasteDecision {
    if transcript.is_empty() {
        return PasteDecision::SkipEmpty;
    }
    if settings_window_focused {
        return PasteDecision::SkipAppFocused {
            transcript: transcript.to_owned(),
        };
    }
    PasteDecision::Execute {
        transcript: transcript.to_owned(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreDecision {
    /// Put the snapshot back on the clipboard.
    RestoreSnapshot,
    /// Leave whatever is on the clipboard now.
    LeaveClipboard,
}

/// Whether to restore a pre-paste snapshot after the settle delay.
pub fn restore_after_settle(
    transcript: &str,
    clipboard_after_delay: &str,
    snapshot_taken: bool,
    inject_succeeded: bool,
) -> RestoreDecision {
    if transcript.is_empty() {
        return RestoreDecision::LeaveClipboard;
    }
    if !snapshot_taken || !inject_succeeded {
        return RestoreDecision::LeaveClipboard;
    }
    if clipboard_after_delay == transcript {
        RestoreDecision::RestoreSnapshot
    } else {
        RestoreDecision::LeaveClipboard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_skips_paste() {
        assert_eq!(decide_paste("", false), PasteDecision::SkipEmpty);
    }

    #[test]
    fn focused_settings_skips_injection() {
        assert_eq!(
            decide_paste("hi", true),
            PasteDecision::SkipAppFocused { transcript: "hi".into() }
        );
    }

    #[test]
    fn restore_only_when_clipboard_still_holds_transcript() {
        assert_eq!(
            restore_after_settle("hi", "hi", true, true),
            RestoreDecision::RestoreSnapshot
        );
        assert_eq!(
            restore_after_settle("hi", "other", true, true),
            RestoreDecision::LeaveClipboard
        );
        assert_eq!(
            restore_after_settle("hi", "hi", false, true),
            RestoreDecision::LeaveClipboard
        );
        assert_eq!(
            restore_after_settle("hi", "hi", true, false),
            RestoreDecision::LeaveClipboard
        );
    }
}