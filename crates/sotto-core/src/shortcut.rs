//! Keyboard shortcuts as canonical strings such as `Ctrl+Shift+Space` or `Right Option`.
//!
//! Settings store shortcuts as strings; this module parses them, prints them back in
//! canonical form, and validates a captured combination for its role.

use std::fmt;
use std::str::FromStr;

/// A modifier key. `Cmd` is printed as `Cmd` on macOS and `Super` elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Option,
    Shift,
    Cmd,
}

impl Modifier {
    /// Canonical spelling, also the order modifiers are written in.
    pub const ORDER: [Modifier; 5] = [
        Modifier::Ctrl,
        Modifier::Alt,
        Modifier::Option,
        Modifier::Shift,
        Modifier::Cmd,
    ];

    pub fn canonical_name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => {
                if cfg!(target_os = "macos") {
                    "Option"
                } else {
                    "Alt"
                }
            }
            Modifier::Option => "Option",
            Modifier::Shift => "Shift",
            Modifier::Cmd => {
                if cfg!(target_os = "macos") {
                    "Cmd"
                } else {
                    "Super"
                }
            }
        }
    }

    fn parse(token: &str) -> Option<Modifier> {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(Modifier::Ctrl),
            "alt" => {
                if cfg!(target_os = "macos") {
                    Some(Modifier::Option)
                } else {
                    Some(Modifier::Alt)
                }
            }
            "option" | "opt" => Some(Modifier::Option),
            "shift" => Some(Modifier::Shift),
            "cmd" | "command" | "super" | "meta" => Some(Modifier::Cmd),
            _ => None,
        }
    }
}

/// One physical modifier key; the left and right keys are distinct.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModifierPress {
    pub modifier: Modifier,
    /// `true` for the right-hand key; the left-hand key is the canonical bare name.
    pub right: bool,
}

impl ModifierPress {
    pub fn left(modifier: Modifier) -> Self {
        ModifierPress { modifier, right: false }
    }

    pub fn right(modifier: Modifier) -> Self {
        ModifierPress { modifier, right: true }
    }

    fn parse(token: &str) -> Option<ModifierPress> {
        let token = token.trim();
        let lower = token.to_ascii_lowercase();
        let (right, name) = if let Some(rest) = lower.strip_prefix("right ") {
            (true, rest.trim())
        } else if let Some(rest) = lower.strip_prefix("left ") {
            (false, rest.trim())
        } else {
            (false, lower.as_str())
        };
        Modifier::parse(name).map(|modifier| ModifierPress { modifier, right })
    }
}

impl fmt::Display for ModifierPress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.right {
            f.write_str("Right ")?;
        }
        f.write_str(self.modifier.canonical_name())
    }
}

/// A non-modifier key. Escape is deliberately absent: it is reserved for cancelling
/// a capture and cannot be assigned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Letter(char),
    Digit(u8),
    Space,
    Tab,
    Enter,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    F(u8),
}

impl Key {
    pub fn canonical_name(self) -> String {
        match self {
            Key::Letter(c) => c.to_string(),
            Key::Digit(d) => d.to_string(),
            Key::Space => "Space".to_owned(),
            Key::Tab => "Tab".to_owned(),
            Key::Enter => "Enter".to_owned(),
            Key::Backspace => "Backspace".to_owned(),
            Key::Delete => "Delete".to_owned(),
            Key::Insert => "Insert".to_owned(),
            Key::Home => "Home".to_owned(),
            Key::End => "End".to_owned(),
            Key::PageUp => "PageUp".to_owned(),
            Key::PageDown => "PageDown".to_owned(),
            Key::Up => "Up".to_owned(),
            Key::Down => "Down".to_owned(),
            Key::Left => "Left".to_owned(),
            Key::Right => "Right".to_owned(),
            Key::F(n) => format!("F{n}"),
        }
    }

