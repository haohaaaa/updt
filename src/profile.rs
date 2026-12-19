use std::env;
use std::io::{self, IsTerminal};
use tokio::fs;

use crate::state::{AppState, SystemProfile};

pub async fn parse_profile(state: &mut AppState) {
    let prefix = env::var("PREFIX").unwrap_or_default();
    state.is_termux = env::consts::OS != "macos"
        && (prefix.contains("com.termux")
            || fs::metadata("/data/data/com.termux/files/usr/bin/pkg")
                .await
                .is_ok());
    state.is_arch_linux = fs::metadata("/etc/arch-release").await.is_ok();
    state.is_asahi_linux = if env::consts::OS == "linux" {
        let release = fs::read_to_string("/etc/os-release")
            .await
            .unwrap_or_default();
        let compatible = fs::read("/proc/device-tree/compatible")
            .await
            .unwrap_or_default();
        is_asahi_release(&release, &compatible)
    } else {
        false
    };
    apply_profile_policy(
        state,
        detect_profile(
            env::consts::OS,
            state.is_termux,
            state.is_arch_linux,
            state.is_asahi_linux,
        ),
    );
}

fn is_asahi_release(release: &str, compatible: &[u8]) -> bool {
    match os_release_id(release) {
        Some("fedora-asahi-remix") => true,
        Some("fedora") => compatible
            .split(|byte| *byte == 0)
            .any(|entry| entry == b"apple,arm-platform"),
        _ => false,
    }
}

fn os_release_id(content: &str) -> Option<&str> {
    content.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key.trim() != "ID" {
            return None;
        }
        let value = value.trim();
        Some(
            value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .or_else(|| {
                    value
                        .strip_prefix('\'')
                        .and_then(|value| value.strip_suffix('\''))
                })
                .unwrap_or(value),
        )
    })
}

fn detect_profile(
    os: &str,
    is_termux: bool,
    is_arch_linux: bool,
    is_asahi_linux: bool,
) -> SystemProfile {
    if os == "macos" {
        return SystemProfile::Macos;
    }
    if is_termux {
        return SystemProfile::Termux;
    }
    match os {
        "windows" => SystemProfile::Windows,
        "macos" => SystemProfile::Macos,
        "linux" if is_asahi_linux => SystemProfile::Asahi,
        "linux" if is_arch_linux => SystemProfile::Arch,
        _ => SystemProfile::Unknown,
    }
}

fn apply_profile_policy(state: &mut AppState, profile: SystemProfile) {
    state.system_profile = profile;
    match profile {
        SystemProfile::Termux => apply_termux_policy(state),
        SystemProfile::Windows => apply_windows_policy(state),
        SystemProfile::Macos => apply_macos_policy(state),
        SystemProfile::Arch => apply_arch_policy(state),
        SystemProfile::Asahi => apply_asahi_policy(state),
        SystemProfile::Unknown => {}
    }
}

fn apply_termux_policy(state: &mut AppState) {
    state.enable.pkg = true;
    state.enable.npm = true;
    state.enable.cargo = true;
    state.enable.rustup = false;
}

fn apply_windows_policy(state: &mut AppState) {
    state.enable.npm = true;
    state.enable.cargo = true;
    state.enable.rustup = true;
    state.enable.scoop = true;
}

fn apply_macos_policy(state: &mut AppState) {
    state.enable.brew = true;
    state.enable.npm = true;
    state.enable.cargo = true;
    state.enable.rustup = true;
}

fn apply_arch_policy(state: &mut AppState) {
    state.enable.npm = true;
    state.enable.cargo = true;
    state.enable.rustup = true;
    state.enable.paru = true;
    state.enable.pacman = true;
    state.enable.flatpak = true;
}

fn apply_asahi_policy(state: &mut AppState) {
    state.enable.dnf = true;
    state.enable.npm = true;
    state.enable.cargo = true;
    state.enable.rustup = true;
    state.enable.flatpak = true;
}

