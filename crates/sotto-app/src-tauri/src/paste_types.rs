#[derive(Debug)]
pub enum PasteResult {
    Nothing,
    Pasted,
    SkippedAppFocused,
    LeftOnClipboard,
    Blocked(PasteBlockedReason),
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum PasteBlockedReason {
    Accessibility,
    ClipboardWrite,
    LinuxNoClipboardTool,
    WaylandNoPasteTools,
}