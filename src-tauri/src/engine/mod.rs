pub mod assets;
pub mod cli_rpc;
pub mod observe;
pub mod process;
pub mod reachability;
pub mod toml_gen;
pub mod worker;
use crate::{
    platform::PlatformOps,
    protocol::{AppError, Result},
};
use serde::{Deserialize, Serialize};
use toml_gen::Profile;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    NotInstalled,
    Stopped,
    Starting,
    Running,
    Stopping,
}
pub fn quit_session(p: &dyn PlatformOps, exit: impl FnOnce()) -> Result<()> {
    match p.stop_service() {
        Ok(()) => (),
        // The SCM check refused to touch another program's same-name service.
        Err(error) if error == cli_rpc::CONFLICT => (),
        Err(error) => return Err(error),
    }
    exit();
    Ok(())
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub engine_version: String,
    pub engine_sha256: String,
    pub config_sha256: String,
    pub authorized_user_sid: String,
}
impl Deployment {
    pub fn desired(profile: &Profile, sid: String) -> Result<Self> {
        Ok(Self {
            engine_version: assets::LOCK.version.clone(),
            engine_sha256: assets::hash(env!("RELA_ENGINE_MANIFEST").as_bytes()),
            config_sha256: assets::hash(profile.render()?.as_bytes()),
            authorized_user_sid: sid,
        })
    }
}
pub fn activate(
    p: &dyn PlatformOps,
    profile: &Profile,
    interactive: bool,
    mut phase: impl FnMut(cli_rpc::Stage),
    current: impl Fn() -> bool,
) -> Result<()> {
    let expected = Deployment::desired(profile, p.user_sid()?)?;
    let state = p.service_state()?;
    if state == ServiceState::NotInstalled || p.deployed()?.as_ref() != Some(&expected) {
        if !interactive {
            return Err(AppError::new(
                "permission_required",
                "请打开 Rela，点击连接以授权更新网络服务。",
            ));
        }
        if !current() {
            return Ok(());
        }
        phase(cli_rpc::Stage::Deploying);
        p.deploy(profile)?;
    }
    if current() {
        phase(cli_rpc::Stage::Starting);
        p.start_service()?
    }
    Ok(())
}