pub fn interactive_terminal() -> bool {
    io::stdout().is_terminal() && io::stdin().is_terminal()
}

pub fn desktop_linux_session() -> bool {
    env::consts::OS == "linux"
        && [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_CURRENT_DESKTOP",
            "DESKTOP_SESSION",
        ]
        .iter()
        .any(|key| env::var_os(key).is_some_and(|value| !value.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::{apply_profile_policy, detect_profile, is_asahi_release, os_release_id};
    use crate::state::{AppState, SystemProfile, profile_name};

    #[test]
    fn macos_profile_takes_precedence_over_termux_markers() {
        assert_eq!(
            detect_profile("macos", true, false, false),
            SystemProfile::Macos
        );
    }

    #[test]
    fn recognizes_fedora_asahi_remix_release_id() {
        let release = "NAME=\"Fedora Linux Asahi Remix\"\nID=fedora-asahi-remix\nID_LIKE=fedora\n";

        assert_eq!(os_release_id(release), Some("fedora-asahi-remix"));
        assert!(is_asahi_release(release, b""));
        assert_eq!(
            detect_profile("linux", false, false, true),
            SystemProfile::Asahi
        );
    }

    #[test]
    fn generic_fedora_and_missing_release_ids_remain_unknown() {
        assert_eq!(os_release_id("ID=fedora\n"), Some("fedora"));
        assert!(!is_asahi_release("ID=fedora\n", b"other,platform\0"));
        assert!(!is_asahi_release("ID=other\n", b"apple,arm-platform\0"));
        assert!(!is_asahi_release(
            "NAME=Fedora Linux\n",
            b"apple,arm-platform\0"
        ));
        assert_eq!(os_release_id("NAME=Fedora Linux\n"), None);
        assert_eq!(
            detect_profile("linux", false, false, false),
            SystemProfile::Unknown
        );
    }

    #[test]
    fn recognizes_fedora_on_apple_silicon_as_asahi() {
        let compatible = b"apple,j416s\0apple,t6020\0apple,arm-platform\0";
        assert!(is_asahi_release("ID=fedora\n", compatible));
        assert!(!is_asahi_release(
            "ID=fedora\n",
            b"apple,arm-platform-extra\0"
        ));
    }

    #[test]
    fn asahi_policy_enables_its_supported_targets() {
        let mut state = AppState::default();

        apply_profile_policy(&mut state, SystemProfile::Asahi);

        assert_eq!(state.system_profile, SystemProfile::Asahi);
        assert_eq!(profile_name(state.system_profile), "asahi");
        assert!(state.enable.dnf);
        assert!(state.enable.npm);
        assert!(state.enable.cargo);
        assert!(state.enable.rustup);
        assert!(state.enable.flatpak);
        assert!(!state.enable.brew);
        assert!(!state.enable.paru);
        assert!(!state.enable.pacman);
        assert!(!state.enable.pkg);
    }

    #[test]
    fn profile_target_matrix_matches_documented_defaults() {
        use crate::state::{TARGET_IDS, target_enabled};

        for (profile, expected) in [
            (SystemProfile::Macos, vec!["brew", "npm", "cargo", "rustup"]),
            (
                SystemProfile::Windows,
                vec!["npm", "cargo", "rustup", "scoop"],
            ),
            (
                SystemProfile::Arch,
                vec!["npm", "cargo", "rustup", "paru", "flatpak", "pacman"],
            ),
            (
                SystemProfile::Asahi,
                vec!["npm", "cargo", "rustup", "flatpak", "dnf"],
            ),
            (SystemProfile::Termux, vec!["npm", "cargo", "pkg"]),
            (SystemProfile::Unknown, vec![]),
        ] {
            let mut state = AppState::default();
            apply_profile_policy(&mut state, profile);
            let actual: Vec<_> = TARGET_IDS
                .iter()
                .copied()
                .filter(|id| target_enabled(&state, id))
                .collect();
            assert_eq!(actual, expected, "{}", profile_name(profile));
        }
    }
}
