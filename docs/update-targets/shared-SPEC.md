# 共享更新目标 `SPEC`

[更新目标指南](DEVELOPMENT.md) · [用户说明](../../README.md#supported-update-targets) · [待确认行为](legacy-behavior-RESEARCH.md#macos-与共享流程候选验收矩阵)

本规格覆盖 npm、Cargo 和 rustup 已公开的共享行为，以及维护者明确确认的检查失败边界。平台专属策略以相应平台规格为准；Linux 和 Windows 的专属行为暂在[路线图](macos-ROADMAP.md#其他平台待规划)。

## npm

检查全局包；检测到可升级项且选中 npm 时调用 `npm update -g --prefer-online`。检查返回退出码 0 时视为没有更新，无需解析输出；返回退出码 1 时标准输出必须是完整 JSON 对象，异常结果遵循[检查失败规格](check-failure-SPEC.md)。标准错误中的警告不影响有效标准输出的解析。

验收：macOS 的 `npm_exit_zero_without_json_reports_no_updates`、`npm_valid_json_with_stderr_warning_still_upgrades`、`npm_non_object_json_is_a_check_failure` 和 `npm_stdout_with_log_and_json_is_a_check_failure` 使用假 npm；`npm_and_rustup_upgrade_failures_return_nonzero` 验证升级命令失败的退出状态。测试不会更新真实包。

## Cargo

检查 cargo 安装的 crate 需要 `cargo-install-update`。缺少该工具时跳过检查，非交互模式不自动安装，仅因跳过不返回非零。即使命令成功退出，检查输出完全为空，或仅有日志而没有包列表表头或有效包行，也视为检查失败；输出中不认识的行同样视为检查失败，以免输出格式变化时漏报更新。已知的表头、空行、registry 更新提示及 `warning:` 警告不属于未知行；仅有有效表头的空包列表是成功结果。

Cargo 升级进程启动后失败时尝试使用 Cargo 本地编译重试，包括 updt 自身的更新；如果 cargo-update 进程无法启动，直接报告失败，不执行重试。在 macOS 上，其他 Cargo 包批量升级；updt 自身在其他选中目标完成后单独更新。

在交互终端，如果缺少 cargo-update，提示安装，空输入默认同意；安装成功后重新检查 Cargo，安装失败标记检查失败。如果缺少 cargo-binstall，同样提示安装且空输入默认同意；安装失败只提示，不单独改变整体退出码。非交互运行不显示这些安装提示，也不自动安装。

验收：`missing_cargo_update_does_not_install_in_noninteractive_mode`、`cargo_empty_check_output_fails_without_upgrading`、`cargo_log_only_check_output_fails_without_upgrading`、`cargo_unknown_check_output_fails_without_upgrading`、`cargo_update_failure_retries_with_local_compilation`、`cargo_update_retry_failure_returns_nonzero` 和 `cargo_updater_spawn_failure_does_not_retry` 使用隔离命令；`interactive_cargo_tool_installation_and_failure_paths` 使用隔离伪终端验证默认同意、安装后重查和两个工具安装失败的处理。2026-12-19 也用本机 cargo-update 22.1.7 的只读 `--list` 输出核对了当前正常表格格式；使用隔离的空 Cargo 目录时，它输出表头并以状态码 0 退出。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "shared.cargo-interactive-install",
      "title": "用隔离伪终端验收 cargo-update 和 cargo-binstall 的安装提示、重查与失败处理",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "UPDT_INSTALL_FISH_COMPLETION=0 cargo test --locked --test cli_workflow interactive_cargo_tool_installation_and_failure_paths",
        "verifiedAt": "2026-12-19"
      }
    }
  ]
}
```

## rustup

更新 Rust 工具链时，不执行 rustup 自身更新。macOS 检查和升级分别调用 `rustup check --no-self-update` 和 `rustup update --no-self-update`。检查退出码 0 表示没有更新；退出码 100 时根据输出判断更新，过滤 `旧版本 -> 新版本` 相同的行，过滤后没有内容则视为没有更新；其他退出码视为检查失败。

验收：macOS 的 `rustup_checks_and_updates_without_self_update`、`rustup_unexpected_check_status_does_not_run_upgrade` 和 `npm_and_rustup_upgrade_failures_return_nonzero` 使用假 rustup 验证命令参数、检查失败和升级失败；`record_rustup_status_filters_identical_updates` 验证相同版本行的过滤。
