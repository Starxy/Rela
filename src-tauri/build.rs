use std::{env, fs};
fn main() {
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let path = match os.as_str() {
        "windows" => "binaries/engine-lock.json".to_owned(),
        _ => format!("binaries/{os}/engine-lock.json"),
    };
    println!("cargo:rerun-if-changed={path}");
    // Tauri embeds the Windows icon when this build script runs.
    println!("cargo:rerun-if-changed=../assets/icons/icon.ico");
    let digest = fs::read_to_string(&path).unwrap_or_else(|_| {
        assert_ne!(
            env::var("PROFILE").as_deref(),
            Ok("release"),
            "请先执行 npm run prepare:core"
        );
        r#"{"version":"2.7.1","files":{}}"#.into()
    });
    if env::var("PROFILE").as_deref() == Ok("release") {
        let lock: serde_json::Value = serde_json::from_str(&digest).expect("invalid engine lock");
        if os == "windows" {
            assert_eq!(
                lock["dynamic_rpc"].as_u64(),
                Some(1),
                "请重新构建带动态管理端口的 EasyTier"
            );
        } else {
            assert_eq!(
                lock["private_rpc"].as_u64(),
                Some(1),
                "请重新构建带私有管理接口的 EasyTier"
            );
            assert_eq!(
                lock["arch"].as_str(),
                env::var("CARGO_CFG_TARGET_ARCH").ok().as_deref(),
                "请为目标架构准备 EasyTier"
            );
        }
    }
    println!("cargo:rustc-env=RELA_ENGINE_MANIFEST={}", digest.trim());
    tauri_build::build()
}
