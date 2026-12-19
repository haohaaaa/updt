use std::io;

use crate::command::run_inherit;
use crate::flow::check::{cargo_binstall_missing, cargo_update_missing, run_checks_plain};
use crate::output::{err_text, print_exit_signal_message, print_section, warn_text};
use crate::profile::interactive_terminal;
use crate::selection::confirm_default_yes;
use crate::state::AppState;

async fn recheck_cargo_after_update_install(state: &mut AppState) {
    state.cargo.has_updates = false;
    state.cargo.check_failed = false;
    state.cargo.updater_installed = false;
    state.cargo.updatable_packages.clear();

    run_checks_plain(state, &["cargo".to_string()]).await;
}

pub async fn offer_install_cargo_update(state: &mut AppState) -> bool {
    if !interactive_terminal() || !cargo_update_missing(state).await {
        return true;
    }

    print_section("cargo-update");
    println!("未安装 cargo-install-update, 无法检查已安装 crate 更新.");
    match confirm_cargo_update_install_text().await {
        Some(true) => {}
        Some(false) => return true,
        None => return false,
    }

    crate::output::print_command("cargo install cargo-update");
    let install_result = run_inherit("cargo", &["install", "cargo-update"]).await;
    handle_cargo_update_install_text_result(state, install_result).await;
    true
}

pub async fn offer_install_cargo_binstall(state: &AppState) -> bool {
    if !interactive_terminal() || !cargo_binstall_missing(state).await {
        return true;
    }

    print_section("cargo-binstall");
    println!("未安装 cargo-binstall.");
    println!("建议安装它, 以便 cargo 管理的软件可优先使用预编译二进制快速安装或升级.");
    match confirm_cargo_binstall_install_text().await {
        Some(true) => {}
        Some(false) => return true,
        None => return false,
    }

    crate::output::print_command("cargo install cargo-binstall");
    match run_inherit("cargo", &["install", "cargo-binstall"]).await {
        Ok(true) => println!("[cargo] cargo-binstall 安装完成."),
        _ => println!("{}", err_text("[cargo] cargo-binstall 安装失败.")),
    }
    true
}

async fn confirm_cargo_update_install_text() -> Option<bool> {
    match confirm_default_yes("是否执行 cargo install cargo-update").await {
        Some(true) => Some(true),
        Some(false) => {
            println!("{}", warn_text("已跳过 cargo-update 安装."));
            Some(false)
        }
        None => interrupted_prompt(),
    }
}

async fn confirm_cargo_binstall_install_text() -> Option<bool> {
    match confirm_default_yes("是否执行 cargo install cargo-binstall").await {
        Some(true) => Some(true),
        Some(false) => {
            println!("{}", warn_text("已跳过 cargo-binstall 安装."));
            Some(false)
        }
        None => interrupted_prompt(),
    }
}

fn interrupted_prompt() -> Option<bool> {
    print_exit_signal_message();
    None
}

async fn handle_cargo_update_install_text_result(
    state: &mut AppState,
    install_result: io::Result<bool>,
) {
    if let Ok(true) = install_result {
        println!("[cargo] cargo-update 安装完成, 正在重新检查 cargo.");
        recheck_cargo_after_update_install(state).await;
        return;
    }
    state.cargo.check_failed = true;
    println!("{}", err_text("[cargo] cargo-update 安装失败."));
}
