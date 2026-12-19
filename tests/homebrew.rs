#![cfg(target_os = "macos")]

use assert_cmd::cargo::cargo_bin_cmd;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static FIXTURE_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[test]
fn missing_macos_target_commands_are_skipped() {
    let dir = fake_brew_directory();
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew", "npm", "cargo", "rustup"])
        .env("PATH", empty)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("没有可升级项"), "{stdout}");
    for target in ["brew", "npm", "cargo", "rustup"] {
        assert!(stdout.contains(&format!("[{target}]")), "{stdout}");
    }
}

// Each CLI gets a private PATH containing only the fake brew. The fixture stays
// in target/ so that no real package manager can be invoked or modified.
fn fake_brew_directory() -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/homebrew-tests")
        .join(format!(
            "{}-{unique}-{}",
            std::process::id(),
            FIXTURE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
    fs::create_dir_all(&dir).unwrap();
    let brew = dir.join("brew");
    fs::write(
        &brew,
        r##"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_BREW_LOG"
case "$1" in
  outdated) if [ "${FAKE_BREW_CHECK_FAIL:-0}" = 1 ]; then exit 2; fi
    printf '%s\n' '{"formulae":[{"name":"example"}],"casks":[]}' ;;
  update) exit "${FAKE_BREW_UPDATE_EXIT:-0}" ;;
  upgrade) exit "${FAKE_BREW_UPGRADE_EXIT:-0}" ;;
  *) exit 90 ;;
esac
"##,
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

fn run_homebrew(update_exit: &str) -> (Vec<String>, std::process::Output) {
    let dir = fake_brew_directory();
    let log = dir.join("calls.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .env("FAKE_BREW_UPDATE_EXIT", update_exit)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    let calls = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    (calls, output)
}

#[test]
fn homebrew_checks_and_upgrades_without_greedy() {
    let (calls, output) = run_homebrew("0");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(calls, ["outdated --json=v2", "update --quiet", "upgrade"]);
}

#[test]
fn macos_profile_is_not_overridden_by_termux_prefix() {
    let dir = fake_brew_directory();
    let log = dir.join("calls.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("PREFIX", "/tmp/com.termux/example")
        .env("FAKE_BREW_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["outdated --json=v2", "update --quiet", "upgrade"]
    );
}

#[test]
fn homebrew_does_not_upgrade_when_update_fails() {
    let (calls, output) = run_homebrew("1");
    assert!(!output.status.success());
    assert_eq!(calls, ["outdated --json=v2", "update --quiet"]);
}

#[test]
fn failed_homebrew_upgrade_returns_nonzero() {
    let dir = fake_brew_directory();
    let log = dir.join("calls.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .env("FAKE_BREW_UPGRADE_EXIT", "1")
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["outdated --json=v2", "update --quiet", "upgrade"]
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("升级失败"));
}

#[test]
fn npm_and_rustup_upgrade_failures_return_nonzero() {
    for (target, script, expected) in [
        (
            "npm",
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_LOG\"\ncase \"$1\" in outdated) printf '%s\\n' '{\"example\":{}}'; exit 1 ;; update) exit 2 ;; esac\nexit 90\n",
            vec![
                "outdated --json --global --prefer-online",
                "update -g --prefer-online",
            ],
        ),
        (
            "rustup",
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_LOG\"\ncase \"$1\" in check) printf '%s\\n' 'stable - Update available: 1.0 -> 1.1'; exit 100 ;; update) exit 2 ;; esac\nexit 90\n",
            vec!["check --no-self-update", "update --no-self-update"],
        ),
    ] {
        let dir = fake_brew_directory();
        let command = dir.join(target);
        fs::write(&command, script).unwrap();
        fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
        let log = dir.join("calls.log");
        let output = cargo_bin_cmd!("updt")
            .args(["update", target])
            .env("PATH", &dir)
            .env("FAKE_LOG", &log)
            .timeout(Duration::from_secs(10))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{target}");
        assert_eq!(
            fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
            expected
        );
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("升级失败"),
            "{target}"
        );
    }
}

#[test]
fn failed_homebrew_check_without_other_updates_returns_nonzero() {
    let dir = fake_brew_directory();
    let log = dir.join("calls.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .env("FAKE_BREW_CHECK_FAIL", "1")
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("没有检测到可升级项"), "{stdout}");
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json=v2"
    );
}

