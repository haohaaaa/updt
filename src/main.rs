use chrono::Local;
use crossterm::style::Color as TermColor;
use std::process;

mod checks;
mod cli;
mod command;
mod completion;
mod flow;
mod output;
mod parse;
mod profile;
mod selection;
mod state;
mod targets;
mod upgrade;

use crate::cli::{CliCommand, parse_cli};
use crate::completion::{install_fish_completion, print_completion};
use crate::flow::check::{
    any_check_failed, build_upgradable_targets, resolve_check_targets, run_checks_plain,
};
use crate::flow::interactive::{offer_install_cargo_binstall, offer_install_cargo_update};
use crate::output::{color_bold, ok_text, print_section, warn_text};
use crate::profile::{interactive_terminal, parse_profile};
use crate::selection::{
    confirm_retry_checks, print_pending_updates, resolve_cli_selection, select_targets,
};
use crate::state::{AppState, profile_name};
use crate::upgrade::upgrade_selected;

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    process::exit(run_app().await);
}

struct RunContext {
    state: AppState,
    requested_updates: Vec<String>,
    start_time: String,
}

async fn run_app() -> i32 {
    let cli = parse_cli();
    if let Some(code) = handle_completion_command(&cli) {
        return code;
    }

    let mut ctx = RunContext::new(requested_updates(&cli)).await;
    print_text_header(&ctx);
    run_checks_for_context(&mut ctx).await;
    retry_timed_out_checks(&mut ctx.state).await;
    let cargo_was_timed_out = ctx
        .state
        .timed_out_checks
        .iter()
        .any(|target| target == "cargo");
    if !offer_install_cargo_update(&mut ctx.state).await {
        return interrupted_exit_code(&ctx.state);
    }
    if !cargo_was_timed_out
        && ctx
            .state
            .timed_out_checks
            .iter()
            .any(|target| target == "cargo")
    {
        retry_timed_out_checks(&mut ctx.state).await;
    }
    if !offer_install_cargo_binstall(&ctx.state).await {
        return interrupted_exit_code(&ctx.state);
    }
    finish_after_checks(&mut ctx).await
}

fn interrupted_exit_code(state: &AppState) -> i32 {
    i32::from(any_check_failed(state) || !state.timed_out_checks.is_empty())
}

async fn retry_timed_out_checks(state: &mut AppState) {
    while !state.timed_out_checks.is_empty() && interactive_terminal() {
        let labels = state
            .timed_out_checks
            .iter()
            .map(|target| crate::state::target_label(target))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "{}",
            warn_text(&format!("以下目标检查超时，更新状态未知: {labels}"))
        );
        if !confirm_retry_checks().await {
            break;
        }
        let targets = state.timed_out_checks.clone();
        run_checks_plain(state, &targets).await;
    }
}

impl RunContext {
    async fn new(requested_updates: Vec<String>) -> Self {
        let mut state = AppState::default();
        parse_profile(&mut state).await;
        let start_time = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        Self {
            state,
            requested_updates,
            start_time,
        }
    }
}

fn handle_completion_command(cli: &CliCommand) -> Option<i32> {
    if let CliCommand::Completions(shell) = cli {
        return Some(match print_completion(*shell) {
            Ok(()) => 0,
            Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => 0,
            Err(err) => {
                eprintln!("[completions] 输出失败: {err}");
                1
            }
        });
    }
    if !matches!(cli, CliCommand::Fish) {
        return None;
    }
    Some(match install_fish_completion() {
        Ok(path) => {
            println!("fish completion 已写入: {}", path.display());
            0
        }
        Err(err) => {
            eprintln!("[fish] 写入失败: {err}");
            1
        }
    })
}

fn requested_updates(cli: &CliCommand) -> Vec<String> {
    match cli {
        CliCommand::Update(v) => v.clone(),
        _ => Vec::new(),
    }
}

async fn upgrade_exit_code(state: &AppState, selected_targets: &[String]) -> i32 {
    if upgrade_selected(state, selected_targets).await {
        0
    } else {
        1
    }
}

