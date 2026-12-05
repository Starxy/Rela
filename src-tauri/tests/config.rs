use rela::{
    config::{schema::*, store::*, sync::*, *},
    paths::Paths,
    platform::Native,
    protocol::{Result, SYNC},
};
use std::{fs, sync::Arc};
use tempfile::tempdir;
const PROD: &[u8] = include_bytes!("../../resources.json");
const PLACEHOLDER: &[u8] = include_bytes!("../src/config/legacy-placeholder.json");
#[test]
fn offline_and_portable_paths() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    assert_eq!(
        Paths::resolve(p, p, p).config,
        p.join("com.starxy.rela/config")
    );
    fs::write(p.join("portable.txt"), "").unwrap();
    assert_eq!(Paths::resolve(p, p, p).webview, p.join("data/webview"));
    let e = merge(&Settings::default(), None);
    assert_eq!(e.network, "lab201");
    assert_eq!(e.peers, ["tcp://47.93.55.228:12010"]);
    assert_eq!(e.gateway, Some("192.168.200.10".parse().unwrap()));
    assert!(e.resources == Manifest::parse(PROD).unwrap().resources);
    let custom_gw = Settings {
        gateway_ip: Some("10.20.0.1".parse().unwrap()),
        ..Settings::default()
    };
    assert_eq!(
        merge(&custom_gw, None).gateway,
        Some("10.20.0.1".parse().unwrap())
    );
    let other = Settings {
        network_override: Some("other".into()),
        ..Settings::default()
    };
    assert!(merge(&other, None).resources.is_empty());
    assert_eq!(merge(&other, None).gateway, None);
}
struct Fallback;
impl Fetch for Fallback {
    fn get(&self, url: &str, _: Option<&str>, _: u64) -> Result<Response> {
        match url {
            MIRROR => Ok(Response::Bytes(b"invalid".to_vec(), None)),
            OFFICIAL => Ok(Response::Bytes(PROD.to_vec(), Some("v1".into()))),
            _ => Err(SYNC),
        }
    }
}
#[test]
fn resource_sync_survives_offline_mirror_and_local_peer_override() {
    let cache = fetch_manifest(&Fallback, Some("https://example.invalid"), None).unwrap();
    assert_eq!(cache.source_url, OFFICIAL);
    let mut s = Settings {
        peers_override: Some(vec!["tcp://localhost:11".into()]),
        ..Settings::default()
    };
    let e = merge(&s, Some(&cache));
    assert_eq!(e.peers, ["tcp://localhost:11"]);
    assert_eq!(e.resources.len(), cache.manifest.resources.len());
    s.network_override = Some("separate".into());
    assert!(merge(&s, Some(&cache)).resources.is_empty());
}
#[test]
fn scoped_etag_and_invalid_sources_preserve_cache() {
    struct Conditional;
    impl Fetch for Conditional {
        fn get(&self, url: &str, etag: Option<&str>, _: u64) -> Result<Response> {
            assert_eq!(etag, if url == OFFICIAL { Some("v1") } else { None });
            Ok(Response::Unchanged)
        }
    }
    let cache = fetch_manifest(&Fallback, None, None).unwrap();
    let next = fetch_manifest(&Conditional, None, Some(&cache)).unwrap();
    assert_eq!(next.manifest.version, cache.manifest.version);
}

#[test]
fn upgrade_skips_only_the_retired_default_cache() {
    let dir = tempdir().unwrap();
    let store = Store {
        directory: dir.path().into(),
        platform: Arc::new(Native),
    };
    let mut cache = Cache {
        manifest: Manifest::parse(PLACEHOLDER).unwrap(),
        source_url: MIRROR.into(),
        etag: Some("old".into()),
        synced_at: "2026-12-02T01:13:00Z".into(),
    };
    for url in [MIRROR, OFFICIAL] {
        cache.source_url = url.into();
        store.write_cache(&cache).unwrap();
        assert!(store.cache().is_none());
    }
    cache.source_url = "https://lab.example/resources.json".into();
    store.write_cache(&cache).unwrap();
    assert!(store.cache().unwrap().manifest == cache.manifest);

    // An administrator may publish an intentionally empty list or reuse version 1 via OFFICIAL.
    cache.source_url = OFFICIAL.into();
    cache.manifest.resources.clear();
    store.write_cache(&cache).unwrap();
    assert!(
        merge(&Settings::default(), store.cache().as_ref())
            .resources
            .is_empty()
    );

    // A stale MIRROR cache older than the bundled manifest falls back to bundled resources.
    cache.source_url = MIRROR.into();
    store.write_cache(&cache).unwrap();
    assert!(store.cache().is_none());
    assert!(
        merge(&Settings::default(), store.cache().as_ref()).resources
            == bundled_manifest().resources
    );
}

