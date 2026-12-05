use super::{
    security::service_directory,
    util::{LocalAllocation, descriptor, string_from_wide, wide},
};
use crate::{
    engine::{ServiceState, cli_rpc::CONFLICT, toml_gen::PORTAL},
    protocol::AppError,
};
use std::{
    mem::{size_of, zeroed},
    path::Path,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_SERVICE_DOES_NOT_EXIST, GetLastError},
    Security::DACL_SECURITY_INFORMATION,
    System::Services::*,
};
const SERVICE_NAME: &str = "RelaEasyTier";
pub(super) const PIPE_PORTAL: &str = "pipe://rela";
pub(super) const AUTO_PORTAL: &str = "127.0.0.1:35888+";
const UPGRADE: AppError = AppError::new(
    "permission_required",
    "检测到旧版 Rela 网络服务，请点击连接，授权升级。",
);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Registration {
    Current,
    Legacy,
}
struct ServiceHandle(SC_HANDLE);
impl Drop for ServiceHandle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
pub(super) fn service_control_sddl(controller: Option<&str>) -> Result<String, AppError> {
    // Users can read status/config metadata. Only the approved user can start/stop;
    // changing the executable, service configuration, DACL or owner remains privileged.
    let mut sddl = String::from("D:P(A;;0xF01FF;;;SY)(A;;0xF01FF;;;BA)(A;;0x20005;;;AU)");
    if let Some(sid) = controller {
        if !sid.starts_with("S-1-")
            || sid.len() > 192
            || !sid
                .split('-')
                .skip(1)
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(service_error());
        }
        sddl.push_str(&format!("(A;;0x20035;;;{sid})"));
    }
    Ok(sddl)
}

pub fn authorize_service_controller(controller: Option<&str>) -> Result<(), AppError> {
    let result = service_control_sddl(controller).and_then(|sddl| set_service_security(&sddl));
    result.map_err(|_| {
        AppError::new(
            "service_permissions_failed",
            "网络服务启停权限设置失败，请重新连接以完成系统授权。",
        )
    })
}

pub fn set_service_security(sddl: &str) -> Result<(), AppError> {
    if sddl.len() > 4096 || sddl.contains('\0') {
        return Err(service_error());
    }
    let desc = descriptor(sddl)?;
    let Some((service, Registration::Current)) = owned_handle(0x00040000)? else {
        return Err(service_error());
    };
    if unsafe { SetServiceObjectSecurity(service.0, DACL_SECURITY_INFORMATION, desc.0) } == 0 {
        return Err(service_error());
    }
    Ok(())
}
fn service_handle(access: u32) -> Result<Option<ServiceHandle>, AppError> {
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
    if manager.is_null() {
        return Err(service_error());
    }
    let manager = ServiceHandle(manager);
    let service = unsafe { OpenServiceW(manager.0, wide(SERVICE_NAME).as_ptr(), access) };
    if service.is_null() {
        if unsafe { GetLastError() } == ERROR_SERVICE_DOES_NOT_EXIST {
            return Ok(None);
        }
        return Err(service_error());
    }
    Ok(Some(ServiceHandle(service)))
}

fn service_error() -> AppError {
    AppError::new(
        "service_unavailable",
        "无法访问 Rela 的网络引擎服务，请检查系统权限。",
    )
}

fn status(service: &ServiceHandle) -> Result<(ServiceState, u32), AppError> {
    let mut status: SERVICE_STATUS_PROCESS = unsafe { zeroed() };
    let mut needed = 0;
    if unsafe {
        QueryServiceStatusEx(
            service.0,
            SC_STATUS_PROCESS_INFO,
            (&mut status as *mut SERVICE_STATUS_PROCESS).cast(),
            size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    } == 0
    {
        return Err(service_error());
    }
    let state = match status.dwCurrentState {
        SERVICE_RUNNING => ServiceState::Running,
        SERVICE_START_PENDING => ServiceState::Starting,
        SERVICE_STOP_PENDING => ServiceState::Stopping,
        _ => ServiceState::Stopped,
    };
    Ok((state, status.dwProcessId))
}

fn raw_stop() -> Result<(), AppError> {
    let Some((service, _)) = owned_handle(SERVICE_STOP)? else {
        return Ok(());
    };
    let mut status: SERVICE_STATUS = unsafe { zeroed() };
    if unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) } == 0
        && unsafe { GetLastError() } != windows_sys::Win32::Foundation::ERROR_SERVICE_NOT_ACTIVE
    {
        return Err(service_error());
    }
    Ok(())
}

fn raw_start(service: &ServiceHandle) -> Result<(), AppError> {
    if unsafe { StartServiceW(service.0, 0, null()) } == 0
        && unsafe { GetLastError() }
            != windows_sys::Win32::Foundation::ERROR_SERVICE_ALREADY_RUNNING
    {
        return Err(service_error());
    }
    Ok(())
}

