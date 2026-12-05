use super::{AUTH, SERVICE, broker, os, parse_uid};
use crate::{
    config::store::atomic,
    engine::cli_rpc::CONFLICT,
    protocol::{Result, STORAGE},
};
use std::{
    ffi::OsString,
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

pub(super) fn remove_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(STORAGE),
    }
}
fn root_dir() -> Result<&'static Path> {
    let root = Path::new(os::ROOT);
    let m = fs::symlink_metadata(root).map_err(|_| STORAGE)?;
    if !m.is_dir() || m.uid() != 0 || m.mode() & 0o022 != 0 {
        return Err(CONFLICT);
    }
    Ok(root)
}
fn owner() -> Result<u32> {
    let id = fs::read_to_string(root_dir()?.join("owner")).map_err(|_| SERVICE)?;
    parse_uid(&OsString::from(id))
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum UnitState {
    Absent,
    Current,
    Outdated,
}

fn registered() -> Result<UnitState> {
    let path = Path::new(os::UNIT_PATH);
    match fs::symlink_metadata(path) {
        Ok(m) => {
            if !m.is_file() || m.uid() != 0 || m.mode() & 0o022 != 0 || m.len() > 8192 {
                return Err(CONFLICT);
            }
            let bytes = fs::read(path).map_err(|_| STORAGE)?;
            if bytes == os::UNIT.as_bytes() {
                Ok(UnitState::Current)
            } else if os::is_rela_unit(&bytes) {
                Ok(UnitState::Outdated)
            } else {
                Err(CONFLICT)
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(UnitState::Absent),
        Err(_) => Err(STORAGE),
    }
}

fn write_unit() -> Result<()> {
    let unit = Path::new(os::UNIT_PATH);
    atomic(unit, os::UNIT.as_bytes())?;
    fs::set_permissions(unit, fs::Permissions::from_mode(0o644)).map_err(|_| STORAGE)
}

fn maintain(mode: &str, user: Option<u32>) -> Result<()> {
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o600)
        .open("/var/run/com.starxy.rela.network.lock")
        .map_err(|_| STORAGE)?;
    lock.lock().map_err(|_| SERVICE)?;
    let unit_state = registered()?;
    let registered = unit_state != UnitState::Absent;
    if !registered
        && mode != "--network-install"
        && !Path::new(os::ROOT).try_exists().map_err(|_| STORAGE)?
    {
        return Ok(());
    }
    os::check_unit(registered)?;
    let root = Path::new(os::ROOT);
    match mode {
        "--network-install" => {
            let id = user.ok_or(AUTH)?;
            if !root.try_exists().map_err(|_| STORAGE)? {
                fs::DirBuilder::new()
                    .mode(0o711)
                    .create(root)
                    .map_err(|_| STORAGE)?;
                fs::set_permissions(root, fs::Permissions::from_mode(0o711))
                    .map_err(|_| STORAGE)?;
            }
            let root = root_dir()?;
            if root.join("owner").try_exists().map_err(|_| STORAGE)? && owner()? != id {
                return Err(CONFLICT);
            }
            atomic(&root.join("owner"), id.to_string().as_bytes())?;
            if unit_state != UnitState::Current {
                write_unit()?;
            }
            os::activate()
        }
        "--network-refresh" => {
            if registered {
                root_dir()?;
                if unit_state == UnitState::Outdated {
                    write_unit()?;
                }
                os::activate()?;
            }
            Ok(())
        }
        "--network-remove" => {
            if root.try_exists().map_err(|_| STORAGE)? {
                root_dir()?;
            }
            if registered {
                os::deactivate()?;
                remove_file(Path::new(os::UNIT_PATH))?;
                os::reload()?;
            }
            if root.try_exists().map_err(|_| STORAGE)? {
                let root = root_dir()?;
                for entry in fs::read_dir(root).map_err(|_| STORAGE)? {
                    let path = entry.map_err(|_| STORAGE)?.path();
                    let meta = fs::symlink_metadata(&path).map_err(|_| STORAGE)?;
                    if meta.is_dir() {
                        return Err(STORAGE);
                    }
                    remove_file(&path)?;
                }
                fs::remove_dir(root).map_err(|_| STORAGE)?;
            }
            Ok(())
        }
        _ => Err(SERVICE),
    }
}
pub fn helper_entry(args: &[OsString]) -> Option<Result<()>> {
    let mode = args.first()?.to_str()?;
    if !matches!(
        mode,
        "--network-install" | "--network-remove" | "--network-refresh" | "--network-broker"
    ) {
        return None;
    }
    Some(if unsafe { libc::geteuid() } != 0 {
        Err(AUTH)
    } else {
        match (mode, args) {
            ("--network-broker", [_]) => owner().and_then(broker::serve),
            ("--network-install", [_, id]) => parse_uid(id).and_then(|id| maintain(mode, Some(id))),
            ("--network-remove" | "--network-refresh", [_]) => maintain(mode, None),
            _ => Err(AUTH),
        }
    })
}
