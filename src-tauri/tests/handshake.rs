//! Exercises the shipped binaries and production profile / RPC parser on loopback only.
use base64::{Engine, engine::general_purpose::STANDARD};
use rela::{
    config::store::Secret,
    engine::{
        assets,
        cli_rpc::{Connector, Node, Route, ipv4},
        process::query_at,
        toml_gen::{INSTANCE, Profile, public_key},
    },
};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tempfile::tempdir;
use uuid::Uuid;

fn key() -> String {
    let mut b = [0; 32];
    getrandom::fill(&mut b).unwrap();
    STANDARD.encode(b)
}
struct Core {
    name: String,
    child: Child,
    rejected: Arc<AtomicBool>,
}
impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn start(work: &Path, dir: &Path, name: &str, rpc: &str, body: &str) -> Core {
    let file = work.join(format!("{name}.toml"));
    fs::write(&file, body).unwrap();
    let mut cmd = Command::new(dir.join(assets::CORE));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x08000000);
    if name != "manager" {
        cmd.arg("--no-listener");
    }
    cmd.current_dir(work)
        .args(["--disable-env-parsing", "--config-file"])
        .arg(file)
        .args([
            "--rpc-portal",
            rpc,
            "--rpc-portal-whitelist",
            "127.0.0.1/32",
            "--console-log-level",
            "warn",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("无法启动已校验的 EasyTier Core");
    let rejected = Arc::new(AtomicBool::new(false));
    fn drain(stream: impl std::io::Read + Send + 'static, flag: Arc<AtomicBool>) {
        thread::spawn(move || {
            for line in BufReader::new(stream)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if line.contains("invalid proof") || line.contains("unknown credential") {
                    flag.store(true, Ordering::SeqCst);
                }
            }
        });
    }
    drain(child.stdout.take().unwrap(), rejected.clone());
    drain(child.stderr.take().unwrap(), rejected.clone());
    Core {
        name: name.to_owned(),
        child,
        rejected,
    }
}
fn wait(core: &mut Core, mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        if let Some(code) = core.child.try_wait().unwrap() {
            panic!("隔离节点 {} 提前退出 {code}。", core.name);
        }
        if check() {
            return;
        }
        thread::sleep(Duration::from_millis(160))
    }
    panic!("隔离节点未在时限内完成握手或给出拒绝信号")
}
fn isolate(mut config: toml::Table) -> String {
    for list in ["stun_servers", "stun_servers_v6", "tcp_stun_servers"] {
        config.insert(list.into(), toml::Value::Array(vec![]));
    }
    let flags = config
        .entry("flags")
        .or_insert_with(|| toml::Value::Table(Default::default()))
        .as_table_mut()
        .unwrap();
    for (name, value) in [
        ("no_tun", true),
        ("enable_ipv6", false),
        ("bind_device", false),
        ("disable_upnp", true),
        ("disable_udp_hole_punching", true),
        ("disable_tcp_hole_punching", true),
        ("private_mode", true),
        ("disable_p2p", true),
    ] {
        flags.insert(name.into(), value.into());
    }
    toml::to_string(&config).unwrap()
}
fn issued_key(value: &Value) -> Option<&str> {
    match value {
        Value::Object(map) => map
            .get("credential_secret")
            .and_then(Value::as_str)
            .or_else(|| map.values().find_map(issued_key)),
        Value::Array(list) => list.iter().find_map(issued_key),
        _ => None,
    }
}

