use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use std::ptr;

const STATUS_ENABLED: isize = 1;
const KEY_AE_PROP_DATA: u32 = u32::from_be_bytes(*b"prdt");
const KEY_AE_LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
const K_AE_OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    disable_legacy_launch_agent();
    let service = main_app_service()?;
    let currently = status(service) == STATUS_ENABLED;
    if enabled == currently {
        return Ok(());
    }
    let mut error: *mut AnyObject = ptr::null_mut();
    let ok: Bool = unsafe {
        if enabled {
            msg_send![service, registerAndReturnError: &mut error]
        } else {
            msg_send![service, unregisterAndReturnError: &mut error]
        }
    };
    if ok.as_bool() {
        Ok(())
    } else {
        Err(nserror_message(error))
    }
}

pub fn launched_as_login_item() -> bool {
    let Some(cls) = AnyClass::get(c"NSAppleEventManager") else {
        return false;
    };
    unsafe {
        let manager: *mut AnyObject = msg_send![cls, sharedAppleEventManager];
        if manager.is_null() {
            return false;
        }
        let event: *mut AnyObject = msg_send![manager, currentAppleEvent];
        if event.is_null() {
            return false;
        }
        let event_id: u32 = msg_send![event, eventID];
        if event_id != K_AE_OPEN_APPLICATION {
            return false;
        }
        let param: *mut AnyObject = msg_send![event, paramDescriptorForKeyword: KEY_AE_PROP_DATA];
        if param.is_null() {
            return false;
        }
        let value: u32 = msg_send![param, enumCodeValue];
        value == KEY_AE_LAUNCHED_AS_LOGIN_ITEM
    }
}

fn main_app_service() -> Result<*mut AnyObject, String> {
    let cls = AnyClass::get(c"SMAppService").ok_or_else(|| "SMAppService unavailable".to_owned())?;
    let service: *mut AnyObject = unsafe { msg_send![cls, mainAppService] };
    if service.is_null() {
        Err("SMAppService unavailable".to_owned())
    } else {
        Ok(service)
    }
}

fn status(service: *mut AnyObject) -> isize {
    unsafe { msg_send![service, status] }
}

fn nserror_message(error: *mut AnyObject) -> String {
    if error.is_null() {
        return "SMAppService failed".to_owned();
    }
    unsafe {
        let desc: *mut AnyObject = msg_send![error, localizedDescription];
        if desc.is_null() {
            return "SMAppService failed".to_owned();
        }
        let utf8: *const std::os::raw::c_char = msg_send![desc, UTF8String];
        if utf8.is_null() {
            "SMAppService failed".to_owned()
        } else {
            std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned()
        }
    }
}

fn disable_legacy_launch_agent() {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let dir = std::path::PathBuf::from(home).join("Library/LaunchAgents");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.to_ascii_lowercase().contains("sotto") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
