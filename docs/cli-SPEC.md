# 命令行入口 `SPEC`

[开发指南](DEVELOPMENT.md) · [用户说明](../README.md#cli-reference)

## 范围

本规格记录 README 已公开的通用命令入口；平台专属目标及完整退出状态另行迁移。目标检查失败的退出状态见[检查失败规格](update-targets/check-failure-SPEC.md)。

## 命令与验收

- `updt --version` 输出程序版本；`updt --help` 显示命令帮助。
- 不带子命令运行时进入检查、选择和升级流程。
- `updt update npm cargo` 和 `updt update npm,cargo` 接受空格或逗号分隔的目标，不打开交互选择器。
- 显式目标重复出现时只检查和升级一次；没有检测到更新或当前平台不支持的目标会跳过。
- 默认流程检测到更新时，标准输入、输出及错误输出均为终端，才使用默认全选的交互选择器；其中任一被重定向时逐项询问，空输入默认同意。
- `updt fish` 安装 fish 补全；`updt completions <shell>` 将所选 shell 的补全脚本写到标准输出。支持 `bash`、`elvish`、`fish`、`powershell` 和 `zsh`。
- 补全从公开 CLI 定义生成。Bash、fish 和 Zsh 提供目标及 shell 值候选；Elvish 和 PowerShell 的静态补全提供命令和选项名。`completions_cover_public_commands_and_flags_in_each_shell` 验证各 shell 的范围。
- 缺少必填参数或输入不支持的目标或 shell 时，在检查更新前拒绝输入并返回状态码 2，不向标准输出写内容。
- 检查均未失败或超时，且用户在交互选择器中按 Esc 或 Ctrl+C 取消时，不执行升级并返回状态码 0。
- 逐项确认时遇到输入结束（EOF），取消此前选择；检查均未失败或超时时返回状态码 0。`redirected_input_eof_cancels_previous_selections` 验证此前选择被取消。

`repeated_requested_target_is_checked_and_upgraded_once` 使用假 Brew 验证重复目标；`inline_selection_supports_arrows_space_and_enter_without_clearing_history`、`redirected_input_uses_line_prompts_and_accepts_the_default` 和 `redirected_stderr_uses_sequential_selection` 验证选择方式。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "cli.cancel-selection",
      "title": "在隔离伪终端验收 Esc 和 Ctrl+C 取消选择",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "UPDT_INSTALL_FISH_COMPLETION=0 cargo test --locked --test cli_workflow cancelling_selection_does_not_upgrade_and_exits_successfully",
        "verifiedAt": "2026-12-19"
      }
    }
  ]
}
```

## fish 安装与刷新

`updt fish` 和 macOS 原生 Cargo 构建使用相同的生成脚本和安装路径。优先使用绝对路径的 `XDG_CONFIG_HOME`，否则使用绝对路径的 `HOME`（若 `HOME` 为空或不存在则使用 `USERPROFILE`）下的 `.config`，再附加 `fish/completions/updt.fish`。没有可用的绝对路径时报错。目录不存在时创建；已有文件内容不同时直接覆盖，内容相同时无需改写。此行为用于刷新 updt 自己的补全文件。

macOS 原生构建默认自动安装，`UPDT_INSTALL_FISH_COMPLETION=0` 可禁用；交叉编译不自动安装。自动安装失败只发出构建警告，不阻止构建；`updt fish` 写入失败返回非零。Linux 和 Windows 特有的构建策略另见[路线图](update-targets/macos-ROADMAP.md#其他平台待规划)。

验收入口为 `cargo test --locked`（包含参数分隔符及安装路径单元测试）以及 CLI 和交互集成测试。`fish_installs_and_refreshes_generated_completion_in_isolated_config` 使用隔离配置目录验证显式安装和刷新。`fish_build` 单独构建隔离副本，再使用模拟的 Cargo 构建环境执行构建脚本，验证原生安装、禁用、交叉编译判断和写入失败警告；它不实际交叉编译。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "cli.fish-build-install",
      "title": "在隔离配置目录验收 macOS 构建时补全安装、禁用和写入失败",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "UPDT_INSTALL_FISH_COMPLETION=0 cargo test --locked --test fish_build -- --ignored",
        "verifiedAt": "2026-12-19"
      }
    }
  ]
}
```
