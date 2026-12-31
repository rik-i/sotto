use sotto_core::settings::SettingsStore;
use windows::Win32::System::Diagnostics::Debug::Beep;

pub fn play_record_start_if_enabled() {
    if sound_enabled() {
        std::thread::spawn(|| unsafe {
            let _ = Beep(880, 60);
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