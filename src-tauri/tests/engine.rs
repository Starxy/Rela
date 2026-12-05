use base64::{Engine, engine::general_purpose::STANDARD};
use rela::{
    config::{Settings, merge, store::Secret},
    engine::{cli_rpc::*, toml_gen::*, *},
    platform::PlatformOps,
    protocol::{Result, STORAGE},
};
use std::sync::Mutex;
fn profile() -> Profile {
    let s = Settings::default();
    Profile::new(
        &s,
        &merge(&s, None),
        Secret::parse(&STANDARD.encode([1u8; 32])).unwrap(),
    )
}
#[test]
fn credential_profile_uses_rfc7748_public_key_and_no_shared_password() {
    let bytes = |s: &str| {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect::<Vec<_>>()
    };
    let secret = STANDARD.encode(bytes(
        "77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a",
    ));
    assert_eq!(
        public_key(&secret).unwrap(),
        STANDARD.encode(bytes(
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"
        ))
    );
    let p = profile();
    let text = p.render().unwrap();
    let value: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(value["instance_id"].as_str(), Some(INSTANCE));
    assert!(!text.contains("network_secret"));
    assert_eq!(
        value["flags"].get("dev_name").and_then(toml::Value::as_str),
        (!cfg!(target_os = "macos")).then_some("Rela")
    );
    let mut loopback = p;
    loopback.peers = vec!["tcp://127.0.0.1:11010".into()];
    let loopback_table: toml::Table = toml::from_str(&loopback.render().unwrap()).unwrap();
    assert_eq!(
        loopback_table["flags"]
            .get("bind_device")
            .and_then(toml::Value::as_bool),
        Some(false)
    );
}
#[test]
fn connected_requires_every_signal_and_never_exposes_the_node_config() {
    let mut node: Node = serde_json::from_value(
        serde_json::json!({"inst_id":INSTANCE,"config":"private key sentinel"}),
    )
    .unwrap();
    let rows:Vec<Connector>=serde_json::from_str(r#"[{"url":{"url":"tcp://localhost:1"}},{"url":{"url":"a"},"status":"CONNECTED"},{"url":{"url":"b"},"status":0},{"url":{"url":"c"},"status":null},{"url":{"url":"d"},"status":"UNKNOWN"},{"url":{"url":""}}]"#).unwrap();
    assert_eq!(rows.iter().filter(|r| r.connected()).count(), 3);
    assert_eq!(stage(false, Some(&node), &rows, true).unwrap(), Stage::Idle);
    assert_eq!(
        stage(true, Some(&node), &rows[3..], true).unwrap(),
        Stage::ConnectingPeer
    );
    assert_eq!(
        stage(true, Some(&node), &rows, true).unwrap(),
        Stage::AcquiringIp
    );
    node.ipv4_addr = "10.2.0.3/24".into();
    assert_eq!(
        stage(true, Some(&node), &rows, false).unwrap(),
        Stage::WaitingTun
    );
    assert_eq!(
        stage(true, Some(&node), &rows, true).unwrap(),
        Stage::Connected
    );
    node.inst_id = "foreign".into();
    assert_eq!(
        stage(true, Some(&node), &rows, true).unwrap_err().code,
        "service_conflict"
    );
}
#[test]
fn route_latency_and_method_evaluate_the_laboratory_gateway_not_entry_peer() {
    let routes: Vec<Route> = serde_json::from_str(
        r#"[
            {"ipv4":"10.0.0.1","path_len":0},
            {"ipv4":"10.0.0.2","path_len":1,"next_hop_lat":0,"path_latency":999},
            {"ipv4":"10.0.0.3","path_len":1,"next_hop_lat":8.4},
            {"ipv4":"10.0.0.4","path_len":2,"proxy_cidrs":"192.168.200.0/24","next_hop_lat":3}
        ]"#,
    )
    .unwrap();
    let spark: std::net::Ipv4Addr = "192.168.200.10".parse().unwrap();
    let mut c = Connection::default();

    // Without a laboratory gateway, never fall back to the 1-hop entry node (e.g. 228).
    metrics(&mut c, &routes, None, |_| {
        panic!("should not ping when no gateway is set")
    });
    assert_eq!(c.target, None);
    assert_eq!(c.method, None);
    assert_eq!(c.latency_ms, None);
    assert_eq!(c.gateway_online, None);

    // Spark reached through a 2-hop subnet router reports relay + real RTT to Spark,
    // ignoring the 1-hop entry node at 10.0.0.3 (next_hop_lat 8.4).
    metrics(&mut c, &routes, Some(spark), |ip| {
        assert_eq!(ip, spark);
        Some(48)
    });
    assert_eq!(c.target, Some(spark));
    assert_eq!(c.method, Some("relay"));
    assert_eq!(c.latency_ms, Some(48));
    assert_eq!(c.gateway_online, Some(true));

    // When no route matches the gateway yet, method is None and failed ping reports offline.
    metrics(&mut c, &routes[..3], Some(spark), |_| None);
    assert_eq!(c.target, Some(spark));
    assert_eq!(c.method, None);
    assert_eq!(c.latency_ms, None);
    assert_eq!(c.gateway_online, Some(false));

    // Subnet routers without a virtual IPv4 still match gateway proxy_cidrs,
    // and longest-prefix match wins over broader CIDRs.
    let subnet_only: Vec<Route> = serde_json::from_str(
        r#"[
            {"ipv4":"10.0.0.5","path_len":2,"proxy_cidrs":"192.168.0.0/16"},
            {"ipv4":"","path_len":1,"proxy_cidrs":"192.168.200.0/24"}
        ]"#,
    )
    .unwrap();
    metrics(&mut c, &subnet_only, Some(spark), |_| Some(9));
    assert_eq!(c.method, Some("direct"));
    assert_eq!(c.latency_ms, Some(9));
    assert_eq!(c.gateway_online, Some(true));

    // Direct 1-hop virtual IP gateway falls back to next_hop_lat if ICMP ping is filtered.
    metrics(&mut c, &routes, Some("10.0.0.3".parse().unwrap()), |_| None);
    assert_eq!(c.method, Some("direct"));
    assert_eq!(c.latency_ms, Some(8));
    assert_eq!(c.gateway_online, Some(true));
}

