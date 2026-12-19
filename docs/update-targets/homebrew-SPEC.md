# Homebrew 检查与升级 `SPEC`

[更新目标指南](DEVELOPMENT.md) · [用户说明](../../README.md#supported-update-targets)

## 范围

本规格记录已确认的 Homebrew `--greedy` 策略和检查结果的必要结构。其他行为尚未在本规格中约定，不应据此推断为已确认。

## 检查与升级使用默认范围

检查 Homebrew 更新时，`updt` 调用 `brew outdated --json=v2`；升级 Homebrew 时，先调用 `brew update --quiet`，成功后调用 `brew upgrade`。这两个检查与升级命令均不传入 `--greedy`。

此策略让 Homebrew 默认跳过标记为自行更新的 cask，避免应用已自行更新后，`updt` 再因 Homebrew 安装记录滞后而重复下载安装。用户仍可在 `updt` 之外自行运行 `brew upgrade --greedy`。例如 VS Code、ChatGPT 和 Antigravity 若被 Homebrew 标记为自行更新，通常由应用自身更新；`updt` 不主动将它们纳入 greedy 检查和升级。实际范围还受 Homebrew 版本、cask 元数据和环境变量影响。

检查标准输出必须是完整的 JSON 对象，不能夹杂日志；标准错误中的警告不影响解析。JSON 对象必须包含 `formulae` 和 `casks` 两个数组，每个条目必须有字符串类型的 `name`；输出无效、缺少任一数组、字段类型错误或条目缺少字符串名称时，视为检查失败，返回非零且不执行 Brew 升级，避免错误地报告没有更新。

## 验收

- 给定可执行的 `brew`，检查时调用 `outdated --json=v2`，不传 `--greedy`。
- 给定 `brew update --quiet` 成功，升级时随后调用 `upgrade`，不传 `--greedy`。
- 给定 `brew update --quiet` 失败，不继续调用 `brew upgrade`。
- 给定 `brew upgrade` 失败，显示升级失败并返回非零。
- 给定 Brew 输出的 JSON 缺少必要数组、字段类型错误或条目缺少字符串名称，报告检查失败，返回非零且不运行升级。
- 标准输出夹杂日志时检查失败；标准输出为有效 JSON 且标准错误有警告时仍可正常升级。

自动化验收使用独立的假 Brew 进程，不运行真实升级。测试在 macOS 上执行，其他平台跳过，因为 Brew 目标仅在 macOS 策略下启用。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "homebrew.non-greedy-commands",
      "title": "用隔离的假 Brew 验证检查、升级和 update 失败分支",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "cargo test --locked --test homebrew",
        "verifiedAt": "2026-12-19"
      }
    }
  ]
}
```