#[cfg(windows)]
#[test]
fn dynamic_rpc_skips_a_standalone_easytier_and_reselects_on_restart() {
    use std::net::Ipv4Addr;
    let dir = assets::bundle().unwrap();
    let standalone_dir = std::env::var_os("RELA_TEST_STANDALONE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.clone());
    let temp = tempdir().unwrap();
    let config = |id: Uuid| {
        isolate(toml::from_str(&format!(
        "instance_name = 'rela'\ninstance_id = '{id}'\nlisteners = []\n[network_identity]\nnetwork_name = '{id}'\nnetwork_secret = '{id}'"
    )).unwrap())
    };
    // Reserve three consecutive loopback ports without depending on a developer's services.
    let (base, first, second, third) = (35888..=u16::MAX - 2)
        .find_map(|port| {
            let bind = |p| TcpListener::bind((Ipv4Addr::LOCALHOST, p)).ok();
            Some((port, bind(port)?, bind(port + 1)?, bind(port + 2)?))
        })
        .unwrap();
    let portal = |port: u16| format!("127.0.0.1:{port}");
    let auto = format!("{}+", portal(base));
    let foreign_id = Uuid::new_v4();
    let rela_id = Uuid::parse_str(INSTANCE).unwrap();
    let node = |port, id: Uuid| {
        query_at::<Node>(&dir, &portal(port), "rela", &["node"])
            .is_ok_and(|n| n.inst_id == id.to_string())
    };
    drop(first);
    let mut standalone = start(
        temp.path(),
        &standalone_dir,
        "standalone",
        &portal(base),
        &config(foreign_id),
    );
    wait(&mut standalone, || node(base, foreign_id));
    drop(third);
    let record = temp.path().join("client.rpc");
    let run_rela = |expected_port| {
        let mut client = start(temp.path(), &dir, "client", &auto, &config(rela_id));
        let expected = format!("{} {expected_port}", client.child.id());
        wait(&mut client, || {
            fs::read_to_string(&record).is_ok_and(|s| s.trim_end() == expected)
                && node(expected_port, rela_id)
        });
        drop(client);
        assert!(!record.exists());
    };
    run_rela(base + 2);
    assert!(node(base, foreign_id));
    drop(second);
    run_rela(base + 1);
    assert!(node(base, foreign_id));
    drop(standalone);
    run_rela(base);
}

#[cfg(windows)]
#[test]
fn named_pipe_rpc_redacts_config_and_rejects_mutations() {
    use rela::engine::process::query_pipe;
    let dir = assets::bundle().unwrap();
    assets::verify(&dir).unwrap();
    let temp = tempdir().unwrap();
    let secret = key();
    let profile = Profile {
        network: format!("rela-pipe-{}", Uuid::new_v4()),
        peers: vec!["tcp://127.0.0.1:65530".into()],
        device_name: "pipe-client".into(),
        private_mode: true,
        disable_p2p: true,
        key: Secret::parse(&secret).unwrap(),
    };
    let mut config: toml::Table = toml::from_str(&profile.render().unwrap()).unwrap();
    config.insert("dhcp".into(), false.into());
    config.insert("ipv4".into(), "10.250.0.9".into());
    let mut client = start(
        temp.path(),
        &dir,
        "pipeclient",
        "pipe://rela",
        &isolate(config),
    );
    let pid = client.child.id();
    let record = temp.path().join("pipeclient.rpc");
    let mut pipe = String::new();
    wait(&mut client, || {
        let Ok(content) = fs::read_to_string(&record) else {
            return false;
        };
        let Some((p, name)) = content.trim_end().split_once(' ') else {
            return false;
        };
        if p.parse::<u32>() != Ok(pid) || !name.starts_with(r"\\.\pipe\Starxy.Rela.") {
            return false;
        }
        pipe = name.to_owned();
        query_pipe::<Node>(&dir, &pipe, pid, "rela", &["node"]).is_ok_and(|n| n.inst_id == INSTANCE)
    });
    // node_info.config must be redacted and never expose local_private_key.
    let raw_node: Value = query_pipe(&dir, &pipe, pid, "rela", &["node"]).unwrap();
    assert_eq!(raw_node["inst_id"].as_str(), Some(INSTANCE));
    assert!(
        raw_node
            .get("config")
            .and_then(Value::as_str)
            .unwrap_or("")
            .is_empty(),
        "node.config must be redacted on pipe://rela"
    );
    assert!(!raw_node.to_string().contains(&secret));
    // Read-only queries succeed.
    let connectors: Vec<Connector> = query_pipe(&dir, &pipe, pid, "rela", &["connector"]).unwrap();
    assert!(!connectors.is_empty());
    let routes: Vec<Route> = query_pipe(&dir, &pipe, pid, "rela", &["route"]).unwrap();
    assert!(routes.iter().any(|r| r.path_len == 0));
    // Mutable RPC must be rejected on ReadOnlyApiRpcServer.
    assert!(
        query_pipe::<Value>(
            &dir,
            &pipe,
            pid,
            "rela",
            &["credential", "generate", "--ttl", "120"]
        )
        .is_err()
    );
    // Mismatched server PID must be rejected by GetNamedPipeServerProcessId check.
    assert!(query_pipe::<Node>(&dir, &pipe, pid.wrapping_add(1), "rela", &["node"]).is_err());
}

#[test]
fn issued_toml_credential_connects_and_unissued_credential_is_rejected() {
    // Suppress loader dialogs in this test process tree (no system-wide setting).
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x8003);
    }
    #[cfg(unix)]
    if let Some(dir) = std::env::var_os("RELA_TEST_INSTALLED_RESOURCES") {
        assets::set_resources(dir.into());
    }
    let dir = assets::bundle().unwrap();
    assets::verify(&dir).unwrap();
    let temp = tempdir().unwrap();
    let sockets: Vec<_> = (0..4)
        .map(|_| TcpListener::bind("127.0.0.1:0").unwrap())
        .collect();
    let ports: Vec<_> = sockets
        .iter()
        .map(|s| s.local_addr().unwrap().to_string())
        .collect();
    drop(sockets);
    let network = format!("rela-test-{}", Uuid::new_v4());
    let private = key();
    let mut manager: toml::Table = toml::from_str(&format!(
        r#"
        instance_name = 'manager'
        instance_id = '{}'
        dhcp = false
        ipv4 = '10.250.0.1'
        listeners = ['tcp://{}']
        [network_identity]
        network_name = '{network}'
        network_secret = '{}'
        [secure_mode]
        enabled = true
        local_private_key = '{private}'
        local_public_key = '{}'
        "#,
        Uuid::new_v4(),
        ports[0],
        key(),
        public_key(&private).unwrap()
    ))
    .unwrap();
    manager.insert(
        "credential_file".into(),
        temp.path().join("issued.json").to_str().unwrap().into(),
    );
    let mut server = start(temp.path(), &dir, "manager", &ports[1], &isolate(manager));
    wait(&mut server, || {
        query_at::<Node>(&dir, &ports[1], "manager", &["node"]).is_ok()
    });
    let issued: Value = query_at(
        &dir,
        &ports[1],
        "manager",
        &["credential", "generate", "--ttl", "120"],
    )
    .unwrap();
    for (attempt, credential) in [
        issued_key(&issued)
            .expect("管理节点应签发临时凭据")
            .to_owned(),
        key(),
    ]
    .into_iter()
    .enumerate()
    {
        let profile = Profile {
            network: network.clone(),
            peers: vec![format!("tcp://{}", ports[0])],
            device_name: "isolated-client".into(),
            private_mode: true,
            disable_p2p: true,
            key: Secret::parse(&credential).unwrap(),
        };
        #[cfg(unix)]
        if attempt == 0 && std::env::var_os("RELA_TEST_INSTALLED_SERVICE").is_some() {
            check_installed_service(&mut server, &profile);
        }
        let mut config: toml::Table = toml::from_str(&profile.render().unwrap()).unwrap();
        config.insert("dhcp".into(), false.into());
        config.insert("ipv4".into(), "10.250.0.2".into());
        let rpc = &ports[attempt + 2];
        let mut client = start(temp.path(), &dir, "client", rpc, &isolate(config));
        let connected = || {
            query_at::<Vec<Connector>>(&dir, rpc, "rela", &["connector"])
                .is_ok_and(|rows| rows.iter().any(Connector::connected))
        };
        if attempt == 0 {
            wait(&mut client, connected);
            let node = query_at::<Node>(&dir, rpc, "rela", &["node"]).unwrap();
            assert_eq!(node.inst_id, INSTANCE);
            assert_eq!(ipv4(&node.ipv4_addr), Some([10, 250, 0, 2].into()));
            wait(&mut client, || {
                query_at::<Vec<Route>>(&dir, rpc, "rela", &["route"]).is_ok_and(|rows| {
                    rows.iter().any(|r| r.path_len == 0)
                        && rows.iter().any(|r| {
                            r.path_len == 1 && ipv4(&r.ipv4) == Some([10, 250, 0, 1].into())
                        })
                })
            });
        } else {
            let rejected = client.rejected.clone();
            wait(&mut client, || {
                rejected.load(Ordering::SeqCst) || server.rejected.load(Ordering::SeqCst)
            });
            assert!(!connected());
        }
    }
}

