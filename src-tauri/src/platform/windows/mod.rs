mod dpapi;
#[derive(Default)]
pub struct Windows;
impl super::PlatformOps for Windows {
    fn protect(&self, bytes: &[u8]) -> crate::protocol::Result<Vec<u8>> {
        dpapi::transform(bytes, true)
    }
    fn unprotect(&self, bytes: &[u8]) -> crate::protocol::Result<Vec<u8>> {
        dpapi::transform(bytes, false)
    }
}
