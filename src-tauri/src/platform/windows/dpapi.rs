use crate::protocol::{Result, STORAGE, UNREADABLE};
use std::{ptr, slice};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};
use zeroize::Zeroize;

pub fn transform(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    crypt(bytes, encrypt, CRYPTPROTECT_UI_FORBIDDEN)
}
pub fn seal_request(bytes: &[u8]) -> Result<Vec<u8>> {
    crypt(
        bytes,
        true,
        CRYPTPROTECT_UI_FORBIDDEN
            | windows_sys::Win32::Security::Cryptography::CRYPTPROTECT_LOCAL_MACHINE,
    )
}
fn crypt(bytes: &[u8], encrypt: bool, flags: u32) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().map_err(|_| STORAGE)?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    // DPAPI borrows input for this call and returns a LocalAlloc buffer.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(if encrypt { STORAGE } else { UNREADABLE });
        }
        let allocated = slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = allocated.to_vec();
        allocated.zeroize();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