fn print_text_header(ctx: &RunContext) {
    print_section("检查可升级项");
    println!(
        "{}: {}",
        color_bold("开始时间", TermColor::Blue),
        ctx.start_time
    );
    println!(
        "{}: {}",
        color_bold("系统策略", TermColor::Blue),
        profile_name(ctx.state.system_profile)
    );
}

async fn run_checks_for_context(ctx: &mut RunContext) {
    let targets = resolve_check_targets(&ctx.state, &ctx.requested_updates);
    run_checks_plain(&mut ctx.state, &targets).await;
}

async fn finish_after_checks(ctx: &mut RunContext) -> i32 {
    let upgradable_targets = build_upgradable_targets(&ctx.state);

    if upgradable_targets.is_empty() {
        return no_upgrades_exit_code(&ctx.state);
    }

    if any_check_failed(&ctx.state) || !ctx.state.timed_out_checks.is_empty() {
        println!(
            "{}",
            warn_text("部分目标检查失败或超时，以下仅包含已检测到的更新；详情见上方日志.")
        );
    }
    print_pending_updates(&ctx.state, &upgradable_targets);
    if ctx.requested_updates.is_empty() {
        print_section("选择要升级的目标");
    }
    let selected_targets = select_after_checks(ctx, &upgradable_targets).await;
    let code = selected_upgrade_exit_code(&ctx.state, &selected_targets).await;
    if any_check_failed(&ctx.state) || !ctx.state.timed_out_checks.is_empty() {
        1
    } else {
        code
    }
}

fn no_upgrades_exit_code(state: &AppState) -> i32 {
    print_section("汇总");
    if any_check_failed(state) || !state.timed_out_checks.is_empty() {
        println!(
            "{}",
            warn_text("没有检测到可升级项，但部分检查失败或超时，更新状态未知.")
        );
        1
    } else {
        println!("{}", ok_text("没有可升级项."));
        0
    }
}

async fn select_after_checks(ctx: &RunContext, upgradable_targets: &[String]) -> Vec<String> {
    if !ctx.requested_updates.is_empty() {
        let requested: Vec<String> = ctx
            .requested_updates
            .iter()
            .filter(|target| {
                if ctx.state.timed_out_checks.contains(target) {
                    println!(
                        "[cli] {} 检查超时，更新状态未知，已跳过.",
                        crate::state::target_label(target)
                    );
                    false
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        return resolve_cli_selection(&requested, upgradable_targets);
    }
    select_targets(&ctx.state, upgradable_targets).await
}

async fn selected_upgrade_exit_code(state: &AppState, selected_targets: &[String]) -> i32 {
    if selected_targets.is_empty() {
        println!("{}", warn_text("未选择任何升级项, 已退出."));
        return 0;
    }

    upgrade_exit_code(state, selected_targets).await
}

#[cfg(test)]
mod tests {
    use super::{AppState, RunContext, finish_after_checks, interrupted_exit_code};

    #[test]
    fn interrupted_exit_preserves_failure_and_timeout_status() {
        let mut state = AppState::default();
        assert_eq!(interrupted_exit_code(&state), 0);
        state.timed_out_checks.push("brew".into());
        assert_eq!(interrupted_exit_code(&state), 1);
        state.timed_out_checks.clear();
        state.brew.check_failed = true;
        assert_eq!(interrupted_exit_code(&state), 1);
    }

    #[tokio::test]
    async fn check_failure_returns_nonzero_even_when_no_update_is_selected() {
        let mut state = AppState::default();
        state.brew.check_failed = true;
        state.npm.has_updates = true;
        let mut context = RunContext {
            state,
            requested_updates: vec!["brew".into()],
            start_time: String::new(),
        };
        assert_eq!(finish_after_checks(&mut context).await, 1);
    }

    #[tokio::test]
    async fn no_updates_and_no_failures_returns_zero() {
        let mut context = RunContext {
            state: AppState::default(),
            requested_updates: vec!["npm".into()],
            start_time: String::new(),
        };
        assert_eq!(finish_after_checks(&mut context).await, 0);
    }
}
