use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    GetDC, GetDIBits, GetEnhMetaFileBits, GetMetaFileBitsEx, GetObjectW, ReleaseDC, SetEnhMetaFileBits,
    SetMetaFileBitsEx, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HENHMETAFILE,
    HMETAFILE,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    SetClipboardData, METAFILEPICT,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DIB, CF_ENHMETAFILE, CF_METAFILEPICT, CF_PALETTE,
};

const STORED_BITMAP_AS_DIB: u32 = CF_DIB.0 as u32;
const STORED_ENHMETAFILE_BITS: u32 = 0xFFFF_0001;
const STORED_METAFILE_BITS: u32 = 0xFFFF_0002;

#[derive(Clone)]
pub struct ClipboardSnapshot {
    formats: Vec<(u32, Vec<u8>)>,
}

pub fn take() -> Option<ClipboardSnapshot> {
    unsafe {
        open_clipboard()?;
        let mut formats = Vec::new();
        let mut saw_dib = false;
        let mut format = 0u32;
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            if format == CF_DIB.0 as u32 || format == CF_DIBV5_FORMAT {
                saw_dib = true;
            }
            if format == CF_BITMAP.0 as u32 {
                continue;
            }
            let Ok(handle) = GetClipboardData(format) else {
                continue;
            };
            if format == CF_ENHMETAFILE.0 as u32 {
                if let Some(bytes) = copy_enhmetafile(handle) {
                    formats.push((STORED_ENHMETAFILE_BITS, bytes));
                }
                continue;
            }
            if format == CF_METAFILEPICT.0 as u32 {
                if let Some(bytes) = copy_metafilepict(handle) {
                    formats.push((STORED_METAFILE_BITS, bytes));
                }
                continue;
            }
            if format == CF_PALETTE.0 as u32 {
                continue;
            }
            if let Some(bytes) = copy_hglobal(handle) {
                formats.push((format, bytes));
            }
        }
        if !saw_dib
            && let Ok(handle) = GetClipboardData(CF_BITMAP.0 as u32)
            && let Some(bytes) = bitmap_to_dib(handle)
        {
            formats.push((STORED_BITMAP_AS_DIB, bytes));
        }
        let _ = CloseClipboard();
        Some(ClipboardSnapshot { formats })
    }
}

const CF_DIBV5_FORMAT: u32 = 17;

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
            let restored = if *format == STORED_ENHMETAFILE_BITS {
                restore_enhmetafile(bytes)
            } else if *format == STORED_METAFILE_BITS {
                restore_metafile(bytes)
            } else {
                set_hglobal(*format, bytes)
            };
            if !restored {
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
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) }.to_vec();
    let _ = unsafe { GlobalUnlock(hglobal) };
    Some(bytes)
}

unsafe fn set_hglobal(format: u32, bytes: &[u8]) -> bool {
    let Ok(hglobal) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
        return false;
    };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return false;
    }
    if !bytes.is_empty() {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len()) };
    }
    let _ = unsafe { GlobalUnlock(hglobal) };
    if unsafe { SetClipboardData(format, HANDLE(hglobal.0)) }.is_err() {
        let _ = unsafe { windows::Win32::Foundation::GlobalFree(hglobal) };
        return false;
    }
    true
}

unsafe fn bitmap_to_dib(handle: HANDLE) -> Option<Vec<u8>> {
    let hbm = HBITMAP(handle.0);
    let mut bitmap = BITMAP::default();
    if GetObjectW(
        hbm,
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bitmap as *mut _ as *mut _),
    ) == 0
    {
        return None;
    }
    let hdc = GetDC(HWND(std::ptr::null_mut()));
    if hdc.0.is_null() {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: bitmap.bmWidth,
            biHeight: bitmap.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    };
    let stride = ((bitmap.bmWidth * 32 + 31) / 32) * 4;
    let image_size = (stride * bitmap.bmHeight.abs()) as usize;
    let mut pixels = vec![0u8; image_size];
    let lines = GetDIBits(
        hdc,
        hbm,
        0,
        bitmap.bmHeight.unsigned_abs(),
        Some(pixels.as_mut_ptr() as *mut _),
        &mut info,
        DIB_RGB_COLORS,
    );
    let _ = ReleaseDC(HWND(std::ptr::null_mut()), hdc);
    if lines == 0 {
        return None;
    }
    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let mut out = vec![0u8; header_size + pixels.len()];
    std::ptr::copy_nonoverlapping(
        &info.bmiHeader as *const _ as *const u8,
        out.as_mut_ptr(),
        header_size,
    );
    out[header_size..].copy_from_slice(&pixels);
    Some(out)
}

