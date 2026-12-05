use super::{
    deploy, dpapi, security,
    util::{descriptor, wide},
};
use crate::{
    engine::toml_gen::Profile,
    protocol::{AppError, Result, STORAGE},
};
use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{Read, Write},
    mem::{size_of, zeroed},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_CANCELLED, GENERIC_WRITE, GetLastError, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    },
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{
        CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TEMPORARY,
        FILE_SHARE_READ,
    },
    System::Threading::{GetExitCodeProcess, WaitForSingleObject},
    UI::{
        Shell::{
            IsUserAnAdmin, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
            SHELLEXECUTEINFOW, ShellExecuteExW,
        },
        WindowsAndMessaging::SW_HIDE,
    },
};
use zeroize::Zeroizing;
const DENIED: AppError = AppError::new("permission_cancelled", "已取消管理员授权。");
const FAILED: AppError = AppError::new(
    "deployment_failed",
    "网络服务维护失败，请检查组件、系统权限和同名服务。",
);
pub fn quote_argument(value: &OsStr) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for ch in value.to_string_lossy().chars() {
        if ch == '\\' {
            slashes += 1;
            continue;
        }
        out.extend(std::iter::repeat_n(
            '\\',
            if ch == '"' { slashes * 2 + 1 } else { slashes },
        ));
        slashes = 0;
        out.push(ch);
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

struct Request(PathBuf);
impl Drop for Request {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn request(profile: &Profile) -> Result<Request> {
    let sid = security::current_user_sid()?;
    let desc = descriptor(&format!(
        "O:{sid}D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;{sid})"
    ))?;
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: desc.0,
        bInheritHandle: 0,
    };
    let path = std::env::temp_dir().join(format!("rela-{}.req", uuid::Uuid::new_v4()));
    let raw = unsafe {
        CreateFileW(
            wide(&path).as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ,
            &attrs,
            CREATE_NEW,
            FILE_ATTRIBUTE_TEMPORARY,
            null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(STORAGE);
    }
    let guard = Request(path);
    let mut file = unsafe { File::from_raw_handle(raw) };
    let plain = Zeroizing::new(serde_json::to_vec(profile).map_err(|_| STORAGE)?);
    file.write_all(&dpapi::seal_request(&plain)?)
        .and_then(|_| file.sync_all())
        .map_err(|_| STORAGE)?;
    Ok(guard)
}
pub fn deploy(profile: &Profile) -> Result<()> {
    let req = request(profile)?;
    launch("--elevate-deploy", Some(&req.0))
}
pub fn uninstall() -> Result<()> {
    launch("--elevate-uninstall", None)
}
fn launch(mode: &str, request: Option<&Path>) -> Result<()> {
    let file = wide(std::env::current_exe().map_err(|_| FAILED)?);
    let args = wide(request.map_or_else(
        || mode.to_owned(),
        |p| format!("{mode} {}", quote_argument(p.as_os_str())),
    ));
    let verb = wide("runas");
    let mut info: SHELLEXECUTEINFOW = unsafe { zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = args.as_ptr();
    info.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(if unsafe { GetLastError() } == ERROR_CANCELLED {
            DENIED
        } else {
            FAILED
        });
    }
    if info.hProcess.is_null() {
        return Err(FAILED);
    }
    let proc = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
    let mut exit = 1;
    if unsafe { WaitForSingleObject(proc.as_raw_handle(), 120_000) } != WAIT_OBJECT_0
        || unsafe { GetExitCodeProcess(proc.as_raw_handle(), &mut exit) } == 0
        || exit != 0
    {
        return Err(FAILED);
    }
    Ok(())
}
pub fn entry(args: &[std::ffi::OsString]) -> Option<Result<()>> {
    let mode = args.first()?.to_str()?;
    if !matches!(
        mode,
        "--elevate-deploy" | "--elevate-uninstall" | "--installer-stop" | "--installer-uninstall"
    ) {
        return None;
    }
    if unsafe { IsUserAnAdmin() } == 0 {
        return Some(Err(FAILED));
    }
    Some(match (mode, args.len()) {
        ("--installer-stop", 1) => super::scm::stop(),
        ("--installer-uninstall", 2) => deploy::uninstall()
            .and_then(|()| super::autostart::remove_installed(Path::new(&args[1]))),
        ("--elevate-uninstall", 1) => deploy::uninstall(),
        ("--elevate-deploy", 2) => apply(Path::new(&args[1])),
        _ => Err(FAILED),
    })
}
fn apply(path: &Path) -> Result<()> {
    let (sid, blob) = {
        let meta = fs::symlink_metadata(path).map_err(|_| STORAGE)?;
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(FAILED);
        }
        let file = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .map_err(|_| STORAGE)?;
        let sid = security::file_owner_sid(&file)?;
        let mut blob = Vec::new();
        file.take(65537)
            .read_to_end(&mut blob)
            .map_err(|_| STORAGE)?;
        (sid, blob)
    };
    let _ = fs::remove_file(path);
    if blob.len() > 65536 {
        return Err(FAILED);
    }
    let plain = Zeroizing::new(dpapi::transform(&blob, false)?);
    let profile: Profile = serde_json::from_slice(&plain).map_err(|_| FAILED)?;
    deploy::install(&profile, sid)
}
