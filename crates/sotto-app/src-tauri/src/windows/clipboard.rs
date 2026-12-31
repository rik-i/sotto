use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{CF_BITMAP, CF_ENHMETAFILE, CF_METAFILEPICT, CF_PALETTE};

#[derive(Clone)]
pub struct ClipboardSnapshot {
    formats: Vec<(u32, Vec<u8>)>,
}

pub fn take() -> Option<ClipboardSnapshot> {
    unsafe {
        open_clipboard()?;
        let mut formats = Vec::new();
        let mut format = 0u32;
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            if is_gdi_handle(format) {
                continue;
            }
            let Ok(handle) = GetClipboardData(format) else {
                continue;
            };
            if let Some(bytes) = copy_hglobal(handle) {
                formats.push((format, bytes));
            }
        }
        let _ = CloseClipboard();
        Some(ClipboardSnapshot { formats })
    }
}

pub fn restore(snapshot: &ClipboardSnapshot) -> bool {
    unsafe {
        if open_clipboard().is_none() {
            return false;
        }
        if EmptyClipboard().is_err() {
            let _ = CloseClipboard();
            return false;
        }
        let mut ok = true;
        for (format, bytes) in &snapshot.formats {
            if !set_hglobal(*format, bytes) {
                ok = false;
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

pub fn get_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

pub fn set_text(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_owned()))
        .is_ok()
}

fn is_gdi_handle(format: u32) -> bool {
    format == CF_BITMAP.0 as u32
        || format == CF_PALETTE.0 as u32
        || format == CF_METAFILEPICT.0 as u32
        || format == CF_ENHMETAFILE.0 as u32
}

unsafe fn open_clipboard() -> Option<()> {
    for _ in 0..20 {
        if OpenClipboard(None).is_ok() {
            return Some(());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    None
}

unsafe fn copy_hglobal(handle: HANDLE) -> Option<Vec<u8>> {
    let hglobal = HGLOBAL(handle.0);
    let size = GlobalSize(hglobal);
    if size == 0 {
        return None;
    }
    let ptr = GlobalLock(hglobal);
    if ptr.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(ptr as *const u8, size).to_vec();
    let _ = GlobalUnlock(hglobal);
    Some(bytes)
}

unsafe fn set_hglobal(format: u32, bytes: &[u8]) -> bool {
    let Ok(hglobal) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
        return false;
    };
    let ptr = GlobalLock(hglobal);
    if ptr.is_null() {
        return false;
    }
    if !bytes.is_empty() {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
    }
    let _ = GlobalUnlock(hglobal);
    if SetClipboardData(format, HANDLE(hglobal.0)).is_err() {
        let _ = windows::Win32::Foundation::GlobalFree(hglobal);
        return false;
    }
    true
}
