use super::unix::{AUTH, SERVICE};
use crate::{engine::cli_rpc::CONFLICT, protocol::Result};
use std::{
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::PathBuf,
    process::Command,
};

pub const ROOT: &str = "/var/db/com.starxy.rela.network";
pub const ENGINE_DIR: &str = "/Library/PrivilegedHelperTools/com.starxy.rela.network";
pub const UNIT_PATH: &str = "/Library/LaunchDaemons/com.starxy.rela.network.plist";
pub const UNIT: &str = include_str!("../../installer/com.starxy.rela.network.plist");
const LABEL: &str = "system/com.starxy.rela.network";
const CTL: &str = "/bin/launchctl";
pub const OPENER: &str = "/usr/bin/open";
pub const PING: &str = "/sbin/ping";
pub const PING_ARGS: &[&str] = &["-n", "-c", "1", "-W", "1200"];
pub const LOGIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>com.starxy.rela.login</string>
<key>ProgramArguments</key><array><string>/usr/bin/open</string><string>-gj</string><string>-b</string><string>com.starxy.rela</string><string>--args</string><string>--minimized</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#;
pub fn login_file() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join("Library/LaunchAgents/com.starxy.rela.login.plist"))
}
pub fn tun_name(name: &str) -> bool {
    name.strip_prefix("utun")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}
pub fn clipboard(write: bool) -> (&'static str, &'static [&'static str]) {
    (
        if write {
            "/usr/bin/pbcopy"
        } else {
            "/usr/bin/pbpaste"
        },
        &[],
    )
}
pub fn elevate(mode: &str, uid: u32) -> Result<()> {
    // Only fixed executable/operation names and a decimal UID reach the shell.
    let suffix = match mode {
        "--network-install" => format!("--network-install {uid}"),
        "--network-remove" => "--network-remove".to_owned(),
        _ => return Err(AUTH),
    };
    let script =
        format!(r#"do shell script "{ENGINE_DIR}/rela {suffix}" with administrator privileges"#);
    Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
        .map_err(|_| AUTH)?
        .success()
        .then_some(())
        .ok_or(AUTH)
}
pub fn peer_uid(stream: &UnixStream) -> Result<u32> {
    let (mut uid, mut gid) = (0, 0);
    let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    (rc == 0).then_some(uid).ok_or(SERVICE)
}
fn loaded() -> Result<Option<String>> {
    let output = Command::new(CTL)
        .args(["print", LABEL])
        .output()
        .map_err(|_| SERVICE)?;
    Ok(output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
}
pub fn check_unit(registered: bool) -> Result<()> {
    if let Some(info) = loaded()?
        && !(registered
            && info
                .lines()
                .any(|l| l.trim().strip_prefix("path = ") == Some(UNIT_PATH)))
    {
        return Err(CONFLICT);
    }
    Ok(())
}
fn ctl(args: &[&str]) -> Result<()> {
    Command::new(CTL)
        .args(args)
        .status()
        .map_err(|_| SERVICE)?
        .success()
        .then_some(())
        .ok_or(SERVICE)
}
pub fn activate() -> Result<()> {
    deactivate()?;
    ctl(&["enable", LABEL])?;
    ctl(&["bootstrap", "system", UNIT_PATH])
}
pub fn deactivate() -> Result<()> {
    if loaded()?.is_some() {
        ctl(&["bootout", LABEL])?;
    }
    Ok(())
}
pub fn reload() -> Result<()> {
    Ok(())
}
pub fn is_rela_unit(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    text.contains("<string>com.starxy.rela.network</string>")
        && text.contains(&format!("<string>{ENGINE_DIR}/rela</string>"))
        && text.contains("<string>--network-broker</string>")
}
