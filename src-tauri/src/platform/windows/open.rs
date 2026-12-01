use super::util::wide;
use crate::{
    config::schema::{Kind, Resource},
    protocol::AppError,
};
use std::{
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
pub fn open_web(url: &str) -> Result<(), AppError> {
    if crate::config::validate::web(url).is_none() {
        return Err(crate::protocol::INVALID);
    }
    let target = wide(url);
    let verb = wide("open");
    let mut info: SHELLEXECUTEINFOW = unsafe { zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = target.as_ptr();
    info.nShow = 1;
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(AppError::new("open_failed", "无法打开系统浏览器。"));
    }
    Ok(())
}
pub fn open_resource(resource: &Resource) -> Result<(), AppError> {
    if !resource.validate() {
        return Err(crate::protocol::INVALID);
    }
    let failed = || {
        AppError::new(
            "resource_open_failed",
            "无法打开资源，请检查系统应用和资源地址。",
        )
    };
    match resource.kind {
        Kind::Ssh => {
            use std::{os::windows::process::CommandExt, process::Command};
            use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
            let mut buffer = [0u16; 512];
            let length =
                unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
            if length == 0 || length >= buffer.len() {
                return Err(failed());
            }
            let executable =
                PathBuf::from(String::from_utf16_lossy(&buffer[..length])).join("OpenSSH/ssh.exe");
            if !executable.is_file() {
                return Err(AppError::new(
                    "ssh_unavailable",
                    "请先在 Windows 可选功能中安装 OpenSSH 客户端。",
                ));
            }
            let mut command = Command::new(executable);
            command.args(["-p", &resource.port.expect("validated port").to_string()]);
            // The user clicked an interactive SSH entry, so allocate its console.
            command
                .arg("--")
                .arg(&resource.address)
                .creation_flags(0x00000010)
                .spawn()
                .map_err(|_| failed())?;
        }
        Kind::Web => {
            open_web(&resource.address)?;
        }
        Kind::Nas => {
            use windows_sys::Win32::{
                System::Com::{
                    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                },
                System::SystemServices::SFGAO_FOLDER,
                UI::Shell::{SHOpenFolderAndSelectItems, SHParseDisplayName},
            };
            let initialized = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
            if initialized < 0 {
                return Err(failed());
            }
            let target = wide(&resource.address);
            let mut item = null_mut();
            let mut attributes = 0;
            let parsed = unsafe {
                SHParseDisplayName(
                    target.as_ptr(),
                    null_mut(),
                    &mut item,
                    SFGAO_FOLDER,
                    &mut attributes,
                )
            };
            let opened = if parsed >= 0 && !item.is_null() && attributes & SFGAO_FOLDER != 0 {
                // Folder-only API: a NAS filename can never become an executable launch.
                unsafe { SHOpenFolderAndSelectItems(item, 0, null(), 0) }
            } else {
                -1
            };
            unsafe {
                if !item.is_null() {
                    CoTaskMemFree(item.cast());
                }
                CoUninitialize();
            }
            if opened < 0 {
                return Err(failed());
            }
        }
    }
    Ok(())
}