#[test]
fn retired_mirror_bytes_or_304_fall_through_to_the_current_catalog() {
    struct StaleMirror(bool);
    impl Fetch for StaleMirror {
        fn get(&self, url: &str, etag: Option<&str>, _: u64) -> Result<Response> {
            assert_eq!(etag, None);
            match url {
                MIRROR if self.0 => Ok(Response::Unchanged),
                MIRROR => Ok(Response::Bytes(PLACEHOLDER.to_vec(), Some("legacy".into()))),
                OFFICIAL => Ok(Response::Bytes(PROD.to_vec(), Some("current".into()))),
                _ => Ok(Response::Bytes(PLACEHOLDER.to_vec(), None)),
            }
        }
    }
    let old = Cache {
        manifest: Manifest::parse(PLACEHOLDER).unwrap(),
        source_url: MIRROR.into(),
        etag: Some("legacy".into()),
        synced_at: String::new(),
    };
    for unchanged in [true, false] {
        let fresh = fetch_manifest(&StaleMirror(unchanged), None, Some(&old)).unwrap();
        assert_eq!(fresh.source_url, OFFICIAL);
        assert!(fresh.manifest == Manifest::parse(PROD).unwrap());
    }
    let custom = "https://lab.example/resources.json";
    let selected = fetch_manifest(&StaleMirror(false), Some(custom), Some(&old)).unwrap();
    assert_eq!(selected.source_url, custom);
    assert!(selected.manifest == old.manifest);
}

#[test]
fn mirror_never_downgrades_newer_bundled_or_official_while_official_rollback_works() {
    let manifest_bytes = |version: u64, empty: bool| {
        let mut v: serde_json::Value = serde_json::from_slice(PROD).unwrap();
        v["version"] = serde_json::json!(version);
        if empty {
            v["resources"] = serde_json::json!([]);
        }
        serde_json::to_vec(&v).unwrap()
    };
    struct Sequenced {
        mirror: Vec<u8>,
        official: Vec<u8>,
        seen: std::sync::Mutex<Vec<String>>,
    }
    impl Fetch for Sequenced {
        fn get(&self, url: &str, _: Option<&str>, _: u64) -> Result<Response> {
            self.seen.lock().unwrap().push(url.to_owned());
            match url {
                MIRROR => Ok(Response::Bytes(self.mirror.clone(), Some("m".into()))),
                OFFICIAL => Ok(Response::Bytes(self.official.clone(), Some("o".into()))),
                _ => Err(SYNC),
            }
        }
    }
    // Stale MIRROR (v2) must not downgrade a previously OFFICIAL-synced v3 manifest;
    // also OFFICIAL is tried first when previous is OFFICIAL ahead of bundled.
    let v3_cache = Cache {
        manifest: Manifest::parse(&manifest_bytes(3, false)).unwrap(),
        source_url: OFFICIAL.into(),
        etag: Some("v3".into()),
        synced_at: String::new(),
    };
    let prefer_official = Sequenced {
        mirror: manifest_bytes(2, false),
        official: manifest_bytes(3, false),
        seen: Default::default(),
    };
    let kept = fetch_manifest(&prefer_official, None, Some(&v3_cache)).unwrap();
    assert_eq!(kept.source_url, OFFICIAL);
    assert_eq!(kept.manifest.version, 3);
    assert_eq!(*prefer_official.seen.lock().unwrap(), [OFFICIAL]);

    // When MIRROR is tried first (e.g. previous from MIRROR v3 or no cache vs bundled v2),
    // a lower-version MIRROR response falls through to OFFICIAL.
    let stale_v1_mirror = Sequenced {
        mirror: manifest_bytes(1, true),
        official: manifest_bytes(3, false),
        seen: Default::default(),
    };
    let upgraded = fetch_manifest(&stale_v1_mirror, None, None).unwrap();
    assert_eq!(upgraded.source_url, OFFICIAL);
    assert_eq!(upgraded.manifest.version, 3);
    assert_eq!(*stale_v1_mirror.seen.lock().unwrap(), [MIRROR, OFFICIAL]);

    // Intentional rollback published on OFFICIAL (non-placeholder v1) IS accepted.
    let official_rollback = Sequenced {
        mirror: manifest_bytes(1, true),
        official: manifest_bytes(1, true),
        seen: Default::default(),
    };
    let rolled = fetch_manifest(&official_rollback, None, Some(&v3_cache)).unwrap();
    assert_eq!(rolled.source_url, OFFICIAL);
    assert_eq!(rolled.manifest.version, 1);
    assert!(rolled.manifest.resources.is_empty());

    // Custom URL equal to MIRROR is deduplicated and not queried twice.
    let dedup = Sequenced {
        mirror: b"invalid".to_vec(),
        official: manifest_bytes(2, false),
        seen: Default::default(),
    };
    let synced = fetch_manifest(&dedup, Some(MIRROR), None).unwrap();
    assert_eq!(synced.source_url, OFFICIAL);
    assert_eq!(*dedup.seen.lock().unwrap(), [MIRROR, OFFICIAL]);
}

