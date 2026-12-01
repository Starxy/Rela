use rela::{
    config::{
        Settings,
        store::Store,
        sync::{Fetch, Response},
    },
    platform::Native,
    protocol::{Result, SYNC},
    updater::{latest, visible},
};
use std::{cell::RefCell, collections::VecDeque, sync::Arc};
struct Replies(RefCell<VecDeque<Result<Response>>>);
impl Fetch for Replies {
    fn get(&self, url: &str, _: Option<&str>, seconds: u64) -> Result<Response> {
        assert!(url.ends_with("api.github.com/repos/Starxy/Rela/releases/latest"));
        assert!(seconds <= 5);
        self.0.borrow_mut().pop_front().unwrap()
    }
}
fn replies(r: Vec<Result<Response>>) -> Replies {
    Replies(RefCell::new(r.into()))
}
fn tag(s: &str) -> Result<Response> {
    Ok(Response::Bytes(
        serde_json::to_vec(
            &serde_json::json!({"tag_name":s,"html_url":"https://untrusted.invalid"}),
        )
        .unwrap(),
        None,
    ))
}
#[test]
fn semver_mirror_fallback_and_persisted_ignore() {
    let fetch = replies(vec![Err(SYNC), tag("v0.10.0")]);
    let found = latest(&fetch, "0.2.0").unwrap().unwrap();
    assert_eq!(found.version, "0.10.0");
    assert!(fetch.0.borrow().is_empty());
    for tag_name in ["v0.2.0", "0.1.9", "v0.2.0+build.9", "v2.0.0-rc.1"] {
        assert!(
            latest(&replies(vec![tag(tag_name)]), "0.2.0")
                .unwrap()
                .is_none()
        );
    }
    assert!(
        latest(&replies(vec![Ok(Response::Missing)]), "0.2.0")
            .unwrap()
            .is_none()
    );
    assert!(latest(&replies(vec![tag("../../other"), Err(SYNC)]), "0.2.0").is_err());
    assert!(
        latest(&replies(vec![Err(SYNC), Ok(Response::Missing)]), "0.2.0")
            .unwrap()
            .is_none()
    );
    let tmp = tempfile::tempdir().unwrap();
    let store = Store {
        directory: tmp.path().into(),
        platform: Arc::new(Native),
    };
    let settings = Settings {
        ignored_release_version: Some(found.version.clone()),
        ..Default::default()
    };
    store.write_settings(&settings).unwrap();
    assert!(
        visible(
            Some(found.clone()),
            store.settings().unwrap().ignored_release_version.as_deref()
        )
        .is_none()
    );
    assert!(visible(Some(found), Some("0.9.9")).is_some());
}
