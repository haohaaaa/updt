# 更新目标 `DEV_GUIDE`

[仓库开发指南](../DEVELOPMENT.md) · [用户说明](../../README.md#supported-update-targets)

本维护范围涉及更新目标的启用、检查、状态汇总与升级，横跨多个平铺源码文件。修改本范围前先读本指南和受影响的规格。

## 相关资料

- [Homebrew 规格](homebrew-SPEC.md)：修改 Brew 的检查、升级命令或自更新 cask 处理时必读。
- [旧行为迁移记录](legacy-behavior-RESEARCH.md)：迁移其他目标的行为时查阅已发现的入口、证据及未确认事项。
- [用户说明](../../README.md#supported-update-targets)：查阅目标列表、平台默认值和运行要求。

## 代码与测试入口

| 工作范围 | 入口 |
| --- | --- |
| 目标 ID 与平台默认值 | `src/targets.rs`、`src/profile.rs` |
| 检查命令和输出解析 | `src/checks.rs`、`src/parse.rs` |
| 检查流程和超时 | `src/flow/check.rs` |
| 状态、显示名称和更新项 | `src/state.rs`、`src/state/target.rs` |
| 升级命令、顺序及失败处理 | `src/upgrade.rs` |
| CLI 与交互回归 | `tests/cli.rs`、`tests/cli_workflow.rs`、相关源码内测试 |

在仓库根目录运行 `cargo test --locked`、`cargo fmt --check` 和 `cargo clippy --all-targets --all-features --locked -- -D warnings`。对仅在特定系统运行的行为，还应在该平台验证；本机测试通过不能代表其他平台已验证。
