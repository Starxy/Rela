use super::util::{LocalAllocation, descriptor, string_from_wide, wide};
use crate::protocol::{AppError, STORAGE};
use std::{
    ffi::c_void,
    fs,
    mem::size_of,
    os::windows::{
        fs::MetadataExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    Security::{
        DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, SECURITY_ATTRIBUTES,
        SetFileSecurityW,
    },
    Storage::FileSystem::{CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT},
    UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath},
};
pub fn service_directory() -> Result<PathBuf, AppError> {
    known_directory(&FOLDERID_ProgramData)
}

fn known_directory(id: &windows_sys::core::GUID) -> Result<PathBuf, AppError> {
    let mut raw = null_mut();
    if unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut raw) } < 0 {
        return Err(STORAGE);
    }
    let path = unsafe {
        let mut len = 0;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let value = PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(
            raw, len,
        )));
        windows_sys::Win32::System::Com::CoTaskMemFree(raw.cast());
        value.join("Rela")
    };
    Ok(path)
}

pub fn directory(path: &Path, public: bool) -> Result<(), AppError> {
    let sddl = if public {
        "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;BU)"
    } else {
        "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
    };
    let desc = descriptor(sddl)?;
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: desc.0,
        bInheritHandle: 0,
    };
    if unsafe { CreateDirectoryW(wide(path).as_ptr(), &attrs) } == 0
        && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
    {
        return Err(STORAGE);
    }
    trusted(path)?;
    if !path.is_dir() {
        return Err(STORAGE);
    }
    if unsafe {
        SetFileSecurityW(
            wide(path).as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            desc.0,
        )
    } == 0
    {
        return Err(STORAGE);
    }
    Ok(())
}
pub fn restrict_file(path: &Path) -> Result<(), AppError> {
    let desc = descriptor("D:P(A;;FA;;;SY)(A;;FA;;;BA)")?;
    if unsafe {
        SetFileSecurityW(
            wide(path).as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            desc.0,
        )
    } == 0
    {
        return Err(STORAGE);
    }
    Ok(())
}
/// Never promote a pre-created user-writable object into trusted recovery state.
pub fn trusted(path: &Path) -> Result<(), AppError> {
    use windows_sys::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER,
        Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT},
        GetAce, IsWellKnownSid, OWNER_SECURITY_INFORMATION, WinBuiltinAdministratorsSid,
        WinLocalSystemSid,
    };
    let metadata = fs::symlink_metadata(path).map_err(|_| STORAGE)?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(STORAGE);
    }
    let mut owner = null_mut();
    let mut dacl = null_mut();
    let mut raw = null_mut();
    if unsafe {
        GetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut raw,
        )
    } != 0
    {
        return Err(STORAGE);
    }
    let _descriptor = LocalAllocation(raw);
    let administrator = |sid: *mut c_void| {
        !sid.is_null()
            && unsafe {
                IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0
                    || IsWellKnownSid(sid, WinLocalSystemSid) != 0
            }
    };
    if !administrator(owner) || dacl.is_null() {
        return Err(STORAGE);
    }
    // Generic write/all, delete, ACL/owner mutation and file/directory write rights.
    const MUTATION: u32 = 0x500D0156;
    for index in 0..unsafe { (*dacl).AceCount } {
        let mut raw_ace = null_mut();
        if unsafe { GetAce(dacl, u32::from(index), &mut raw_ace) } == 0 {
            return Err(STORAGE);
        }
        let header = unsafe { &*raw_ace.cast::<ACE_HEADER>() };
        if header.AceType == 1 {
            continue;
        } // Access-denied ACE cannot grant mutation.
        if header.AceType != 0 || usize::from(header.AceSize) < size_of::<ACCESS_ALLOWED_ACE>() {
            return Err(STORAGE);
        }
        let ace = unsafe { &*raw_ace.cast::<ACCESS_ALLOWED_ACE>() };
        let sid = (&ace.SidStart as *const u32).cast_mut().cast();
        if ace.Mask & MUTATION != 0 && !administrator(sid) {
            return Err(STORAGE);
        }
    }
    Ok(())
}
pub(super) fn sid_string(sid: *mut c_void) -> Result<String, AppError> {
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut value = null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut value) } == 0 {
        return Err(STORAGE);
    }
    let _allocation = LocalAllocation(value.cast());
    Ok(unsafe { string_from_wide(value) })
}

pub fn file_owner_sid(file: &fs::File) -> Result<String, AppError> {
    use windows_sys::Win32::Security::{
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        OWNER_SECURITY_INFORMATION,
    };
    let mut owner = null_mut();
    let mut raw = null_mut();
    if unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut raw,
        )
    } != 0
    {
        return Err(STORAGE);
    }
    let _guard = LocalAllocation(raw);
    sid_string(owner)
}

pub fn current_user_sid() -> Result<String, AppError> {
    use windows_sys::Win32::{
        Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    let mut raw = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(STORAGE);
    }
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut needed = 0;
    unsafe {
        GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut needed);
    }
    if needed == 0 || needed > 64 * 1024 {
        return Err(STORAGE);
    }
    let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(STORAGE);
    }
    sid_string(unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid })
}