    fn parse(token: &str) -> Option<Key> {
        let lower = token.to_ascii_lowercase();
        let mut chars = lower.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if c.is_ascii_alphabetic() {
                return Some(Key::Letter(c.to_ascii_uppercase()));
            }
            if c.is_ascii_digit() {
                return Some(Key::Digit(c.to_digit(10).unwrap() as u8));
            }
        }
        match lower.as_str() {
            "space" => Some(Key::Space),
            "tab" => Some(Key::Tab),
            "enter" | "return" => Some(Key::Enter),
            "backspace" => Some(Key::Backspace),
            "delete" | "del" => Some(Key::Delete),
            "insert" | "ins" => Some(Key::Insert),
            "home" => Some(Key::Home),
            "end" => Some(Key::End),
            "pageup" | "page up" => Some(Key::PageUp),
            "pagedown" | "page down" => Some(Key::PageDown),
            "up" | "arrow up" | "arrowup" => Some(Key::Up),
            "down" | "arrow down" | "arrowdown" => Some(Key::Down),
            "left" | "arrow left" | "arrowleft" => Some(Key::Left),
            "right" | "arrow right" | "arrowright" => Some(Key::Right),
            other => {
                let number = other.strip_prefix('f')?.parse::<u8>().ok()?;
                (1..=24).contains(&number).then_some(Key::F(number))
            }
        }
    }
}

/// Which shortcut a combination is being captured for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutRole {
    PushToTalk,
    Toggle,
}

/// A shortcut: modifiers plus a key, or a single modifier for push-to-talk.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Shortcut {
    /// A single modifier key pressed alone, held as push-to-talk.
    ModifierOnly(ModifierPress),
    /// One or more modifiers and a non-modifier key.
    Combo { modifiers: Vec<ModifierPress>, key: Key },
}

impl Shortcut {
    /// Parses a canonical or casual spelling; the result prints canonically.
    pub fn parse(text: &str) -> Result<Shortcut, ShortcutError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ShortcutError::Empty);
        }

        let mut modifiers: Vec<ModifierPress> = Vec::new();
        let mut key: Option<Key> = None;

        for raw in text.split('+') {
            let token = raw.trim();
            if token.is_empty() {
                return Err(ShortcutError::Parse(text.to_owned()));
            }
            if is_escape(token) {
                return Err(ShortcutError::ReservedKey("Escape".to_owned()));
            }
            if let Some(press) = ModifierPress::parse(token) {
                if modifiers
                    .iter()
                    .any(|m| modifiers_conflict(m.modifier, press.modifier))
                {
                    return Err(ShortcutError::Parse(text.to_owned()));
                }
                modifiers.push(press);
            } else if let Some(parsed) = Key::parse(token) {
                if key.replace(parsed).is_some() {
                    return Err(ShortcutError::Parse(text.to_owned()));
                }
            } else {
                return Err(ShortcutError::Parse(text.to_owned()));
            }
        }

        match key {
            Some(key) => {
                if modifiers.is_empty() {
                    return Err(ShortcutError::MissingModifier);
                }
                modifiers.sort_by_key(|m| m.modifier);
                Ok(Shortcut::Combo { modifiers, key }.normalize_platform())
            }
            None => match modifiers.as_slice() {
                [only] => Ok(Shortcut::ModifierOnly(*only).normalize_platform()),
                _ => Err(ShortcutError::InvalidModifierOnly),
            },
        }
    }

    /// Parses and checks the combination for the given role.
    pub fn parse_for(text: &str, role: ShortcutRole) -> Result<Shortcut, ShortcutError> {
        let shortcut = Shortcut::parse(text)?;
        validate_for(&shortcut, role)?;
        Ok(shortcut.normalize_platform())
    }

    /// Rewrites legacy `Alt` tokens to `Option` on macOS builds.
    pub fn normalize_platform(self) -> Shortcut {
        if !cfg!(target_os = "macos") {
            return self;
        }
        match self {
            Shortcut::ModifierOnly(press) => Shortcut::ModifierOnly(normalize_press(press)),
            Shortcut::Combo { modifiers, key } => Shortcut::Combo {
                modifiers: modifiers.into_iter().map(normalize_press).collect(),
                key,
            },
        }
    }
}

fn normalize_press(press: ModifierPress) -> ModifierPress {
    let modifier = match press.modifier {
        Modifier::Alt => Modifier::Option,
        other => other,
    };
    ModifierPress {
        modifier,
        right: press.right,
    }
}

fn modifiers_conflict(a: Modifier, b: Modifier) -> bool {
    if a == b {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        matches!(
            (a, b),
            (Modifier::Alt, Modifier::Option)
                | (Modifier::Option, Modifier::Alt)
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (a, b);
        false
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Shortcut::ModifierOnly(press) => write!(f, "{press}"),
            Shortcut::Combo { modifiers, key } => {
                for press in modifiers {
                    write!(f, "{press}+")?;
                }
                f.write_str(&key.canonical_name())
            }
        }
    }
}