#[test]
fn corrupt_settings_backed_up_oversized_credential_recoverable_and_bom_parsed() {
    let dir = tempdir().unwrap();
    let store = Store {
        directory: dir.path().into(),
        platform: Arc::new(Native),
    };
    // Corrupt settings.json is backed up and falls back to default.
    let settings_path = dir.path().join("settings.json");
    fs::write(&settings_path, b"{not valid json").unwrap();
    let recovered = store.settings().unwrap();
    assert_eq!(recovered.schema_version, 1);
    assert!(dir.path().join("settings.json.bak").exists());

    // Forward-compatible settings.json with unknown fields loads cleanly.
    fs::write(
        &settings_path,
        br#"{"schema_version":1,"device_name":"Future-PC","future_flag":true}"#,
    )
    .unwrap();
    let forward = store.settings().unwrap();
    assert_eq!(forward.device_name, "Future-PC");

    // UTF-8 BOM-prefixed credential parses cleanly.
    let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    let bom_secret = Secret::parse(&format!("\u{feff}  {key}\n")).unwrap();

    // Oversized/corrupt credential.bin can still be cleared and replaced.
    let cred_path = dir.path().join("credential.bin");
    fs::write(&cred_path, vec![b'x'; 70_000]).unwrap();
    let settings = Settings::default();
    store.save(&settings, "lab201", None, true).unwrap();
    assert!(!cred_path.exists());

    fs::write(&cred_path, vec![b'x'; 70_000]).unwrap();
    store
        .save(&settings, "lab201", Some(bom_secret), false)
        .unwrap();
    assert_eq!(store.credential().unwrap().unwrap().network_name, "lab201");
}
#[test]
fn invalid_manifest_and_addresses_are_rejected() {
    let cases = [
        ("ssh", "-oProxyCommand=bad"),
        ("ssh", "host & bad"),
        ("web", "file:///tmp/a"),
        ("web", "https://user@example.org"),
        ("web", "https://example.org:0"),
        ("nas", r"\\?\C:\temp"),
        ("nas", r"\\host\share\..\etc"),
    ];
    for (kind, address) in cases {
        let mut v: serde_json::Value = serde_json::from_slice(PROD).unwrap();
        v["resources"] =
            serde_json::json!([{"id":"one","name":"One","kind":kind,"address":address,"port":22}]);
        assert!(Manifest::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    for (k, v) in [
        ("credential", serde_json::json!("private")),
        ("schema_version", serde_json::json!(0)),
        ("peer", serde_json::json!(["tcp://user@localhost:10"])),
    ] {
        let mut doc: serde_json::Value = serde_json::from_slice(PROD).unwrap();
        doc[k] = v;
        assert!(Manifest::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
    }
    assert!(Manifest::parse(&vec![b' '; MAX_BYTES + 1]).is_err());
}
#[test]
fn native_store_binds_network_and_never_serializes_plaintext_in_settings() {
    let dir = tempdir().unwrap();
    let store = Store {
        directory: dir.path().into(),
        platform: Arc::new(Native),
    };
    let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    let settings = Settings::default();
    store
        .save(
            &settings,
            "lab201",
            Some(Secret::parse(key).unwrap()),
            false,
        )
        .unwrap();
    assert_eq!(store.credential().unwrap().unwrap().network_name, "lab201");
    for name in ["settings.json", "credential.bin"] {
        assert!(
            !fs::read(dir.path().join(name))
                .unwrap()
                .windows(key.len())
                .any(|w| w == key.as_bytes())
        )
    }
    assert_eq!(
        store
            .save(&settings, "other", None, false)
            .unwrap_err()
            .code,
        "credential_network_mismatch"
    );
    fs::write(dir.path().join("credential.bin"), b"damaged").unwrap();
    assert_eq!(
        store.credential().err().unwrap().code,
        "credential_unreadable"
    );
    store.save(&settings, "other", None, true).unwrap();
    assert!(store.credential().unwrap().is_none());
}
