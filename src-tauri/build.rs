use std::{env, fs};
fn main() {
    let path = "binaries/engine-lock.json";
    println!("cargo:rerun-if-changed={path}");
    // Tauri embeds the Windows icon when this build script runs.
    println!("cargo:rerun-if-changed=../assets/icons/icon.ico");
    let digest = fs::read_to_string(path).unwrap_or_else(|_| {
        assert_ne!(
            env::var("PROFILE").as_deref(),
            Ok("release"),
            "请先执行 npm run prepare:core"
        );
        r#"{"version":"2.7.1","files":{}}"#.into()
    });
    println!("cargo:rustc-env=RELA_ENGINE_MANIFEST={}", digest.trim());
    tauri_build::build()
}