impl FromStr for Shortcut {
    type Err = ShortcutError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Shortcut::parse(s)
    }
}

fn is_escape(token: &str) -> bool {
    matches!(token.to_ascii_lowercase().as_str(), "esc" | "escape")
}

/// Checks a captured or stored combination for its role.
///
/// Esc never reaches this point (it cancels the capture and is rejected by the parser);
/// a modifier-only combination is accepted for push-to-talk only, and a key without a
/// modifier is rejected by the parser for both roles.
pub fn validate_for(shortcut: &Shortcut, role: ShortcutRole) -> Result<(), ShortcutError> {
    match shortcut {
        Shortcut::ModifierOnly(_) if role == ShortcutRole::Toggle => {
            Err(ShortcutError::ModifierOnlyNotAllowed)
        }
        _ => Ok(()),
    }
}

/// Default push-to-talk shortcut: `Ctrl+Shift+Space` on every OS.
pub fn default_push_to_talk() -> Shortcut {
    Shortcut::parse("Ctrl+Shift+Space").expect("default push-to-talk parses")
}

/// Default toggle shortcut: `Ctrl+Option+Space` on macOS, `Ctrl+Alt+Space` elsewhere.
pub fn default_toggle_for(macos: bool) -> Shortcut {
    if macos {
        Shortcut::parse("Ctrl+Option+Space").expect("default toggle parses")
    } else {
        Shortcut::parse("Ctrl+Alt+Space").expect("default toggle parses")
    }
}

/// Default toggle shortcut on the current OS.
pub fn default_toggle() -> Shortcut {
    default_toggle_for(cfg!(target_os = "macos"))
}

/// A shortcut string was not usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    Empty,
    /// Unknown token, repeated modifier or key, or a malformed combination.
    Parse(String),
    /// Esc is reserved for cancelling the capture and cannot be assigned.
    ReservedKey(String),
    /// A key without any modifier is not a valid shortcut.
    MissingModifier,
    /// Modifier-only means exactly one modifier key.
    InvalidModifierOnly,
    /// A modifier-only shortcut is allowed for push-to-talk only.
    ModifierOnlyNotAllowed,
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShortcutError::Empty => f.write_str("shortcut is empty"),
            ShortcutError::Parse(text) => write!(f, "unrecognized shortcut {text:?}"),
            ShortcutError::ReservedKey(key) => {
                write!(f, "{key} is reserved for cancelling and cannot be assigned")
            }
            ShortcutError::MissingModifier => f.write_str("a shortcut needs at least one modifier"),
            ShortcutError::InvalidModifierOnly => {
                f.write_str("a modifier-only shortcut is a single modifier key")
            }
            ShortcutError::ModifierOnlyNotAllowed => {
                f.write_str("a modifier-only shortcut is allowed for push-to-talk only")
            }
        }
    }
}

impl std::error::Error for ShortcutError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Shortcut {
        Shortcut::parse(s).unwrap_or_else(|e| panic!("{s:?} should parse: {e}"))
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn alt_spellings_normalize_to_option_on_macos() {
        assert_eq!(parse("Alt").to_string(), "Option");
        assert_eq!(parse("Ctrl+Alt+Space").to_string(), "Ctrl+Option+Space");
        assert_eq!(parse("alt+tab").to_string(), "Option+Tab");
    }

    #[test]
    fn defaults_have_the_documented_canonical_strings() {
        assert_eq!(default_push_to_talk().to_string(), "Ctrl+Shift+Space");
        assert_eq!(default_toggle_for(true).to_string(), "Ctrl+Option+Space");
        let non_mac_toggle = if cfg!(target_os = "macos") {
            "Ctrl+Option+Space"
        } else {
            "Ctrl+Alt+Space"
        };
        assert_eq!(default_toggle_for(false).to_string(), non_mac_toggle);
        assert_eq!(default_toggle().to_string(), default_toggle_for(cfg!(target_os = "macos")).to_string());
    }

