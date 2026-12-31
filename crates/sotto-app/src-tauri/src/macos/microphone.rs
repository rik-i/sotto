use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};

const AV_AUTH_DENIED: i64 = 2;
const AV_AUTH_RESTRICTED: i64 = 1;

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

pub fn is_denied() -> bool {
    matches!(authorization_status(), AV_AUTH_DENIED | AV_AUTH_RESTRICTED)
}

pub fn is_granted() -> Option<bool> {
    match authorization_status() {
        0 => None,
        3 => Some(true),
        _ => Some(false),
    }
}

fn authorization_status() -> i64 {
    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else {
        return 0;
    };
    let media: *mut AnyObject = unsafe {
        let nsstring = AnyClass::get(c"NSString").expect("NSString");
        msg_send![nsstring, stringWithUTF8String: c"soun".as_ptr()]
    };
    unsafe { msg_send![cls, authorizationStatusForMediaType: media] }
}
