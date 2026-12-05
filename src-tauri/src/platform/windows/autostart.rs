use crate::protocol::{AppError, Result};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE},
};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ERROR: AppError = AppError::new(
    "autostart_failed",
    "无法更新当前用户的登录自启项，请检查权限。",
);
fn command() -> Result<String> {
    Ok(format!(
        "\"{}\" --minimized",
        std::env::current_exe().map_err(|_| ERROR)?.display()
    ))
}
pub fn read() -> Result<bool> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    let value = hk
        .open_subkey_with_flags(RUN, KEY_READ)
        .and_then(|k| k.get_value::<String, _>("Rela"));
    match value {
        Ok(v) => Ok(v.eq_ignore_ascii_case(&command()?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ERROR),
    }
}
// An over-the-shoulder UAC prompt can run the uninstaller under a different
// administrator account. Match the installed executable in the loaded user hives.
pub fn remove_installed(exe: &std::path::Path) -> Result<()> {
    if !exe.is_absolute() {
        return Err(ERROR);
    }
    let normalized = exe.to_string_lossy();
    let expected = format!(
        "\"{}\" --minimized",
        normalized.strip_prefix(r"\\?\").unwrap_or(&normalized)
    );
    let users = RegKey::predef(winreg::enums::HKEY_USERS);
    for name in users.enum_keys() {
        let sid = name.map_err(|_| ERROR)?;
        if !sid.starts_with("S-1-") || sid.ends_with("_Classes") {
            continue;
        }
        let key = match users.open_subkey_with_flags(format!(r"{sid}\{RUN}"), KEY_READ) {
            Ok(key) => key,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                continue;
            }
            Err(_) => return Err(ERROR),
        };
        if key
            .get_value::<String, _>("Rela")
            .is_ok_and(|v| v.eq_ignore_ascii_case(&expected))
        {
            match users
                .open_subkey_with_flags(format!(r"{sid}\{RUN}"), KEY_SET_VALUE)
                .and_then(|key| key.delete_value("Rela"))
            {
                Ok(()) => (),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                    ) =>
                {
                    continue;
                }
                Err(_) => return Err(ERROR),
            }
        }
    }
    Ok(())
}
pub fn set(enabled: bool) -> Result<()> {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let (key, _) = hk.create_subkey(RUN).map_err(|_| ERROR)?;
        key.set_value("Rela", &command()?).map_err(|_| ERROR)
    } else {
        match hk
            .open_subkey_with_flags(RUN, KEY_SET_VALUE)
            .and_then(|key| key.delete_value("Rela"))
        {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ERROR),
        }
    }
}
