use assert_cmd::cargo::cargo_bin_cmd;
use portable_pty::{CommandBuilder, PtySize};
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Replies(Vec<u8>);

impl vt100::Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        _: Option<u8>,
        _: Option<u8>,
        params: &[&[u16]],
        command: char,
    ) {
        if command == 'n' && params.first().and_then(|value| value.first()) == Some(&6) {
            let (row, col) = screen.cursor_position();
            self.0
                .extend_from_slice(format!("\x1b[{};{}R", row + 1, col + 1).as_bytes());
        }
    }
}

// These targets are disabled by OS policy, so no packages can be updated.
fn disabled_target() -> &'static str {
    if cfg!(windows) {
        "dnf"
    } else if cfg!(target_os = "macos") {
        "pacman"
    } else {
        "brew"
    }
}

struct ChildGuard(Box<dyn portable_pty::Child + Send + Sync>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

#[test]
fn default_cli_in_a_tty_does_not_enter_a_full_screen_ui() {
    run_check_in_pty(&[]);
}

#[test]
fn explicit_update_in_a_tty_does_not_enter_a_full_screen_ui() {
    run_check_in_pty(&["update", disabled_target()]);
}

fn run_check_in_pty(args: &[&str]) {
    let pair = portable_pty::native_pty_system()
        .openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut writer = pair.master.take_writer().unwrap();
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_updt"));
    command.args(args);
    // Prevent real package-manager checks from the default entry point.
    if args.is_empty() {
        command.env("PATH", "");
    }
    command.env("TERM", "xterm-256color");
    let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
    drop(pair.slave);
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            // Keep draining ConPTY even if the receiver has gone away.
            let _ = sender.send(buffer[..count].to_vec());
        }
    });
    let mut parser = vt100::Parser::new_with_callbacks(
        30.try_into().unwrap(),
        100.try_into().unwrap(),
        100,
        Replies::default(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut output = Vec::new();
    loop {
        if let Ok(bytes) = receiver.recv_timeout(Duration::from_millis(50)) {
            parser.process(&bytes);
            output.extend(bytes);
        }
        let replies = std::mem::take(&mut parser.callbacks_mut().0);
        if !replies.is_empty() {
            writer.write_all(&replies).unwrap();
            writer.flush().unwrap();
        }
        if let Some(status) = child.0.try_wait().unwrap() {
            assert_eq!(status.exit_code(), 0, "{}", parser.screen().contents());
            if parser.screen().contents().contains("没有可升级项") {
                let output = String::from_utf8_lossy(&output);
                assert!(!output.contains("777;updt"));
                for sequence in ["\x1b[?1049h", "\x1b[?1047h", "\x1b[?47h", "\x1b[2J"] {
                    assert!(
                        !output.contains(sequence),
                        "unexpected full-screen operation: {output}"
                    );
                }
                break;
            }
        }
        assert!(
            Instant::now() < deadline,
            "workflow timed out, screen: {}",
            parser.screen().contents()
        );
    }
}

#[test]
fn redirected_cli_prints_plain_check_results() {
    let result = cargo_bin_cmd!("updt")
        .args(["update", disabled_target()])
        .timeout(Duration::from_secs(10))
        .assert()
        .success()
        .stderr("");
    let stdout = String::from_utf8_lossy(&result.get_output().stdout);
    assert!(!stdout.contains("777;updt"));
    assert!(!stdout.contains('\x1b'), "{stdout}");
    assert!(stdout.contains("没有可升级项"));
}

#[cfg(target_os = "macos")]
#[test]
fn cancelling_selection_does_not_upgrade_and_exits_successfully() {
    for key in *b"\x1b\x03" {
        check_selector_cancel(key, false);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn cancelling_selection_preserves_check_failure() {
    for key in *b"\x1b\x03" {
        check_selector_cancel(key, true);
    }
}

#[cfg(target_os = "macos")]
fn check_selector_cancel(key: u8, check_fails: bool) {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("updt-cancel-{}-{unique}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let npm = dir.join("npm");
        let log = dir.join("npm.log");
        fs::write(&npm, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\ncase \"$1\" in outdated) printf '%s\\n' '{\"example\":{}}'; exit 1 ;; update) exit 0 ;; esac\nexit 90\n").unwrap();
        fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
        if check_fails {
            let brew = dir.join("brew");
            fs::write(&brew, "#!/bin/sh\nexit 2\n").unwrap();
            fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let pair = portable_pty::native_pty_system()
            .openpty(PtySize {
                rows: 30,
                cols: 100,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_updt"));
        command.env("PATH", &dir);
        command.env("FAKE_NPM_LOG", &log);
        command.env("TERM", "xterm-256color");
        let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
        drop(pair.slave);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                let _ = sender.send(buffer[..count].to_vec());
            }
        });
        let mut parser = vt100::Parser::new_with_callbacks(
            30.try_into().unwrap(),
            100.try_into().unwrap(),
            100,
            Replies::default(),
        );
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut sent = false;
        loop {
            if let Ok(bytes) = receiver.recv_timeout(Duration::from_millis(50)) {
                parser.process(&bytes);
            }
            let replies = std::mem::take(&mut parser.callbacks_mut().0);
            if !replies.is_empty() {
                writer.write_all(&replies).unwrap();
                writer.flush().unwrap();
            }
            if !sent
                && parser.screen().contents().contains("选择要升级的目标")
                && parser.screen().contents().contains("Space")
            {
                writer.write_all(&[key]).unwrap();
                writer.flush().unwrap();
                sent = true;
            }
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(sent, "selector not reached: {}", parser.screen().contents());
                assert_eq!(
                    status.exit_code(),
                    u32::from(check_fails),
                    "{}",
                    parser.screen().contents()
                );
                break;
            }
            assert!(
                Instant::now() < deadline,
                "selector timed out: {}",
                parser.screen().contents()
            );
        }
        assert_eq!(
            fs::read_to_string(log).unwrap().trim(),
            "outdated --json --global --prefer-online"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn redirected_stderr_uses_sequential_selection() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("updt-stderr-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let npm = dir.join("npm");
    let log = dir.join("npm.log");
    fs::write(&npm, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FAKE_NPM_LOG\"\nprintf '%s\\n' '{\"example\":{}}'\nexit 1\n").unwrap();
    fs::set_permissions(&npm, fs::Permissions::from_mode(0o755)).unwrap();
    let pair = portable_pty::native_pty_system()
        .openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut writer = pair.master.take_writer().unwrap();
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", "exec \"$UPDT_BIN\" 2>\"$FAKE_STDERR\""]);
    command.env("UPDT_BIN", env!("CARGO_BIN_EXE_updt"));
    command.env("FAKE_STDERR", dir.join("stderr.log"));
    command.env("FAKE_NPM_LOG", &log);
    command.env("PATH", &dir);
    command.env("TERM", "xterm-256color");
    let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
    drop(pair.slave);
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            let _ = sender.send(buffer[..count].to_vec());
        }
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut output = Vec::new();
    let mut answered = false;
    loop {
        if let Ok(chunk) = receiver.recv_timeout(Duration::from_millis(50)) {
            output.extend(chunk);
        }
        let text = String::from_utf8_lossy(&output);
        if !answered && text.contains("[Y/n]:") {
            assert!(text.contains("逐项确认待升级项目"), "{text}");
            writer.write_all(b"n\r").unwrap();
            writer.flush().unwrap();
            answered = true;
        }
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(answered, "{text}");
            assert_eq!(status.exit_code(), 0, "{text}");
            break;
        }
        assert!(Instant::now() < deadline, "{text}");
    }
    assert_eq!(
        fs::read_to_string(log).unwrap().trim(),
        "outdated --json --global --prefer-online"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn interactive_cargo_tool_installation_and_failure_paths() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    for case in [
        "update-ok",
        "update-fail",
        "binstall-fail",
        "update-eof",
        "binstall-eof",
        "update-eof-clean",
        "binstall-eof-clean",
    ] {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("updt-cargo-prompt-{}-{unique}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let cargo = dir.join("cargo");
        let log = dir.join("cargo.log");
        fs::write(&cargo, "#!/bin/sh\nprintf 'cargo %s\\n' \"$*\" >> \"$FAKE_LOG\"\ncase \"$2\" in\n cargo-update) if [ \"$FAKE_CASE\" = update-fail ]; then exit 1; fi; /bin/cp \"$FAKE_DIR/updater-template\" \"$FAKE_DIR/cargo-install-update\" ;;\n cargo-binstall) exit 1 ;;\nesac\nexit 0\n").unwrap();
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
        let template = dir.join("updater-template");
        fs::write(
            &template,
            "#!/bin/sh\nprintf 'updater %s\\n' \"$*\" >> \"$FAKE_LOG\"\nprintf '%s\\n' 'Package Installed Latest Needs update'\nexit 0\n",
        )
        .unwrap();
        fs::set_permissions(&template, fs::Permissions::from_mode(0o755)).unwrap();
        if matches!(
            case,
            "binstall-fail" | "binstall-eof" | "binstall-eof-clean"
        ) {
            fs::copy(&template, dir.join("cargo-install-update")).unwrap();
        }
        if case.ends_with("-eof") {
            let brew = dir.join("brew");
            fs::write(&brew, "#!/bin/sh\nexit 2\n").unwrap();
            fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let pair = portable_pty::native_pty_system()
            .openpty(PtySize {
                rows: 30,
                cols: 100,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_updt"));
        if case.ends_with("-eof") {
            command.args(["update", "brew", "cargo"]);
        } else {
            command.args(["update", "cargo"]);
        }
        command.env("PATH", &dir);
        command.env("FAKE_DIR", &dir);
        command.env("FAKE_LOG", &log);
        command.env("FAKE_CASE", case);
        command.env("TERM", "xterm-256color");
        let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
        drop(pair.slave);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                let _ = sender.send(buffer[..count].to_vec());
            }
        });
        let mut output = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut update_answered = false;
        let mut binstall_answered = false;
        loop {
            if let Ok(chunk) = receiver.recv_timeout(Duration::from_millis(50)) {
                output.extend(chunk);
            }
            let text = String::from_utf8_lossy(&output);
            if !update_answered && text.contains("是否执行 cargo install cargo-update [Y/n]:") {
                writer
                    .write_all(if case.starts_with("update-eof") {
                        b"\x04"
                    } else {
                        b"\r"
                    })
                    .unwrap();
                writer.flush().unwrap();
                update_answered = true;
            }
            if !binstall_answered && text.contains("是否执行 cargo install cargo-binstall [Y/n]:")
            {
                writer
                    .write_all(if case.starts_with("binstall-eof") {
                        b"\x04"
                    } else if case == "binstall-fail" {
                        b"\r"
                    } else {
                        b"n\r"
                    })
                    .unwrap();
                writer.flush().unwrap();
                binstall_answered = true;
            }
            if let Some(status) = child.0.try_wait().unwrap() {
                assert_eq!(
                    status.exit_code(),
                    if case == "update-fail" || case.ends_with("-eof") {
                        1
                    } else {
                        0
                    },
                    "{case}: {text}"
                );
                break;
            }
            assert!(Instant::now() < deadline, "{case}: {text}");
        }
        let calls = fs::read_to_string(log).unwrap_or_default();
        if case.contains("-eof") {
            assert!(!calls.contains("cargo install"), "{case}: {calls}");
            continue;
        }
        assert!(binstall_answered, "{case}: {calls}");
        if case != "binstall-fail" {
            assert!(update_answered);
            assert!(calls.contains("cargo install cargo-update"));
        }
        if case == "update-ok" {
            assert!(calls.contains("updater install-update --locked --list"));
        }
        if case == "binstall-fail" {
            assert!(calls.contains("cargo install cargo-binstall"));
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "exercises the actual 60-second timeout before interactive retry"]
fn timed_out_check_can_be_retried_interactively() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{SystemTime, UNIX_EPOCH};

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("updt-retry-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let brew = dir.join("brew");
    let log = dir.join("brew.log");
    fs::write(&brew, "#!/bin/sh\nif [ -f \"$FAKE_BREW_LOG\" ]; then printf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"; printf '%s\\n' '{\"formulae\":[],\"casks\":[]}'; exit 0; fi\nprintf '%s\\n' \"$*\" >> \"$FAKE_BREW_LOG\"\nexec /bin/sleep 70\n").unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let pair = portable_pty::native_pty_system()
        .openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut writer = pair.master.take_writer().unwrap();
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_updt"));
    command.args(["update", "brew"]);
    command.env("PATH", &dir);
    command.env("FAKE_BREW_LOG", &log);
    command.env("TERM", "xterm-256color");
    let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
    drop(pair.slave);
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            let _ = sender.send(buffer[..count].to_vec());
        }
    });
    let deadline = Instant::now() + Duration::from_secs(80);
    let mut output = Vec::new();
    let mut replied = false;
    loop {
        if let Ok(chunk) = receiver.recv_timeout(Duration::from_millis(50)) {
            output.extend(chunk);
        }
        let text = String::from_utf8_lossy(&output);
        if !replied && text.contains("重新检查超时的目标？ [y/N]:") {
            writer.write_all(b"y\r").unwrap();
            writer.flush().unwrap();
            replied = true;
        }
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(replied, "retry prompt missing: {text}");
            assert_eq!(status.exit_code(), 0, "{text}");
            break;
        }
        assert!(Instant::now() < deadline, "retry timed out: {text}");
    }
    assert_eq!(
        fs::read_to_string(log).unwrap().lines().collect::<Vec<_>>(),
        ["outdated --json=v2", "outdated --json=v2"]
    );
}
