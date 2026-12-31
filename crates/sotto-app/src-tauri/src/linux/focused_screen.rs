use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
use x11rb::rust_connection::RustConnection;

pub fn focused_window_center() -> Option<(f64, f64)> {
    if !super::session::is_x11() {
        return None;
    }
    let (conn, screen_idx) = RustConnection::connect(None).ok()?;
    let screen = &conn.setup().roots[screen_idx];
    let atom = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let reply = conn
        .get_property(false, screen.root, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let window = reply.value32()?.next()?;
    if window == 0 {
        return None;
    }
    let geom = conn.get_geometry(window).ok()?.reply().ok()?;
    let translated = conn
        .translate_coordinates(window, screen.root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some((
        f64::from(translated.dst_x) + f64::from(geom.width) / 2.0,
        f64::from(translated.dst_y) + f64::from(geom.height) / 2.0,
    ))
}