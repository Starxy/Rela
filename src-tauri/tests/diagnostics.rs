use rela::{
    diagnostics::{ProbeSummary, export, report, report_with_probes},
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
    assert!(
        std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("diagnostics-") && n.ends_with(".json"))
    );
    let bytes = std::fs::read_to_string(path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 3);
    assert_eq!(json["checks"].as_array().unwrap().len(), 5);
    assert!(
        json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| matches!(c["level"].as_str(), Some("ok" | "attention" | "muted")))
    );
    assert_eq!(info.checks[0].level, "ok");
    assert_eq!(info.checks[3].title, "路由与实验室跳板");
    assert!(info.checks[3].detail.contains("实验室跳板 10.1.2.3"));
    assert_eq!(info.checks[4].level, "attention");
    assert!(
        info.checks
            .iter()
            .all(|c| info.summary().contains(&c.detail))
    );
    let unreachable_obs = Observation {
        service: ServiceState::Running,
        rpc: true,
        matches: true,
        connected_peers: 1,
        ip: Some(ip),
        tun: true,
        connection: Connection {
            stage: Stage::Connected,
            method: Some("relay"),
            target: Some("192.168.200.10".parse().unwrap()),
            latency_ms: None,
            gateway_online: Some(false),
            ..Default::default()
        },
    };
    let offline_gw = report(
        true,
        Some(&unreachable_obs),
        Some("192.168.200.10".parse().unwrap()),
        None,
        None,
        2,
        Some(0),
    );
    assert_eq!(offline_gw.checks[3].status, "不可达");
    assert_eq!(offline_gw.checks[3].level, "attention");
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
    let detailed = report_with_probes(
        true,
        Some(&observation),
        Some(ip),
        Some(true),
        None,
        3,
        Some(ProbeSummary {
            reachable: 1,
            timed_out: 1,
            unreachable: 1,
        }),
    );
    assert_eq!(detailed.checks[4].level, "attention");
    assert!(detailed.checks[4].detail.contains("1 / 3"));
    assert!(detailed.checks[4].detail.contains("1 项超时，1 项不可达"));
    let unknown = report(false, None, None, None, None, 3, None);
    assert!(!unknown.checks.iter().any(|c| c.status == "正常"));
    assert_eq!(unknown.checks[0].level, "attention");
    assert!(unknown.checks[0].detail.contains("已跳过服务与接口查询"));
}
