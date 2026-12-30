#[derive(Debug)]
pub enum PasteResult {
    Nothing,
    Pasted,
    SkippedAppFocused,
    LeftOnClipboard,
    Blocked(String),
}