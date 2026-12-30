//! Dictation hotkey state machine (push-to-talk and toggle), independent of OS capture.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictationPhase {
    Idle,
    Recording(RecordingMode),
    Transcribing,
    Pasting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingMode {
    PushToTalk,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    PushToTalkPress,
    PushToTalkRelease,
    TogglePress,
    ToggleRelease,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    Ignore,
    StartRecording(RecordingMode),
    StopRecordingCommit,
    CancelRecording,
    EnterTranscribing,
    EnterPasting,
    EnterIdle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyState {
    phase: DictationPhase,
    ignore_next_ptt_release: bool,
}

impl HotkeyState {
    pub const fn idle() -> HotkeyState {
        HotkeyState {
            phase: DictationPhase::Idle,
            ignore_next_ptt_release: false,
        }
    }

    pub fn phase(&self) -> DictationPhase {
        self.phase
    }

    pub fn handle(&mut self, event: HotkeyEvent) -> HotkeyAction {
        match self.phase {
            DictationPhase::Idle => self.handle_idle(event),
            DictationPhase::Recording(mode) => self.handle_recording(mode, event),
            DictationPhase::Transcribing | DictationPhase::Pasting => HotkeyAction::Ignore,
        }
    }

    pub fn note_transcribing(&mut self) {
        if matches!(self.phase, DictationPhase::Recording(_)) {
            self.phase = DictationPhase::Transcribing;
        }
    }

    pub fn note_pasting(&mut self) {
        if self.phase == DictationPhase::Transcribing {
            self.phase = DictationPhase::Pasting;
        }
    }

    pub fn note_idle(&mut self) {
        self.phase = DictationPhase::Idle;
        self.ignore_next_ptt_release = false;
    }

    fn handle_idle(&mut self, event: HotkeyEvent) -> HotkeyAction {
        match event {
            HotkeyEvent::PushToTalkPress => {
                self.phase = DictationPhase::Recording(RecordingMode::PushToTalk);
                self.ignore_next_ptt_release = false;
                HotkeyAction::StartRecording(RecordingMode::PushToTalk)
            }
            HotkeyEvent::TogglePress => {
                self.phase = DictationPhase::Recording(RecordingMode::Toggle);
                HotkeyAction::StartRecording(RecordingMode::Toggle)
            }
            HotkeyEvent::ToggleRelease | HotkeyEvent::PushToTalkRelease | HotkeyEvent::Escape => {
                HotkeyAction::Ignore
            }
        }
    }

    fn handle_recording(&mut self, mode: RecordingMode, event: HotkeyEvent) -> HotkeyAction {
        match event {
            HotkeyEvent::Escape => {
                self.phase = DictationPhase::Idle;
                self.ignore_next_ptt_release = true;
                HotkeyAction::CancelRecording
            }
            HotkeyEvent::PushToTalkPress | HotkeyEvent::TogglePress if mode == RecordingMode::PushToTalk => {
                HotkeyAction::Ignore
            }
            HotkeyEvent::TogglePress if mode == RecordingMode::Toggle => HotkeyAction::StopRecordingCommit,
            HotkeyEvent::PushToTalkRelease if mode == RecordingMode::Toggle => HotkeyAction::Ignore,
            HotkeyEvent::ToggleRelease => HotkeyAction::Ignore,
            HotkeyEvent::PushToTalkRelease if mode == RecordingMode::PushToTalk => {
                if self.ignore_next_ptt_release {
                    self.ignore_next_ptt_release = false;
                    self.phase = DictationPhase::Idle;
                    HotkeyAction::Ignore
                } else {
                    HotkeyAction::StopRecordingCommit
                }
            }
            HotkeyEvent::PushToTalkPress if mode == RecordingMode::Toggle => HotkeyAction::Ignore,
            HotkeyEvent::PushToTalkPress | HotkeyEvent::PushToTalkRelease | HotkeyEvent::TogglePress => {
                HotkeyAction::Ignore
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ptt_press_release_commits_from_idle() {
        let mut s = HotkeyState::idle();
        assert_eq!(
            s.handle(HotkeyEvent::PushToTalkPress),
            HotkeyAction::StartRecording(RecordingMode::PushToTalk)
        );
        assert_eq!(s.handle(HotkeyEvent::ToggleRelease), HotkeyAction::Ignore);
        assert_eq!(s.handle(HotkeyEvent::PushToTalkRelease), HotkeyAction::StopRecordingCommit);
    }

    #[test]
    fn toggle_ignores_release_then_second_press_commits() {
        let mut s = HotkeyState::idle();
        assert_eq!(
            s.handle(HotkeyEvent::TogglePress),
            HotkeyAction::StartRecording(RecordingMode::Toggle)
        );
        assert_eq!(s.handle(HotkeyEvent::ToggleRelease), HotkeyAction::Ignore);
        assert_eq!(s.handle(HotkeyEvent::TogglePress), HotkeyAction::StopRecordingCommit);
    }

    #[test]
    fn esc_cancels_and_next_ptt_release_is_ignored() {
        let mut s = HotkeyState::idle();
        let _ = s.handle(HotkeyEvent::PushToTalkPress);
        assert_eq!(s.handle(HotkeyEvent::Escape), HotkeyAction::CancelRecording);
        assert_eq!(s.phase, DictationPhase::Idle);
        assert_eq!(s.handle(HotkeyEvent::PushToTalkRelease), HotkeyAction::Ignore);
    }

    #[test]
    fn second_start_while_recording_is_ignored() {
        let mut s = HotkeyState::idle();
        let _ = s.handle(HotkeyEvent::PushToTalkPress);
        assert_eq!(s.handle(HotkeyEvent::PushToTalkPress), HotkeyAction::Ignore);
        assert_eq!(s.handle(HotkeyEvent::TogglePress), HotkeyAction::Ignore);
    }

    #[test]
    fn ptt_ignored_during_toggle_recording() {
        let mut s = HotkeyState::idle();
        let _ = s.handle(HotkeyEvent::TogglePress);
        assert_eq!(s.handle(HotkeyEvent::PushToTalkPress), HotkeyAction::Ignore);
        assert_eq!(s.handle(HotkeyEvent::PushToTalkRelease), HotkeyAction::Ignore);
    }

    #[test]
    fn shortcuts_ignored_while_transcribing_or_pasting() {
        let mut s = HotkeyState::idle();
        let _ = s.handle(HotkeyEvent::PushToTalkPress);
        s.note_transcribing();
        assert_eq!(s.handle(HotkeyEvent::PushToTalkRelease), HotkeyAction::Ignore);
        s.note_pasting();
        assert_eq!(s.handle(HotkeyEvent::TogglePress), HotkeyAction::Ignore);
    }
}