use crate::protocol::{AppError, STORAGE};
use std::{
    ffi::{OsStr, c_void},
    os::windows::ffi::OsStrExt,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
};
pub(super) fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
pub(super) struct LocalAllocation(pub *mut c_void);
impl Drop for LocalAllocation {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}
pub(super) fn descriptor(sddl: &str) -> Result<LocalAllocation, AppError> {
    let mut raw = null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(sddl).as_ptr(),
            1,
            &mut raw,
            null_mut(),
        )
    } == 0
    {
        return Err(STORAGE);
    }
    Ok(LocalAllocation(raw))
}

pub(super) unsafe fn string_from_wide(raw: *const u16) -> String {
    if raw.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0;
        while *raw.add(len) != 0 {
            len += 1
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(raw, len))
    }
}
