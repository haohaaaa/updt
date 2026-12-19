#![cfg(target_os = "macos")]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

// Run separately: the isolated target directory avoids Cargo's build lock and
// prevents this test from changing the user's fish configuration.
#[test]
#[ignore = "compiles an isolated Cargo build"]
fn build_script_installs_fish_only_when_enabled_and_native() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("updt-fish-build-{}-{unique}", std::process::id()));
    let target = root.join("target");
    let initial_config = root.join("initial-config");
    let status = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["build", "--locked", "--quiet"])
        .env("CARGO_TARGET_DIR", &target)
        .env("XDG_CONFIG_HOME", initial_config)
        .env("UPDT_INSTALL_FISH_COMPLETION", "0")
        .status()
        .unwrap();
    assert!(status.success());

    let build = target.join("debug/build");
    let mut directories: Vec<_> = fs::read_dir(build)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.is_dir()
                && path.file_name().is_some_and(|name| {
                    let name = name.to_string_lossy();
                    name == "updt" || name.starts_with("updt-")
                })
        })
        .collect();
    let mut scripts = Vec::new();
    while let Some(directory) = directories.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
            } else if path
                .file_name()
                .is_some_and(|name| name == "build-script-build" || name == "build_script_build")
            {
                scripts.push(path);
            }
        }
    }
    assert_eq!(scripts.len(), 1, "fixture: {}", root.display());
    let script = &scripts[0];

    let run = |name: &str, config: &Path, disabled: bool, cross: bool| {
        let out = root.join(name).join("out");
        fs::create_dir_all(&out).unwrap();
        let output = Command::new(script)
            .env("CARGO_CFG_TARGET_OS", "macos")
            .env("HOST", "test-host")
            .env("TARGET", if cross { "test-target" } else { "test-host" })
            .env("XDG_CONFIG_HOME", config)
            .env("OUT_DIR", out)
            .env(
                "UPDT_INSTALL_FISH_COMPLETION",
                if disabled { "0" } else { "1" },
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let config = root.join("native-config");
    run("native", &config, false, false);
    assert!(config.join("fish/completions/updt.fish").is_file());
    let disabled = root.join("disabled-config");
    run("disabled", &disabled, true, false);
    assert!(!disabled.exists());
    let cross = root.join("cross-config");
    run("cross", &cross, false, true);
    assert!(!cross.exists());
    let blocked = root.join("file-as-config");
    fs::write(&blocked, "not a directory").unwrap();
    assert!(
        run("failure", &blocked, false, false)
            .contains("cargo:warning=Could not install fish completion")
    );
}
