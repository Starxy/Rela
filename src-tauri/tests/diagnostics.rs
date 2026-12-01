use rela::{
    diagnostics::{export, report},
    engine::{
        ServiceState,
        cli_rpc::{Connection, Node, Stage},
        observe::Observation,
    },
    protocol::AppError,
};
#[test]
fn exported_report_and_copied_summary_share_five_allowlisted_observations() {
    let secret = "SENSITIVE-CREDENTIAL-DO-NOT-EXPORT";
    let raw = serde_json::json!({"inst_id":"test","ipv4_addr":"10.1.2.3","config":format!("local_private_key = {secret}"), "credential":secret});
    let node: Node = serde_json::from_value(raw).unwrap();
    let ip = node.ipv4_addr.parse().unwrap();
    let observation = Observation {
        service: ServiceState::Running,
        rpc: true,
        matches: true,
        connected_peers: 2,
        ip: Some(ip),
        tun: true,
        connection: Connection {
            stage: Stage::Connected,
            method: Some("relay"),
            target: Some(ip),
            latency_ms: Some(17),
            active_peers: vec![secret.into()],
            ..Default::default()
        },
    };
    let info = report(
        true,
        Some(&observation),
        Some(ip),
        Some(true),
        Some(&AppError::new(
            "other",
            "SENSITIVE-CREDENTIAL-DO-NOT-EXPORT",
        )),
        3,
        Some(2),
    );
    let tmp = tempfile::tempdir().unwrap();
    let path = export(tmp.path(), &info).unwrap();
    let bytes = std::fs::read_to_string(path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 3);
    assert_eq!(json["checks"].as_array().unwrap().len(), 5);
    assert!(
        info.checks
            .iter()
            .all(|c| info.summary().contains(&c.detail))
    );
    for s in [&bytes, &info.summary()] {
        assert!(s.contains("2 / 3") && s.contains("17 ms") && s.contains("10.1.2.3"));
        for forbidden in [
            secret,
            "local_private_key",
            "credential",
            "[[peer]]",
            "node.config",
        ] {
            assert!(!s.contains(forbidden));
        }
    }
    let unknown = report(false, None, None, None, None, 3, None);
    assert!(!unknown.checks.iter().any(|c| c.status == "正常"));
}
