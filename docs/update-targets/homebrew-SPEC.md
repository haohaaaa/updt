# Homebrew 检查与升级 `SPEC`

[更新目标指南](DEVELOPMENT.md) · [用户说明](../../README.md#supported-update-targets)

## 范围

本规格记录已确认的 Homebrew `--greedy` 策略。Homebrew 的其他行为尚未在本规格中约定，不应据此推断为已确认。

## 检查与升级使用默认范围

检查 Homebrew 更新时，`updt` 调用 `brew outdated --json=v2`；升级 Homebrew 时，先调用 `brew update --quiet`，成功后调用 `brew upgrade`。这两个检查与升级命令均不传入 `--greedy`。

此策略让 Homebrew 默认跳过标记为自行更新的 cask，避免应用已自行更新后，`updt` 再因 Homebrew 安装记录滞后而重复下载安装。用户仍可在 `updt` 之外自行运行 `brew upgrade --greedy`。例如 VS Code、ChatGPT 和 Antigravity 若被 Homebrew 标记为自行更新，通常由应用自身更新；`updt` 不主动将它们纳入 greedy 检查和升级。实际范围还受 Homebrew 版本、cask 元数据和环境变量影响。

## 验收

- 给定可执行的 `brew`，检查时调用 `outdated --json=v2`，不传 `--greedy`。
- 给定 `brew update --quiet` 成功，升级时随后调用 `upgrade`，不传 `--greedy`。
- 给定 `brew update --quiet` 失败，不继续调用 `brew upgrade`。

当前实现分别位于 `src/checks.rs` 的 `load_brew_outdated_json` 和 `src/upgrade.rs` 的 `upgrade_brew`。仓库尚无覆盖上述命令与失败分支的自动化验收；后续补充隔离的假 Brew 进程测试，避免运行真实升级。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "homebrew.non-greedy-commands",
      "title": "用隔离的假 Brew 验证检查、升级和 update 失败分支",
      "status": "todo"
    }
  ]
}
```
