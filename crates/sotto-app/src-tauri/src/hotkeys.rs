use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::{Key, Modifier, ModifierPress, Shortcut};

pub(crate) fn hotkey_from_shortcut(shortcut: &Shortcut) -> Result<HotKey, String> {
    match shortcut {
        Shortcut::ModifierOnly(_) => Err("use modifier monitor".into()),
        Shortcut::Combo { modifiers, key } => Ok(HotKey::new(
            Some(shortcut_modifiers(modifiers)),
            key_to_code(*key)?,
        )),
    }
}

pub(crate) fn map_hotkey(event: GlobalHotKeyEvent, ptt_id: u32, toggle_id: u32) -> Option<HotkeyEvent> {
    match event.id {
        id if id == ptt_id => Some(match event.state {
            HotKeyState::Pressed => HotkeyEvent::PushToTalkPress,
            HotKeyState::Released => HotkeyEvent::PushToTalkRelease,
        }),
        id if id == toggle_id => Some(match event.state {
            HotKeyState::Pressed => HotkeyEvent::TogglePress,
            HotKeyState::Released => HotkeyEvent::ToggleRelease,
        }),
        _ => None,
    }
}

fn shortcut_modifiers(modifiers: &[ModifierPress]) -> Modifiers {
    let mut out = Modifiers::empty();
    for press in modifiers {
        match press.modifier {
            Modifier::Ctrl => out |= Modifiers::CONTROL,
            Modifier::Alt | Modifier::Option => out |= Modifiers::ALT,
            Modifier::Shift => out |= Modifiers::SHIFT,
            Modifier::Cmd => out |= Modifiers::SUPER,
        }
    }
    out
}

fn key_to_code(key: Key) -> Result<Code, String> {
    Ok(match key {
        Key::Space => Code::Space,
        Key::Letter(c) => match c.to_ascii_lowercase() {
            'a' => Code::KeyA,
            'b' => Code::KeyB,
            'c' => Code::KeyC,
            'd' => Code::KeyD,
            'e' => Code::KeyE,
            'f' => Code::KeyF,
            'g' => Code::KeyG,
            'h' => Code::KeyH,
            'i' => Code::KeyI,
            'j' => Code::KeyJ,
            'k' => Code::KeyK,
            'l' => Code::KeyL,
            'm' => Code::KeyM,
            'n' => Code::KeyN,
            'o' => Code::KeyO,
            'p' => Code::KeyP,
            'q' => Code::KeyQ,
            'r' => Code::KeyR,
            's' => Code::KeyS,
            't' => Code::KeyT,
            'u' => Code::KeyU,
            'v' => Code::KeyV,
            'w' => Code::KeyW,
            'x' => Code::KeyX,
            'y' => Code::KeyY,
            'z' => Code::KeyZ,
            _ => return Err(format!("unsupported key {c}")),
        },
        other => return Err(format!("unsupported key {other:?}")),
    })
}