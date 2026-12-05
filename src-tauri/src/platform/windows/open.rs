use super::util::wide;
use crate::{
    config::schema::{Kind, Resource},
    protocol::AppError,
};
use std::{
    mem::{size_of, zeroed},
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
        Kind::Ssh => return Err(crate::protocol::INVALID),
        Kind::Web => {
            open_web(&resource.address)?;
        }
        Kind::Nas => {
            let address = resource.address.clone();
            std::thread::spawn(move || open_nas_sta(&address))
                .join()
                .map_err(|_| failed())??;
        }
    }
    Ok(())
}

fn open_nas_sta(address: &str) -> Result<(), AppError> {
    use windows_sys::Win32::{
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        System::SystemServices::SFGAO_FOLDER,
        UI::Shell::{SHOpenFolderAndSelectItems, SHParseDisplayName},
    };
    let failed = || {
        AppError::new(
            "resource_open_failed",
            "无法打开资源，请检查系统应用和资源地址。",
        )
    };
    let initialized = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
    if initialized < 0 {
        return Err(failed());
    }
    let target = wide(address);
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
    Ok(())
}