#[test]
#[ignore = "exercises the actual 60-second check timeout"]
fn timed_out_brew_check_returns_nonzero_without_upgrading() {
    let dir = fake_brew_directory();
    let brew = dir.join("brew");
    fs::write(
        &brew,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"\nexec /bin/sleep 70\n",
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("brew.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .timeout(Duration::from_secs(70))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("更新状态未知"));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json=v2"
    );
}

#[test]
fn brew_missing_or_invalid_outdated_arrays_are_check_failures() {
    for payload in [
        r#"{"formulae":[]}"#,
        r#"{"casks":[]}"#,
        r#"{"formulae":[],"casks":null}"#,
        r#"{"formulae":[{}],"casks":[]}"#,
        r#"{"formulae":[],"casks":[{"name":3}]}"#,
    ] {
        let dir = fake_brew_directory();
        let brew = dir.join("brew");
        fs::write(&brew, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"\nprintf '%s\\n' \"$FAKE_BREW_JSON\"\n").unwrap();
        fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
        let log = dir.join("brew.log");
        let output = cargo_bin_cmd!("updt")
            .args(["update", "brew"])
            .env("PATH", &dir)
            .env("FAKE_BREW_LOG", &log)
            .env("FAKE_BREW_JSON", payload)
            .timeout(Duration::from_secs(10))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{payload}");
        assert_eq!(
            fs::read_to_string(log).unwrap().trim(),
            "outdated --json=v2"
        );
    }
}

#[test]
fn brew_stdout_with_log_and_json_is_a_check_failure() {
    let dir = fake_brew_directory();
    let brew = dir.join("brew");
    fs::write(&brew, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"\nprintf '%s\\n' 'progress' '{\"formulae\":[],\"casks\":[]}'\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("brew.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json=v2"
    );
}

#[test]
fn brew_valid_json_with_stderr_warning_is_accepted() {
    let dir = fake_brew_directory();
    let brew = dir.join("brew");
    fs::write(&brew, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"\ncase \"$1\" in outdated) printf '%s\\n' '{\"formulae\":[{\"name\":\"example\"}],\"casks\":[]}'; printf '%s\\n' 'warning' >&2 ;; update|upgrade) exit 0 ;; *) exit 90 ;; esac\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("brew.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["outdated --json=v2", "update --quiet", "upgrade"]
    );
}

#[test]
fn cargo_unknown_check_output_fails_without_upgrading() {
    let dir = fake_brew_directory();
    for name in ["cargo", "cargo-install-update"] {
        let path = dir.join(name);
        let script = if name == "cargo" {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\nprintf '%s\\n' 'unknown output format'\nexit 0\n"
        };
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "install-update --locked --list"
    );
}

#[test]
fn cargo_empty_check_output_fails_without_upgrading() {
    let dir = fake_brew_directory();
    for name in ["cargo", "cargo-install-update"] {
        let path = dir.join(name);
        let script = if name == "cargo" {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\nexit 0\n"
        };
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "install-update --locked --list"
    );
}

#[test]
fn cargo_log_only_check_output_fails_without_upgrading() {
    let dir = fake_brew_directory();
    for name in ["cargo", "cargo-install-update"] {
        let path = dir.join(name);
        let script = if name == "cargo" {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\nprintf '%s\\n' 'Polling registry example' 'warning: example'\nexit 0\n"
        };
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "install-update --locked --list"
    );
}

#[test]
fn failed_check_returns_nonzero_even_when_another_upgrade_succeeds() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\ncase \"$1\" in\n  outdated) printf '%s\\n' '{\"example\":{}}'; exit 1 ;;\n  update) exit 0 ;;\n  *) exit 90 ;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew", "npm"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", dir.join("brew.log"))
        .env("FAKE_BREW_CHECK_FAIL", "1")
        .env("FAKE_NPM_LOG", dir.join("npm.log"))
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("部分目标检查失败或超时"), "{stdout}");
    assert_eq!(
        fs::read_to_string(dir.join("npm.log"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "outdated --json --global --prefer-online",
            "update -g --prefer-online"
        ]
    );
}

