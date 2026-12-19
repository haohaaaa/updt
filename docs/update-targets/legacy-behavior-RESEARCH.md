# 更新目标旧行为迁移记录

[更新目标指南](DEVELOPMENT.md) · [迁移方法](../meta/initial-setup.md#迁移旧模块行为)

## 当前范围与证据

截至本次整理，只有 [Homebrew 的非 greedy 策略](homebrew-SPEC.md)依据用户明确要求写入规格。以下内容是迁移线索，不代表已确认的新规格，也不表示相关平台已经过实机验证。

| 范围 | 现有资料与实现入口 | 下一步 |
| --- | --- | --- |
| 平台和目标 | README 的 Platform Defaults；`src/profile.rs`、`src/targets.rs` | 对照平台检测与测试，列出边界和无法识别平台的行为。 |
| 检查与超时 | README 的 Interactive Flow；`src/checks.rs`、`src/flow/check.rs` | 核对命令失败、超时、重试和非交互退出结果。 |
| 升级编排 | `src/upgrade.rs`；`tests/cli_workflow.rs` | 核对顺序、失败汇总、权限交互和平台差异。 |
| Windows 延迟更新和进程占用 | README 的 Interactive Flow；`src/upgrade.rs` 的 Windows 测试 | 整理两种 Scoop 安装范围、自更新、进程占用和失败分支的证据。 |
| CLI 与补全 | README 的 CLI Reference；`src/cli/`、`src/completion/`、`tests/cli.rs` | 核对参数、退出状态及不同 shell 的补全范围。 |

后续每次选定一个范围，先按给定条件、操作、可观察结果整理候选行为和源码或测试证据。对理由未知、与直觉不符或需要改变的行为，单独列出并请维护者分诊；经确认后再写入相应规格，补齐可复现的验收。
