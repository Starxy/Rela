use crate::{
    config::{
        schema::{Kind, Resource},
        validate,
    },
    platform::PlatformOps,
    protocol::{AppError, INVALID, Result},
    state::{Backend, publish},
};
use std::{collections::BTreeMap, time::Duration};
use tauri::{AppHandle, Manager};
use tokio::{net::TcpStream, task::JoinSet, time::timeout};
pub const OFFLINE: AppError = AppError::new("not_connected", "请先连接实验室网络。");
pub fn target(r: &Resource) -> Result<(String, u16)> {
    if !r.validate() {
        return Err(INVALID);
    }
    match r.kind {
        Kind::Ssh => Ok((r.address.clone(), r.port.ok_or(INVALID)?)),
        Kind::Web => {
            let u = validate::web(&r.address).ok_or(INVALID)?;
            Ok((
                u.host_str().ok_or(INVALID)?.trim_matches(['[', ']']).into(),
                u.port_or_known_default().ok_or(INVALID)?,
            ))
        }
        Kind::Nas => Ok((
            validate::unc(&r.address).ok_or(INVALID)?.into(),
            r.port.unwrap_or(445),
        )),
    }
}
pub async fn probe(items: Vec<Resource>) -> BTreeMap<String, bool> {
    let mut jobs = JoinSet::new();
    let mut results = BTreeMap::new();
    let mut iter = items.into_iter();
    loop {
        while jobs.len() < 16 {
            let Some(r) = iter.next() else { break };
            jobs.spawn(async move {
                let ok = if let Ok((host, port)) = target(&r) {
                    timeout(
                        Duration::from_millis(1200),
                        TcpStream::connect((host.as_str(), port)),
                    )
                    .await
                    .is_ok_and(|r| r.is_ok())
                } else {
                    false
                };
                (r.id, ok)
            });
        }
        match jobs.join_next().await {
            Some(Ok((id, ok))) => {
                results.insert(id, ok);
            }
            Some(Err(_)) => (),
            None => break,
        }
    }
    results
}
pub async fn refresh(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let _guard = state.probe_lock.lock().await;
    let (key, items) = {
        let mut d = state.lock();
        if !d.snapshot.resources_ready {
            return Err(OFFLINE);
        }
        d.snapshot.probing = true;
        publish(app, &mut d);
        (d.probe_epoch, d.snapshot.effective.resources.clone())
    };
    let results = probe(items).await;
    let mut d = state.lock();
    if d.probe_epoch == key && d.snapshot.resources_ready {
        d.snapshot.availability = results;
    }
    d.snapshot.probing = false;
    publish(app, &mut d);
    Ok(())
}
pub fn open(app: &AppHandle, id: &str) -> Result<()> {
    let state = app.state::<Backend>();
    let data = state.lock();
    let connected = data.snapshot.resources_ready;
    let r = data
        .snapshot
        .effective
        .resources
        .iter()
        .find(|r| r.id == id)
        .ok_or(INVALID)?
        .clone();
    drop(data);
    activate(&r, connected, state.store.platform.as_ref())
}

fn activate(r: &Resource, connected: bool, platform: &dyn PlatformOps) -> Result<()> {
    if r.kind == Kind::Ssh {
        let (host, port) = target(r)?;
        let mut lines = vec![format!("{} · SSH", r.name)];
        if !r.description.is_empty() {
            lines.push(r.description.clone());
        }
        lines.extend([
            format!("主机：{host}"),
            format!("端口：{port}"),
            format!("将 USERNAME 替换为你在 {} 上的 SSH 用户名。", r.name),
            format!("ssh -p {port} USERNAME@{host}"),
        ]);
        return platform.clipboard_write(&lines.join("\n"));
    }
    if !connected {
        return Err(OFFLINE);
    }
    platform.open_resource(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Clipboard(Mutex<String>);
    impl PlatformOps for Clipboard {
        fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn clipboard_write(&self, text: &str) -> Result<()> {
            *self.0.lock().unwrap() = text.to_owned();
            Ok(())
        }
    }

    #[test]
    fn ssh_activation_copies_the_selected_endpoint_and_account_even_offline() {
        let clipboard = Clipboard::default();
        let mut h800 = Resource {
            id: "h800".into(),
            name: "H800".into(),
            description: "经 Spark 转发。".into(),
            kind: Kind::Ssh,
            address: "192.168.200.10".into(),
            port: Some(42022),
        };
        activate(&h800, false, &clipboard).unwrap();
        assert_eq!(
            *clipboard.0.lock().unwrap(),
            "H800 · SSH\n经 Spark 转发。\n主机：192.168.200.10\n端口：42022\n将 USERNAME 替换为你在 H800 上的 SSH 用户名。\nssh -p 42022 USERNAME@192.168.200.10"
        );
        h800.address = "::1".into();
        h800.port = Some(22);
        activate(&h800, true, &clipboard).unwrap();
        assert!(
            clipboard
                .0
                .lock()
                .unwrap()
                .ends_with("ssh -p 22 USERNAME@::1")
        );
    }
}
