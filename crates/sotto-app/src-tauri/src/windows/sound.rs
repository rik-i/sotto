use sotto_core::settings::SettingsStore;
use windows::Win32::UI::WindowsAndMessaging::MessageBeep;

pub fn play_record_start_if_enabled() {
    if sound_enabled() {
        std::thread::spawn(|| unsafe {
            let _ = MessageBeep(0xFFFFFFFF);
        });
    }
}

pub fn play_record_stop_if_enabled() {
    play_record_start_if_enabled();
}

fn sound_enabled() -> bool {
    SettingsStore::for_app()
        .map(|s| s.load().sound_feedback)
        .unwrap_or(true)
}