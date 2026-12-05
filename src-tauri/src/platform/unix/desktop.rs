use crate::{
    config::{
        schema::{Kind, Resource},
        validate,
    },
    platform::os,
    protocol::{AppError, INVALID, Result, STORAGE},
};
use std::{
    fs,
    net::Ipv4Addr,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::Url;
use zeroize::Zeroizing;

fn login_file() -> Result<PathBuf> {
    os::login_file().ok_or(STORAGE)
}
pub fn autostart() -> Result<bool> {
    login_file()?.try_exists().map_err(|_| STORAGE)
}
pub fn set_autostart(enabled: bool) -> Result<()> {
    let file = login_file()?;
    if enabled {
        crate::config::store::atomic(&file, os::LOGIN.as_bytes())
    } else {
        match fs::remove_file(file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(STORAGE),
        }
    }
}

const CLIP: AppError = AppError::new(
    "clipboard_unavailable",
    "无法访问系统剪贴板，请检查桌面会话。",
);
const OPEN: AppError = AppError::new("resource_open_failed", "无法打开资源，请检查默认应用。");

pub fn clipboard_read() -> Result<String> {
    let (cmd, args) = os::clipboard(false);
    tauri::async_runtime::block_on(async {
        let mut child = tokio::process::Command::new(cmd)
            .args(args)
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| CLIP)?;
        let result = tokio::time::timeout(Duration::from_secs(3), async {
            let mut bytes = Zeroizing::new(Vec::new());
            child
                .stdout
                .take()
                .ok_or(CLIP)?
                .take(65537)
                .read_to_end(&mut bytes)
                .await
                .map_err(|_| CLIP)?;
            if bytes.len() > 65536 || !child.wait().await.map_err(|_| CLIP)?.success() {
                return Err(CLIP);
            }
            String::from_utf8(bytes.to_vec()).map_err(|_| CLIP)
        })
        .await
        .unwrap_or(Err(CLIP));
        if result.is_err() {
            let _ = child.kill().await;
        }
        result
    })
}
pub fn clipboard_write(text: &str) -> Result<()> {
    let (cmd, args) = os::clipboard(true);
    tauri::async_runtime::block_on(async {
        let mut child = tokio::process::Command::new(cmd)
            .args(args)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| CLIP)?;
        let result = tokio::time::timeout(Duration::from_secs(3), async {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes()).await.map_err(|_| CLIP)?;
                stdin.shutdown().await.map_err(|_| CLIP)?;
            } else {
                return Err(CLIP);
            }
            child
                .wait()
                .await
                .map_err(|_| CLIP)?
                .success()
                .then_some(())
                .ok_or(CLIP)
        })
        .await
        .unwrap_or(Err(CLIP));
        if result.is_err() {
            let _ = child.kill().await;
        }
        result
    })
}
fn launch(cmd: &str, args: &[&str]) -> Result<()> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| OPEN)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait().map_err(|_| OPEN)? {
            Some(status) => return status.success().then_some(()).ok_or(OPEN),
            None if Instant::now() >= deadline => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}
pub fn open_web(address: &str) -> Result<()> {
    let url = validate::web(address).ok_or(INVALID)?;
    launch(os::OPENER, &[url.as_str()])
}
fn resource_url(scheme: &str, host: &str) -> Result<Url> {
    let mut url = Url::parse(&format!("{scheme}://localhost")).map_err(|_| INVALID)?;
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        url.set_ip_host(ip).map_err(|_| INVALID)?;
    } else {
        url.set_host(Some(host)).map_err(|_| INVALID)?;
    }
    Ok(url)
}
pub fn open_resource(r: &Resource) -> Result<()> {
    if !r.validate() {
        return Err(INVALID);
    }
    match r.kind {
        Kind::Web => open_web(&r.address),
        Kind::Nas => {
            let host = validate::unc(&r.address).ok_or(INVALID)?;
            let mut url = resource_url("smb", host)?;
            url.path_segments_mut()
                .map_err(|_| INVALID)?
                .clear()
                .extend(r.address[2..].split('\\').skip(1))
                .push("");
            #[cfg(target_os = "macos")]
            {
                launch(os::OPENER, &["-a", "Finder", url.as_str()])
            }
            #[cfg(target_os = "linux")]
            {
                let folders = serde_json::to_string(&[url.as_str()]).map_err(|_| INVALID)?;
                launch(
                    "/usr/bin/gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        "org.freedesktop.FileManager1",
                        "--object-path",
                        "/org/freedesktop/FileManager1",
                        "--method",
                        "org.freedesktop.FileManager1.ShowFolders",
                        &folders,
                        "",
                    ],
                )
            }
        }
        Kind::Ssh => Err(INVALID),
    }
}
pub fn tun(ip: Ipv4Addr) -> bool {
    if_addrs::get_if_addrs()
        .is_ok_and(|list| list.iter().any(|i| os::tun_name(&i.name) && i.ip() == ip))
}
pub fn ping(ip: Ipv4Addr) -> Option<u32> {
    let result = Command::new(os::PING)
        .args(os::PING_ARGS)
        .arg(ip.to_string())
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    let output = std::str::from_utf8(&result.stdout).ok()?;
    let (_, sample) = output
        .split_once("time=")
        .or_else(|| output.split_once("time<"))?;
    let ms: f64 = sample.split_whitespace().next()?.parse().ok()?;
    Some(ms.round().max(1.0) as u32)
}
