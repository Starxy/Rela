use super::scm::{AUTO_PORTAL, PIPE_PORTAL, Registration, registration, service_control_sddl};
use super::util::descriptor;
use std::{path::Path, ptr::null_mut};
use windows_sys::Win32::System::Services::SERVICE_CHANGE_CONFIG;
#[test]
fn service_controller_permissions_grant_only_start_stop_and_queries_to_the_approved_user() {
    use windows_sys::Win32::Security::{ACCESS_ALLOWED_ACE, GetAce, GetSecurityDescriptorDacl};
    let user = "S-1-5-21-1-2-3-1001";
    for controller in [None, Some(user)] {
        let desc = descriptor(&service_control_sddl(controller).unwrap()).unwrap();
        let mut present = 0;
        let mut defaulted = 0;
        let mut dacl = null_mut();
        assert_ne!(
            unsafe { GetSecurityDescriptorDacl(desc.0, &mut present, &mut dacl, &mut defaulted) },
            0
        );
        assert_ne!(present, 0);
        let mut approved = None;
        for index in 0..unsafe { (*dacl).AceCount } {
            let mut raw = null_mut();
            assert_ne!(unsafe { GetAce(dacl, index.into(), &mut raw) }, 0);
            let ace = unsafe { &*raw.cast::<ACCESS_ALLOWED_ACE>() };
            let sid = super::security::sid_string((&ace.SidStart as *const u32).cast_mut().cast())
                .unwrap();
            if sid == user {
                approved = Some(ace.Mask);
            }
            if sid == "S-1-5-11" {
                assert_eq!(ace.Mask, 0x20005);
            }
        }
        assert_eq!(approved, controller.map(|_| 0x20035));
        if let Some(mask) = approved {
            assert_eq!(
                mask & (SERVICE_CHANGE_CONFIG | 0x00010000 | 0x00040000 | 0x00080000),
                0
            );
        }
    }
    assert!(service_control_sddl(Some("S-1-5-21-1)(A;;GA;;;WD)")).is_err());
}

#[test]
fn ownership_checks_the_full_service_image_and_arguments() {
    let root = Path::new(r"C:\ProgramData\Rela");
    let args = r#""C:\ProgramData\Rela\engine\easytier-core.exe" --disable-env-parsing --config-file "C:\ProgramData\Rela\core.toml" --rpc-portal 127.0.0.1:35888 --rpc-portal-whitelist 127.0.0.1/32 --no-listener"#;
    let current = args.replace("127.0.0.1:35888", PIPE_PORTAL);
    let legacy_auto = args.replace("127.0.0.1:35888", AUTO_PORTAL);
    let legacy = args.replace(
        r"C:\ProgramData\Rela\engine\",
        r"\\?\C:\ProgramData\Rela\engine-v2\",
    );
    assert_eq!(registration(args, root), Some(Registration::Legacy));
    assert_eq!(registration(&legacy, root), Some(Registration::Legacy));
    assert_eq!(registration(&legacy_auto, root), Some(Registration::Legacy));
    assert_eq!(registration(&current, root), Some(Registration::Current));
    for changed in [
        args.replace(r"\engine\", r"\unrelated\"),
        args.replace(r"C:\ProgramData\Rela\engine", r"C:\Program Files\EasyTier"),
        current.replace(r"\engine\", r"\engine-v2\"),
        legacy_auto.replace(r"\engine\", r"\engine-v2\"),
        legacy.replace("core.toml", "official.toml"),
        args.replace("127.0.0.1/32", "0.0.0.0/0"),
        args.replace("35888", "35889"),
        args.replace("core.toml", "other.toml"),
        format!("{args} --extra"),
    ] {
        assert_eq!(registration(&changed, root), None);
    }
}

#[test]
fn rpc_record_requires_a_matching_service_pid_and_rela_pipe_prefix() {
    use super::net::{PIPE_PREFIX, published_pipe};
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("core.rpc");
    let pid = std::process::id();
    let pipe = format!("{PIPE_PREFIX}{pid}.0123456789abcdef");
    assert_eq!(published_pipe(&file, pid).unwrap(), None);
    fs::write(&file, format!("{pid} {pipe}\n")).unwrap();
    assert_eq!(published_pipe(&file, pid).unwrap(), Some(pipe.clone()));
    assert_eq!(published_pipe(&file, 0).unwrap(), None);
    assert_eq!(published_pipe(&file, pid + 1).unwrap(), None);
    for invalid in [
        format!("{pid} \\\\.\\pipe\\other.{pid}\n"),
        format!("{pid} {PIPE_PREFIX}\n"),
        format!("{pid} {PIPE_PREFIX}{pid}\\evil\n"),
        format!("{pid} {PIPE_PREFIX}{pid}/evil\n"),
    ] {
        fs::write(&file, invalid).unwrap();
        assert_eq!(published_pipe(&file, pid).unwrap(), None);
    }
}
