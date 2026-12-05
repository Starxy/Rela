use super::{
    scm,
    security::{directory, service_directory, trusted},
};
use crate::{
    config::store::atomic,
    engine::{Deployment, assets, toml_gen::Profile},
    protocol::{AppError, Result, STORAGE},
};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::Path,
    process::{Command, Stdio},
};
use tempfile::NamedTempFile;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

fn lock(root: &Path) -> Result<fs::File> {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("control.lock"))
        .map_err(|_| AppError::new("service_busy", "另一项服务维护操作正在进行。"))
}
pub fn metadata() -> Result<Option<Deployment>> {
    if !scm::is_current()? {
        return Ok(None);
    }
    let dest = service_directory()?.join("deployed.json");
    match fs::read(dest) {
        Ok(data) => Ok(serde_json::from_slice(&data).ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(STORAGE),
    }
}
pub fn install_args(root: &Path) -> Vec<OsString> {
    let engine = root.join("engine");
    let mut args: Vec<OsString> = [
        "service",
        "--name",
        "RelaEasyTier",
        "install",
        "--display-name",
        "Rela Network",
        "--description",
        "Rela laboratory virtual network engine",
        "--disable-autostart",
        "true",
        "--disable-restart-on-failure",
        "true",
        "--core-path",
    ]
    .map(Into::into)
    .into();
    args.push(engine.join("easytier-core.exe").into());
    args.push("--service-work-dir".into());
    args.push(engine.into());
    args.extend(["--core-args", "--disable-env-parsing", "--config-file"].map(OsString::from));
    args.push(root.join("core.toml").into());
    args.extend(
        [
            "--rpc-portal",
            scm::PIPE_PORTAL,
            "--rpc-portal-whitelist",
            "127.0.0.1/32",
            "--no-listener",
        ]
        .map(OsString::from),
    );
    args
}
pub fn install(profile: &Profile, sid: String) -> Result<()> {
    let root = service_directory()?;
    let engine = root.join("engine");
    let private = root.join("private");
    let config = profile.render()?;
    let meta = Deployment::desired(profile, sid.clone())?;
    let src = assets::bundle()?;
    assets::verify(&src)?;
    scm::state()?; // Reject an unrelated registration before touching the installation.
    directory(&root, true)?;
    let _lock = lock(&root)?;
    directory(&engine, true)?;
    directory(&private, false)?;
    scm::remove()?; // Recheck ownership on the handles used to stop and delete.
    let legacy = root.join("engine-v2");
    if legacy.try_exists().map_err(|_| STORAGE)? {
        check_tree(&legacy)?;
        let _ = fs::remove_dir_all(&legacy);
    }
    let marker = root.join("deployed.json");
    if marker.try_exists().map_err(|_| STORAGE)? {
        fs::remove_file(&marker).map_err(|_| STORAGE)?
    }
    for name in assets::LOCK.files.keys() {
        atomic(&engine.join(name), &assets::verified(name, &src)?)?;
    }
    let mut tmp = NamedTempFile::new_in(private).map_err(|_| STORAGE)?;
    super::security::restrict_file(tmp.path())?;
    tmp.write_all(config.as_bytes())
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| STORAGE)?;
    tmp.persist(root.join("core.toml")).map_err(|_| STORAGE)?;
    let mut cmd = Command::new(engine.join("easytier-cli.exe"));
    cmd.env_clear();
    for var in ["SystemRoot", "PATH", "WINDIR"] {
        if let Some(val) = std::env::var_os(var) {
            cmd.env(var, val);
        }
    }
    let status = cmd
        .args(install_args(&root))
        .current_dir(&engine)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| STORAGE)?;
    if !status.success() || !scm::is_current()? {
        return Err(AppError::new(
            "registration_failed",
            "系统未能注册网络服务。",
        ));
    }
    scm::authorize_service_controller(Some(&sid))?;
    atomic(&marker, &serde_json::to_vec(&meta).map_err(|_| STORAGE)?)?;
    scm::start()
}
fn check_tree(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path).map_err(|_| STORAGE)?;
    if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(STORAGE);
    }
    if m.is_dir() {
        for entry in fs::read_dir(path).map_err(|_| STORAGE)? {
            check_tree(&entry.map_err(|_| STORAGE)?.path())?;
        }
    }
    Ok(())
}
pub fn uninstall() -> Result<()> {
    let root = service_directory()?;
    if !root.try_exists().map_err(|_| STORAGE)? {
        scm::remove()?;
        return remove_work_directory(&root);
    }
    trusted(&root)?;
    let guard = lock(&root)?;
    check_tree(&root)?;
    scm::remove()?;
    remove_work_directory(&root)?;
    drop(guard);
    fs::remove_dir_all(root).map_err(|_| STORAGE)
}

// EasyTier 2.7.1 records --service-work-dir separately from the SCM record.
// Only the value owned by this service and its exact engine directory is ours.
fn remove_work_directory(root: &Path) -> Result<()> {
    use winreg::{
        RegKey,
        enums::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE},
    };
    let registry = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = match registry.open_subkey_with_flags(
        r"SOFTWARE\EasyTier\Service\WorkDir",
        KEY_QUERY_VALUE | KEY_SET_VALUE,
    ) {
        Ok(key) => key,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(STORAGE),
    };
    match key.get_value::<String, _>("RelaEasyTier") {
        Ok(path)
            if ["engine", "engine-v2"]
                .iter()
                .any(|dir| scm::path_argument_matches(&path, &root.join(dir))) =>
        {
            key.delete_value("RelaEasyTier").map_err(|_| STORAGE)
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(STORAGE),
    }
}