#[cfg(unix)]
fn check_installed_service(manager: &mut Core, profile: &Profile) {
    use rela::{
        engine::{ServiceState, activate, cli_rpc::Stage, observe},
        platform::{Native, PlatformOps},
    };
    let platform = Native;
    assert_eq!(platform.service_state().unwrap(), ServiceState::Stopped);
    // CI has already enrolled this account through the installed privileged helper.
    // Exercise both manual deployment and the saved profile's unattended reconnect.
    for interactive in [true, false] {
        activate(&platform, profile, interactive, |_| (), || true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            let o = observe::read(&platform, None).unwrap();
            if o.connection.stage == Stage::Connected && o.tun && o.matches && o.connected_peers > 0
            {
                break;
            }
            assert!(manager.child.try_wait().unwrap().is_none());
            assert!(
                Instant::now() < deadline,
                "installed service {:?}, stage {:?}, RPC {}, instance {}, peers {}, IPv4 {:?}, tunnel {}",
                o.service,
                o.connection.stage,
                o.rpc,
                o.matches,
                o.connected_peers,
                o.ip,
                o.tun
            );
            thread::sleep(Duration::from_millis(250));
        }
        assert!(
            std::net::TcpStream::connect(rela::engine::toml_gen::PORTAL).is_err(),
            "the installed network service must use its private Unix socket"
        );
        platform.stop_service().unwrap();
        assert_eq!(platform.service_state().unwrap(), ServiceState::Stopped);
    }
}