fn owned_handle(access: u32) -> Result<Option<(ServiceHandle, Registration)>, AppError> {
    let Some(service) = service_handle(access | SERVICE_QUERY_CONFIG)? else {
        return Ok(None);
    };
    let mut needed = 0;
    unsafe {
        QueryServiceConfigW(service.0, null_mut(), 0, &mut needed);
    }
    if needed == 0 || needed > 64 * 1024 {
        return Err(service_error());
    }
    let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    if unsafe { QueryServiceConfigW(service.0, config, needed, &mut needed) } == 0 {
        return Err(service_error());
    }
    let command = unsafe { string_from_wide((*config).lpBinaryPathName) };
    let kind = registration(&command, &service_directory()?).ok_or(CONFLICT)?;
    Ok(Some((service, kind)))
}

pub(super) fn registration(binary: &str, root: &Path) -> Option<Registration> {
    let command = wide(binary);
    let mut count = 0;
    let argv =
        unsafe { windows_sys::Win32::UI::Shell::CommandLineToArgvW(command.as_ptr(), &mut count) };
    if argv.is_null() {
        return None;
    }
    let _allocation = LocalAllocation(argv.cast());
    if count != 9 {
        return None;
    }
    let args: Vec<String> = (0..count as usize)
        .map(|index| unsafe { string_from_wide(*argv.add(index)) })
        .collect();
    if args[1] != "--disable-env-parsing"
        || args[2] != "--config-file"
        || !path_argument_matches(&args[3], &root.join("core.toml"))
        || args[4] != "--rpc-portal"
        || args[6] != "--rpc-portal-whitelist"
        || args[7] != "127.0.0.1/32"
        || args[8] != "--no-listener"
    {
        return None;
    }
    let current = path_argument_matches(&args[0], &root.join("engine").join("easytier-core.exe"));
    let legacy_bin = current
        || path_argument_matches(&args[0], &root.join("engine-v2").join("easytier-core.exe"));
    match args[5].as_str() {
        PIPE_PORTAL if current => Some(Registration::Current),
        AUTO_PORTAL if current => Some(Registration::Legacy),
        PORTAL if legacy_bin => Some(Registration::Legacy),
        _ => None,
    }
}

pub(super) fn path_argument_matches(value: &str, expected: &Path) -> bool {
    // std::fs::canonicalize in the official CLI emits extended-length local paths.
    let value = value.strip_prefix(r"\\?\").unwrap_or(value);
    value.eq_ignore_ascii_case(&expected.to_string_lossy())
}

fn raw_delete() -> Result<(), AppError> {
    let Some((service, _)) = owned_handle(0x00010000)? else {
        return Ok(());
    };
    if unsafe { DeleteService(service.0) } == 0
        && unsafe { GetLastError() }
            != windows_sys::Win32::Foundation::ERROR_SERVICE_MARKED_FOR_DELETE
    {
        return Err(service_error());
    }
    Ok(())
}

pub fn state() -> Result<ServiceState, AppError> {
    let Some((service, _)) = owned_handle(SERVICE_QUERY_STATUS)? else {
        return Ok(ServiceState::NotInstalled);
    };
    Ok(status(&service)?.0)
}

pub(super) fn is_current() -> Result<bool, AppError> {
    Ok(matches!(owned_handle(0)?, Some((_, Registration::Current))))
}

pub(super) fn running_pipe() -> Result<Option<(String, u32)>, AppError> {
    let Some((service, kind)) = owned_handle(SERVICE_QUERY_STATUS)? else {
        return Ok(None);
    };
    let (state, pid) = status(&service)?;
    if state != ServiceState::Running || pid == 0 {
        return Ok(None);
    }
    if kind == Registration::Legacy {
        return Err(UPGRADE);
    }
    let Some(pipe) = super::net::published_pipe(&service_directory()?.join("core.rpc"), pid)?
    else {
        return Ok(None);
    };
    Ok(Some((pipe, pid)))
}
pub fn stop() -> Result<(), AppError> {
    match state()? {
        ServiceState::Stopped | ServiceState::NotInstalled => return Ok(()),
        ServiceState::Stopping => (),
        _ => raw_stop()?,
    }
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if matches!(state()?, ServiceState::Stopped | ServiceState::NotInstalled) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100))
    }
    Err(AppError::new(
        "service_timeout",
        "网络服务尚未停止，请稍后重试。",
    ))
}
pub fn start() -> Result<(), AppError> {
    let (service, kind) =
        owned_handle(SERVICE_START | SERVICE_QUERY_STATUS)?.ok_or_else(service_error)?;
    if kind == Registration::Legacy {
        return Err(UPGRADE);
    }
    match status(&service)?.0 {
        ServiceState::Running | ServiceState::Starting => Ok(()),
        ServiceState::Stopped => raw_start(&service),
        _ => Err(service_error()),
    }
}
pub fn remove() -> Result<(), AppError> {
    stop()?;
    if state()? != ServiceState::NotInstalled {
        raw_delete()?;
    }
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if state()? == ServiceState::NotInstalled {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100))
    }
    Err(service_error())
}
