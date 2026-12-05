use super::unix::{AUTH, SERVICE};
use crate::{engine::cli_rpc::CONFLICT, protocol::Result};
use std::{
    mem,
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::PathBuf,
    process::Command,
};

pub const ROOT: &str = "/var/lib/rela-network";
pub const ENGINE_DIR: &str = "/usr/lib/Rela/engine";
pub const UNIT_PATH: &str = "/etc/systemd/system/rela-network.service";
pub const UNIT: &str = include_str!("../../installer/rela-network.service");
const NAME: &str = "rela-network.service";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
pub const OPENER: &str = "/usr/bin/xdg-open";
pub const PING: &str = "/usr/bin/ping";
pub const PING_ARGS: &[&str] = &["-n", "-c", "1", "-W", "1"];
pub const LOGIN: &str = "[Desktop Entry]\nType=Application\nName=Rela\nExec=/usr/bin/rela --minimized\nTerminal=false\n";

pub fn login_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("autostart/com.starxy.rela.desktop"))
}
pub fn tun_name(name: &str) -> bool {
    name == "Rela"
}
pub fn clipboard(write: bool) -> (&'static str, &'static [&'static str]) {
    match (std::env::var_os("WAYLAND_DISPLAY").is_some(), write) {
        (true, true) => ("/usr/bin/wl-copy", &[]),
        (true, false) => ("/usr/bin/wl-paste", &["--no-newline"]),
        (false, true) => ("/usr/bin/xclip", &["-selection", "clipboard", "-in"]),
        (false, false) => ("/usr/bin/xclip", &["-selection", "clipboard", "-out"]),
    }
}
pub fn elevate(mode: &str, uid: u32) -> Result<()> {
    let mut cmd = Command::new("/usr/bin/pkexec");
    cmd.args(["/usr/bin/rela", mode]);
    if mode == "--network-install" {
        cmd.arg(uid.to_string());
    }
    cmd.status()
        .map_err(|_| AUTH)?
        .success()
        .then_some(())
        .ok_or(AUTH)
}
pub fn peer_uid(stream: &UnixStream) -> Result<u32> {
    let mut cred: libc::ucred = unsafe { mem::zeroed() };
    let mut size = mem::size_of_val(&cred) as libc::socklen_t;
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut size,
        )
    };
    (rc == 0).then_some(cred.uid).ok_or(SERVICE)
}
fn ctl(args: &[&str]) -> Result<()> {
    Command::new(SYSTEMCTL)
        .args(args)
        .status()
        .map_err(|_| SERVICE)?
        .success()
        .then_some(())
        .ok_or(SERVICE)
}
pub fn check_unit(registered: bool) -> Result<()> {
    let output = Command::new(SYSTEMCTL)
        .args(["show", "--property=FragmentPath", "--value", NAME])
        .output()
        .map_err(|_| SERVICE)?;
    let path = std::str::from_utf8(&output.stdout)
        .map_err(|_| SERVICE)?
        .trim();
    if !path.is_empty() && !(registered && path == UNIT_PATH) {
        return Err(CONFLICT);
    }
    Ok(())
}
pub fn activate() -> Result<()> {
    reload()?;
    ctl(&["enable", NAME])?;
    ctl(&["restart", NAME])
}
pub fn deactivate() -> Result<()> {
    ctl(&["disable", "--now", NAME])
}
pub fn reload() -> Result<()> {
    ctl(&["daemon-reload"])
}
pub fn is_rela_unit(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut has_exec = false;
    let mut has_root = false;
    for line in text.lines().map(str::trim) {
        if line == "ExecStart=/usr/bin/rela --network-broker" {
            has_exec = true;
        } else if line.starts_with("ReadWritePaths=") && line.contains(ROOT) {
            has_root = true;
        } else if line.starts_with("ExecStart=") {
            return false;
        }
    }
    has_exec && has_root
}
