use sotto_core::settings::SettingsStore;

const TINK: u32 = 1103;

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioServicesPlaySystemSound(in_system_sound_id: u32);
}

pub fn play_record_start_if_enabled() {
    if sound_enabled() {
        std::thread::spawn(|| unsafe {
            AudioServicesPlaySystemSound(TINK);
        });
    }
}

pub fn play_record_stop_if_enabled() {
    if sound_enabled() {
        std::thread::spawn(|| unsafe {
            AudioServicesPlaySystemSound(TINK);
        });
    }
}

fn sound_enabled() -> bool {
    SettingsStore::for_app()
        .map(|s| s.load().sound_feedback)
        .unwrap_or(true)
}