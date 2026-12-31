use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::geometry::CGRect;

const ON_SCREEN_ONLY: u32 = 1 << 0;
const EXCLUDE_DESKTOP: u32 = 1 << 4;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> core_foundation::array::CFArrayRef;
}

pub fn focused_window_center() -> Option<(f64, f64)> {
    unsafe {
        let list = CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0);
        if list.is_null() {
            return None;
        }
        let windows: CFArray<CFDictionary<CFString, CFType>> = CFArray::wrap_under_create_rule(list);
        let self_pid = std::process::id() as i64;
        let front_pid = frontmost_pid().unwrap_or(0);
        for window in windows.iter() {
            let layer = dict_i64(&window, "kCGWindowLayer").unwrap_or(0);
            if layer != 0 {
                continue;
            }
            let pid = dict_i64(&window, "kCGWindowOwnerPID").unwrap_or(0);
            if pid == self_pid {
                continue;
            }
            if front_pid != 0 && pid != front_pid {
                continue;
            }
            let Some(bounds) = dict_bounds(&window) else {
                continue;
            };
            if bounds.size.width < 40.0 || bounds.size.height < 40.0 {
                continue;
            }
            return Some((
                bounds.origin.x + bounds.size.width / 2.0,
                bounds.origin.y + bounds.size.height / 2.0,
            ));
        }
        None
    }
}

fn frontmost_pid() -> Option<i64> {
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    let app = workspace.frontmostApplication()?;
    Some(app.processIdentifier() as i64)
}

fn dict_i64(dict: &CFDictionary<CFString, CFType>, key: &str) -> Option<i64> {
    let key = CFString::new(key);
    let value = dict.find(&key)?;
    value.downcast::<CFNumber>()?.to_i64()
}

fn dict_bounds(dict: &CFDictionary<CFString, CFType>) -> Option<CGRect> {
    let key = CFString::new("kCGWindowBounds");
    let value = dict.find(&key)?;
    let bounds = value.downcast::<CFDictionary>()?;
    let x = dict_f64_raw(&bounds, "X")?;
    let y = dict_f64_raw(&bounds, "Y")?;
    let w = dict_f64_raw(&bounds, "Width")?;
    let h = dict_f64_raw(&bounds, "Height")?;
    Some(CGRect::new(
        &core_graphics::geometry::CGPoint::new(x, y),
        &core_graphics::geometry::CGSize::new(w, h),
    ))
}

fn dict_f64_raw(dict: &CFDictionary, key: &str) -> Option<f64> {
    let key = CFString::new(key);
    let value = dict.find(key.as_concrete_TypeRef() as *const _)?;
    let number = unsafe { CFNumber::wrap_under_get_rule(*value as _) };
    number.to_f64()
}