#[test]
fn failed_brew_upgrade_does_not_prevent_npm_upgrade() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\ncase \"$1\" in\n  outdated) printf '%s\\n' '{\"example\":{}}'; exit 1 ;;\n  update) exit 0 ;;\n  *) exit 90 ;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let npm_log = dir.join("npm.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew", "npm"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", dir.join("brew.log"))
        .env("FAKE_BREW_UPDATE_EXIT", "1")
        .env("FAKE_NPM_LOG", &npm_log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(npm_log)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "outdated --json --global --prefer-online",
            "update -g --prefer-online"
        ]
    );
}

#[test]
fn npm_check_failure_does_not_run_upgrade() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\nexit 2\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("npm.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "npm"])
        .env("PATH", &dir)
        .env("FAKE_NPM_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json --global --prefer-online"
    );
}

#[test]
fn npm_exit_zero_without_json_reports_no_updates() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("npm.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "npm"])
        .env("PATH", &dir)
        .env("FAKE_NPM_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json --global --prefer-online"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("没有可升级项"));
}

#[test]
fn eof_at_redirected_selection_exits_successfully_without_upgrading() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(&npm, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\nprintf '%s\\n' '{\"example\":{}}'\nexit 1\n").unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("npm.log");
    cargo_bin_cmd!("updt")
        .env("PATH", &dir)
        .env("FAKE_NPM_LOG", &log)
        .write_stdin("")
        .timeout(Duration::from_secs(10))
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json --global --prefer-online"
    );
}

#[test]
fn npm_non_object_json_is_a_check_failure() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' '[{\"example\":{}}]'\nprintf '%s\\n' 'warning' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let output = cargo_bin_cmd!("updt")
        .args(["update", "npm"])
        .env("PATH", &dir)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("JSON 顶层不是对象"));
}

#[test]
fn npm_stdout_with_log_and_json_is_a_check_failure() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\nprintf '%s\\n' 'progress {\"misleading\":{}}' '{\"example\":{}}'\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("npm.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "npm"])
        .env("PATH", &dir)
        .env("FAKE_NPM_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("JSON 解析失败"));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json --global --prefer-online"
    );
}

#[test]
fn npm_valid_json_with_stderr_warning_still_upgrades() {
    let dir = fake_brew_directory();
    let npm = dir.join("npm");
    fs::write(
        &npm,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\ncase \"$1\" in\n  outdated) printf '%s\\n' '{\"example\":{}}'; printf '%s\\n' 'warning' >&2; exit 1 ;;\n  update) exit 0 ;;\n  *) exit 90 ;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("npm.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "npm"])
        .env("PATH", &dir)
        .env("FAKE_NPM_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        [
            "outdated --json --global --prefer-online",
            "update -g --prefer-online"
        ]
    );
}

