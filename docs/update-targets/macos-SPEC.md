# macOS 更新目标 `SPEC`

[更新目标指南](DEVELOPMENT.md) · [用户说明](../../README.md#platform-defaults)

## 默认目标

macOS 始终使用 macOS 配置，即使环境变量 `PREFIX` 包含 `com.termux`。该配置默认启用 `brew`、`npm`、`cargo` 和 `rustup`。检查时，目标对应命令不存在则跳过该目标；跳过不等于发现更新。Cargo 包检查还需要 `cargo-install-update`，缺少时跳过该检查，非交互运行不自动安装，且仅因缺少该工具不会令退出状态变为非零。

选中的目标依次按 Brew、npm、Cargo、rustup 的固定顺序升级，不受命令行输入顺序影响；Cargo 管理的 updt 自身在其他目标完成后单独更新。一个目标升级失败时继续执行其余选中目标，最终汇总失败并返回非零。

Homebrew 的范围见[Homebrew 规格](homebrew-SPEC.md)，npm、Cargo、rustup 见[共享更新目标规格](shared-SPEC.md)，共享检查失败与退出行为见[检查失败规格](check-failure-SPEC.md)。

## 验收

`profile_target_matrix_matches_documented_defaults` 验证默认目标；`macos_profile_is_not_overridden_by_termux_prefix` 在 macOS 使用假 Brew 验证 `PREFIX` 不改变策略；`missing_macos_target_commands_are_skipped` 和 `missing_cargo_update_does_not_install_in_noninteractive_mode` 使用隔离 PATH 验证缺失命令与缺少 cargo-update 的非交互行为。`macos_targets_follow_fixed_upgrade_order` 验证固定次序，`failed_brew_upgrade_does_not_prevent_npm_upgrade` 验证失败后继续执行并返回非零，`cargo_self_update_follows_other_selected_targets` 使用假 Cargo 和 rustup 验证自身升级在其他选中目标之后。
