# 项目范围 `SPEC`

[开发指南](DEVELOPMENT.md) · [用户说明](../README.md)

`updt` 是命令行更新协调器：检查当前平台启用的软件包管理器，展示检测到的更新，由用户选择目标，再调用对应工具执行升级。它不替代包管理器，也不维护自己的软件包数据库。

公开命令、参数、选择和补全见[命令行规格](cli-SPEC.md)；目标的检查、升级和状态汇总见[更新目标指南](update-targets/DEVELOPMENT.md)。检查失败时的跨目标退出行为以[检查失败规格](update-targets/check-failure-SPEC.md)为准。macOS 默认目标和顺序见 [macOS 规格](update-targets/macos-SPEC.md)，npm、Cargo 和 rustup 的共享行为见[共享目标规格](update-targets/shared-SPEC.md)。

Windows 和 Linux 的平台专属策略仍由现有实现及用户说明维护，后续迁移范围记录在[路线图](update-targets/macos-ROADMAP.md#其他平台待规划)，不能将本次 macOS 验收推广为其他平台验收。

整体验收使用[开发指南](DEVELOPMENT.md#开发与验证)中的 Rust 检查和[文档工具](DEVELOPMENT.md#文档工具)。平台专属行为需要对应平台的验证；测试使用隔离的假包管理器，避免执行真实升级。