#[test]
fn repeated_requested_target_is_checked_and_upgraded_once() {
    let dir = fake_brew_directory();
    let log = dir.join("calls.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "brew", "brew,brew"])
        .env("PATH", &dir)
        .env("FAKE_BREW_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["outdated --json=v2", "update --quiet", "upgrade"]
    );
}

#[test]
fn cargo_update_failure_retries_with_local_compilation() {
    run_cargo_retry_case("0", true);
}

#[test]
fn cargo_updater_spawn_failure_does_not_retry() {
    let dir = fake_brew_directory();
    let cargo = dir.join("cargo");
    fs::write(
        &cargo,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let updater = dir.join("cargo-install-update");
    fs::write(
        &updater,
        "#!/bin/sh\nprintf '%s\\n' 'example v1 v2 Yes'\n/bin/chmod 000 \"$0\"\n",
    )
    .unwrap();
    fs::set_permissions(&updater, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(!log.exists(), "unexpected local Cargo retry");
}

#[test]
fn cargo_update_retry_failure_returns_nonzero() {
    run_cargo_retry_case("1", false);
}

fn run_cargo_retry_case(retry_exit: &str, expected_success: bool) {
    let dir = fake_brew_directory();
    for name in ["cargo", "cargo-install-update"] {
        let path = dir.join(name);
        let script = if name == "cargo" {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\ncase \"$*\" in\n  *--list*) printf '%s\\n' 'example v1 v2 Yes'; exit 0 ;;\n  *--install-cargo*) exit \"$FAKE_RETRY_EXIT\" ;;\n  *) exit 1 ;;\nesac\n"
        };
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("CARGO", dir.join("cargo"))
        .env("FAKE_CARGO_LOG", &log)
        .env("FAKE_RETRY_EXIT", retry_exit)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        expected_success,
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let calls = fs::read_to_string(log).unwrap();
    let lines: Vec<_> = calls.lines().collect();
    assert_eq!(lines.len(), 3, "{calls}");
    assert_eq!(lines[0], "install-update --locked --list");
    assert_eq!(lines[1], "install-update --locked example");
    assert_eq!(
        lines[2],
        format!(
            "install-update --locked example --install-cargo {}",
            dir.join("cargo").display()
        )
    );
}

#[test]
fn rustup_checks_and_updates_without_self_update() {
    let dir = fake_brew_directory();
    let rustup = dir.join("rustup");
    fs::write(
        &rustup,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_RUSTUP_LOG\"\ncase \"$1\" in\n  check) printf '%s\\n' 'stable - Update available: 1.0 -> 1.1'; exit 100 ;;\n  update) exit 0 ;;\n  *) exit 90 ;;\nesac\n",
    )
    .unwrap();
    fs::set_permissions(&rustup, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("rustup.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "rustup"])
        .env("PATH", &dir)
        .env("FAKE_RUSTUP_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["check --no-self-update", "update --no-self-update"]
    );
}

#[test]
fn rustup_unexpected_check_status_does_not_run_upgrade() {
    let dir = fake_brew_directory();
    let rustup = dir.join("rustup");
    fs::write(
        &rustup,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_RUSTUP_LOG\"\nexit 2\n",
    )
    .unwrap();
    fs::set_permissions(&rustup, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("rustup.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "rustup"])
        .env("PATH", &dir)
        .env("FAKE_RUSTUP_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "check --no-self-update"
    );
}

#[test]
fn cargo_self_update_follows_other_packages() {
    let dir = fake_brew_directory();
    for name in ["cargo", "cargo-install-update"] {
        let path = dir.join(name);
        let script = if name == "cargo" {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_CARGO_LOG\"\ncase \"$*\" in\n  *--list*) printf '%s\\n' 'updt v1 v2 Yes' 'example v1 v2 Yes' ;;\nesac\nexit 0\n"
        };
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        [
            "install-update --locked --list",
            "install-update --locked example",
            "install-update --locked updt"
        ]
    );
}

#[test]
fn cargo_self_update_follows_other_selected_targets() {
    let dir = fake_brew_directory();
    let log = dir.join("order.log");
    for (name, script) in [
        ("cargo", "#!/bin/sh\nexit 0\n"),
        (
            "cargo-install-update",
            "#!/bin/sh\ncase \"$*\" in *--list*) printf '%s\\n' 'updt v1 v2 Yes' 'example v1 v2 Yes' ;; *) printf 'cargo %s\\n' \"$*\" >> \"$FAKE_LOG\" ;; esac\nexit 0\n",
        ),
        (
            "rustup",
            "#!/bin/sh\ncase \"$1\" in check) printf '%s\\n' 'stable - Update available: 1.0 -> 1.1'; exit 100 ;; update) printf 'rustup %s\\n' \"$*\" >> \"$FAKE_LOG\"; exit 0 ;; esac\nexit 90\n",
        ),
    ] {
        let path = dir.join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let output = cargo_bin_cmd!("updt")
        .args(["update", "rustup", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        [
            "cargo install-update --locked example",
            "rustup update --no-self-update",
            "cargo install-update --locked updt"
        ]
    );
}

#[test]
fn missing_cargo_update_does_not_install_in_noninteractive_mode() {
    let dir = fake_brew_directory();
    let cargo = dir.join("cargo");
    fs::write(
        &cargo,
        "#!/bin/sh\nprintf 'called\\n' >> \"$FAKE_CARGO_LOG\"\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.join("cargo.log");
    let output = cargo_bin_cmd!("updt")
        .args(["update", "cargo"])
        .env("PATH", &dir)
        .env("FAKE_CARGO_LOG", &log)
        .timeout(Duration::from_secs(10))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!log.exists());
    assert!(String::from_utf8_lossy(&output.stdout).contains("未安装 cargo-install-update"));
}
