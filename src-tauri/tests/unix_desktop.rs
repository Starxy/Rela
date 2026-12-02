#![cfg(unix)]
use rela::platform::{Native, PlatformOps};
use std::net::Ipv4Addr;

#[test]
#[ignore = "requires a disposable logged-in desktop with its own clipboard"]
fn login_clipboard_and_latency_use_the_desktop_session() {
    let platform = Native;
    assert!(!platform.autostart().unwrap());
    platform.set_autostart(true).unwrap();
    assert!(platform.autostart().unwrap());
    platform.set_autostart(false).unwrap();
    assert!(!platform.autostart().unwrap());
    let text = "Rela 剪贴板 · network";
    platform.clipboard_write(text).unwrap();
    assert_eq!(platform.clipboard_read().unwrap(), text);
    assert!(platform.ping(Ipv4Addr::LOCALHOST).is_some());
}