unsafe fn copy_enhmetafile(handle: HANDLE) -> Option<Vec<u8>> {
    let hemf = HENHMETAFILE(handle.0);
    let size = unsafe { GetEnhMetaFileBits(hemf, None) };
    if size == 0 {
        return None;
    }
    let mut bytes = vec![0u8; size as usize];
    if unsafe { GetEnhMetaFileBits(hemf, Some(&mut bytes)) } == 0 {
        return None;
    }
    Some(bytes)
}

unsafe fn restore_enhmetafile(bytes: &[u8]) -> bool {
    let hemf = unsafe { SetEnhMetaFileBits(bytes) };
    if hemf.is_invalid() {
        return false;
    }
    unsafe { SetClipboardData(CF_ENHMETAFILE.0 as u32, HANDLE(hemf.0)) }.is_ok()
}

unsafe fn copy_metafilepict(handle: HANDLE) -> Option<Vec<u8>> {
    let pict_bytes = unsafe { copy_hglobal(handle) }?;
    if pict_bytes.len() < std::mem::size_of::<METAFILEPICT>() {
        return None;
    }
    let pict = unsafe { std::ptr::read_unaligned(pict_bytes.as_ptr() as *const METAFILEPICT) };
    let hmf = HMETAFILE(pict.hMF.0);
    let size = unsafe { GetMetaFileBitsEx(hmf, 0, None) };
    if size == 0 {
        return None;
    }
    let mut bits = vec![0u8; size as usize];
    if unsafe { GetMetaFileBitsEx(hmf, size, Some(bits.as_mut_ptr() as *mut _)) } == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(12 + bits.len());
    out.extend_from_slice(&pict.mm.to_le_bytes());
    out.extend_from_slice(&pict.xExt.to_le_bytes());
    out.extend_from_slice(&pict.yExt.to_le_bytes());
    out.extend_from_slice(&bits);
    Some(out)
}

unsafe fn restore_metafile(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    let Ok(mm_bytes) = bytes[0..4].try_into() else {
        return false;
    };
    let Ok(x_bytes) = bytes[4..8].try_into() else {
        return false;
    };
    let Ok(y_bytes) = bytes[8..12].try_into() else {
        return false;
    };
    let mm = i32::from_le_bytes(mm_bytes);
    let x_ext = i32::from_le_bytes(x_bytes);
    let y_ext = i32::from_le_bytes(y_bytes);
    let hmf = unsafe { SetMetaFileBitsEx(&bytes[12..]) };
    if hmf.is_invalid() {
        return false;
    }
    let pict = METAFILEPICT {
        mm,
        xExt: x_ext,
        yExt: y_ext,
        hMF: hmf,
    };
    let Ok(hglobal) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of::<METAFILEPICT>()) else {
        return false;
    };
    let ptr = unsafe { GlobalLock(hglobal) };
    if ptr.is_null() {
        return false;
    }
    unsafe { std::ptr::write_unaligned(ptr as *mut METAFILEPICT, pict) };
    let _ = unsafe { GlobalUnlock(hglobal) };
    if unsafe { SetClipboardData(CF_METAFILEPICT.0 as u32, HANDLE(hglobal.0)) }.is_err() {
        let _ = unsafe { windows::Win32::Foundation::GlobalFree(hglobal) };
        return false;
    }
    true
}