#[test]
fn reachability_skips_malformed_peers_and_probes_valid_ones() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let peers = vec!["not-a-valid-url".into(), format!("tcp://127.0.0.1:{port}")];
    assert_eq!(
        tauri::async_runtime::block_on(reachability::tcp(&peers)),
        Some(true)
    );
}
struct Fake {
    meta: Mutex<Option<Deployment>>,
    calls: Mutex<Vec<&'static str>>,
}
impl PlatformOps for Fake {
    fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
        Err(STORAGE)
    }
    fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
        Err(STORAGE)
    }
    fn service_state(&self) -> Result<ServiceState> {
        Ok(ServiceState::Stopped)
    }
    fn user_sid(&self) -> Result<String> {
        Ok("test-user".into())
    }
    fn deployed(&self) -> Result<Option<Deployment>> {
        Ok(self.meta.lock().unwrap().clone())
    }
    fn deploy(&self, p: &Profile) -> Result<()> {
        self.calls.lock().unwrap().push("consent");
        *self.meta.lock().unwrap() = Some(Deployment::desired(p, self.user_sid()?)?);
        Ok(())
    }
    fn start_service(&self) -> Result<()> {
        self.calls.lock().unwrap().push("start");
        Ok(())
    }
}
#[test]
fn only_manual_first_use_or_a_changed_profile_can_elevate() {
    let fake = Fake {
        meta: Mutex::default(),
        calls: Mutex::default(),
    };
    let mut p = profile();
    assert!(activate(&fake, &p, false, |_| {}, || true).is_err());
    assert!(fake.calls.lock().unwrap().is_empty());
    activate(&fake, &p, true, |_| {}, || true).unwrap();
    activate(&fake, &p, false, |_| {}, || true).unwrap();
    p.device_name = "changed-test-device".into();
    activate(&fake, &p, true, |_| {}, || true).unwrap();
    assert_eq!(
        *fake.calls.lock().unwrap(),
        ["consent", "start", "start", "consent", "start"]
    );
    fake.meta
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .authorized_user_sid = "other".into();
    assert!(activate(&fake, &p, false, |_| {}, || true).is_err());
}
