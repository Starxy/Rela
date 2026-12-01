use crate::{
    config::{
        schema::{Kind, Resource},
        validate,
    },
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
    if !data.snapshot.resources_ready {
        return Err(OFFLINE);
    }
    let r = data
        .snapshot
        .effective
        .resources
        .iter()
        .find(|r| r.id == id)
        .ok_or(INVALID)?
        .clone();
    drop(data);
    state.store.platform.open_resource(&r)
}