    #[test]
    fn canonical_strings_round_trip() {
        let canon = if cfg!(target_os = "macos") {
            vec![
                "Ctrl+Shift+Space",
                "Option+Space",
                "Ctrl+Option+Space",
                "Cmd+A",
                "Right Ctrl",
                "Right Option",
                "Shift+F5",
                "Ctrl+1",
                "Option+Tab",
            ]
        } else {
            vec![
                "Ctrl+Shift+Space",
                "Option+Space",
                "Ctrl+Alt+Space",
                "Super+A",
                "Right Ctrl",
                "Right Option",
                "Shift+F5",
                "Ctrl+1",
                "Alt+Tab",
            ]
        };
        for text in canon {
            let parsed = parse(text);
            assert_eq!(parsed.to_string(), text, "round trip of {text:?}");
            assert_eq!(parse(&parsed.to_string()), parsed, "re-parse of {text:?}");
        }
    }

    #[test]
    fn modifier_order_is_canonical() {
        assert_eq!(parse("Space+Shift+Ctrl").to_string(), "Ctrl+Shift+Space");
        assert_eq!(parse("shift + ctrl + space").to_string(), "Ctrl+Shift+Space");
        assert_eq!(parse("option+cmd+k").to_string(), "Option+Cmd+K");
    }

    #[test]
    fn aliases_normalize() {
        let cmd = if cfg!(target_os = "macos") { "Cmd+A" } else { "Super+A" };
        assert_eq!(parse("Super+A").to_string(), cmd);
        assert_eq!(parse("Command+a").to_string(), cmd);
        assert_eq!(parse("Left Ctrl+Shift+Space").to_string(), "Ctrl+Shift+Space");
        assert_eq!(parse("Control+Shift+Space").to_string(), "Ctrl+Shift+Space");
    }

    #[test]
    fn left_and_right_modifiers_are_distinct() {
        let left = parse("Ctrl");
        let right = parse("Right Ctrl");
        assert_ne!(left, right);
        assert_eq!(left.to_string(), "Ctrl");
        assert_eq!(right.to_string(), "Right Ctrl");
        assert_eq!(
            parse("Right Option"),
            Shortcut::ModifierOnly(ModifierPress::right(Modifier::Option))
        );
    }

    #[test]
    fn escape_cannot_be_assigned() {
        for text in ["Escape", "Esc", "Ctrl+Esc", "Ctrl+Shift+Escape", "Alt+Escape"] {
            assert!(
                matches!(Shortcut::parse(text), Err(ShortcutError::ReservedKey(_))),
                "{text:?} must be rejected as reserved"
            );
        }
    }

    #[test]
    fn a_key_without_a_modifier_is_rejected() {
        for text in ["Space", "A", "F5", "1"] {
            assert_eq!(Shortcut::parse(text), Err(ShortcutError::MissingModifier), "{text:?}");
        }
    }

    #[test]
    fn malformed_combinations_are_rejected() {
        for text in ["", "   ", "Ctrl+", "Ctrl+Shift", "Ctrl+Shift+Ctrl", "Ctrl+Banana+Space", "Ctrl+Shift+Space+Enter"] {
            assert!(Shortcut::parse(text).is_err(), "{text:?} must not parse");
        }
    }

    #[test]
    fn capture_validation_accepts_single_modifier_for_push_to_talk_only() {
        let right_ctrl = parse("Right Ctrl");
        assert_eq!(validate_for(&right_ctrl, ShortcutRole::PushToTalk), Ok(()));
        assert_eq!(
            validate_for(&right_ctrl, ShortcutRole::Toggle),
            Err(ShortcutError::ModifierOnlyNotAllowed)
        );
        assert_eq!(
            Shortcut::parse_for("Right Ctrl", ShortcutRole::PushToTalk),
            Ok(right_ctrl)
        );
        assert_eq!(
            Shortcut::parse_for("Right Ctrl", ShortcutRole::Toggle),
            Err(ShortcutError::ModifierOnlyNotAllowed)
        );
        let combo = parse("Ctrl+Shift+Space");
        assert_eq!(validate_for(&combo, ShortcutRole::PushToTalk), Ok(()));
        assert_eq!(validate_for(&combo, ShortcutRole::Toggle), Ok(()));
    }

    #[test]
    fn capture_validation_rejects_escape_for_both_roles() {
        for role in [ShortcutRole::PushToTalk, ShortcutRole::Toggle] {
            assert!(matches!(
                Shortcut::parse_for("Ctrl+Esc", role),
                Err(ShortcutError::ReservedKey(_))
            ));
        }
    }
}
