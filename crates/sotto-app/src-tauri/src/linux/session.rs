pub fn is_wayland() -> bool {
    if std::env::var("XDG_SESSION_TYPE")
        .is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
    {
        return true;
    }
    std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none()
}

pub fn is_x11() -> bool {
    std::env::var_os("DISPLAY").is_some() && !is_wayland()
}

pub fn overlay_supported() -> bool {
    is_x11()
}