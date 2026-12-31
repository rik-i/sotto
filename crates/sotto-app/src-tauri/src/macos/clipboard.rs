use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};
use std::ptr::NonNull;

#[derive(Clone)]
pub struct ClipboardSnapshot {
    items: Vec<Vec<(String, Vec<u8>)>>,
}

pub fn take() -> Option<ClipboardSnapshot> {
    let pb = NSPasteboard::generalPasteboard();
    let Some(items) = pb.pasteboardItems() else {
        return Some(ClipboardSnapshot { items: Vec::new() });
    };
    let mut out = Vec::new();
    for i in 0..items.count() {
        let item = items.objectAtIndex(i);
        let types = item.types();
        let mut pairs = Vec::new();
        for t in 0..types.count() {
            let ty = types.objectAtIndex(t);
            let Some(data) = item.dataForType(&ty) else {
                continue;
            };
            pairs.push((ty.to_string(), nsdata_bytes(&data)));
        }
        if !pairs.is_empty() {
            out.push(pairs);
        }
    }
    Some(ClipboardSnapshot { items: out })
}

pub fn restore(snapshot: &ClipboardSnapshot) -> bool {
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    if snapshot.items.is_empty() {
        return true;
    }
    let mut writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = Vec::new();
    for item in &snapshot.items {
        let pb_item = NSPasteboardItem::new();
        for (ty, bytes) in item {
            let ns_ty = NSString::from_str(ty);
            let data = nsdata_from_bytes(bytes);
            if !pb_item.setData_forType(&data, &ns_ty) {
                return false;
            }
        }
        writers.push(ProtocolObject::from_retained(pb_item));
    }
    let array = NSArray::from_retained_slice(&writers);
    pb.writeObjects(&array)
}

pub fn get_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

pub fn set_text(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_owned()))
        .is_ok()
}

fn nsdata_bytes(data: &NSData) -> Vec<u8> {
    let len = data.length();
    let mut buf = vec![0u8; len];
    if len > 0
        && let Some(ptr) = NonNull::new(buf.as_mut_ptr().cast())
    {
        unsafe { data.getBytes_length(ptr, len) };
    }
    buf
}

fn nsdata_from_bytes(bytes: &[u8]) -> Retained<NSData> {
    unsafe { NSData::dataWithBytes_length(bytes.as_ptr().cast(), bytes.len()) }
}
