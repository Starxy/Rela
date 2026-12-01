use rela::{
    config::{schema::*, store::*, sync::*, *},
    paths::Paths,
    platform::Native,
    protocol::{Result, SYNC},
};
use std::{fs, sync::Arc};
use tempfile::tempdir;
const PROD: &[u8] = include_bytes!("../../resources.json");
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
    assert!(e.resources.is_empty());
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
fn invalid_manifest_and_addresses_are_rejected() {
    let cases = [
        ("ssh", "-oProxyCommand=bad"),
        ("ssh", "host & bad"),
        ("web", "file:///tmp/a"),
        ("web", "https://user@example.org"),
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
#[cfg(windows)]
fn dpapi_store_binds_network_and_never_serializes_plaintext_in_settings() {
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
