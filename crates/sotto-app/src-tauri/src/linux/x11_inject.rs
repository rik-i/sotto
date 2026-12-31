use x11rb::connection::Connection;
use x11rb::protocol::xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use xkeysym::key;

use super::x11_keymap::keysym_to_keycode;

pub fn send_shift_insert() -> Result<bool, String> {
    let (conn, screen_idx) = RustConnection::connect(None).map_err(|e| e.to_string())?;
    let screen = &conn.setup().roots[screen_idx];
    let shift = keysym_to_keycode(&conn, key::Shift_L)?;
    let insert = keysym_to_keycode(&conn, key::Insert)?;
    fake(&conn, KEY_PRESS_EVENT, shift, screen.root)?;
    fake(&conn, KEY_PRESS_EVENT, insert, screen.root)?;
    fake(&conn, KEY_RELEASE_EVENT, insert, screen.root)?;
    fake(&conn, KEY_RELEASE_EVENT, shift, screen.root)?;
    conn.flush().map_err(|e| e.to_string())?;
    Ok(true)
}

fn fake(conn: &RustConnection, event: u8, keycode: u8, root: u32) -> Result<(), String> {
    conn.xtest_fake_input(event, keycode, 0, root, 0, 0, 0)
        .map_err(|e| e.to_string())?
        .check()
        .map_err(|e| e.to_string())?;
    Ok(())
}
