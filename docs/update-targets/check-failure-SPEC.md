# 检查失败与退出状态 `SPEC`

[更新目标指南](DEVELOPMENT.md)

## 规则

只要最终仍有目标检查失败，`updt` 返回非零退出状态，即使其他已检测到的更新成功升级。检查失败不会阻止用户选择并升级其他可用目标。重试后是否仍失败以最终状态为准；未解决的检查超时同样返回非零状态。

检查任务异常终止时同样视为检查失败。已存在检查失败或超时时，即使用户随后在 Cargo 工具安装提示处结束输入，程序也返回非零；没有检查失败或超时的情况下，结束输入仍按取消处理。否则提前退出会掩盖不完整的检查结果。

目标检查并行进行，每个目标每次检查限时 60 秒；超时目标的更新状态标为未知，不阻塞其他检查。交互终端可选择重试所有超时目标，重试仍使用同一时限；非交互运行不提示重试。该时限不用于升级。重试完成后清除该目标的超时状态，若重试仍失败则按失败状态处理。

例如，Brew 检查失败而 npm 检测到更新时，程序提示检查结果可能不完整，仍可执行 npm 升级；即使 npm 升级成功，进程仍返回非零状态。这样脚本能够识别检查结果不完整，同时不会失去执行其他更新的机会。此前将成功升级当作整体成功会掩盖检查失败。

npm 检查返回退出码 1 时，标准输出去除首尾空白后必须是完整的 JSON 对象；数组、无效 JSON 或混有日志的输出均视为检查失败，不能从中截取对象作为更新列表。标准错误中的警告不改变此判断。例如标准输出为 `[{"example":{}}]` 或日志加 JSON 对象时，不会触发 npm 升级，进程返回非零状态。

## 验收

使用假 Brew 和 npm，令 Brew 检查失败、npm 有更新且升级成功，确认 npm 确实执行升级，提示检查不完整且进程返回非零状态。相关集成测试在 macOS 执行；`cancelling_selection_preserves_check_failure` 和 `interactive_cargo_tool_installation_and_failure_paths` 分别验证检查失败后取消选择和结束安装提示仍返回非零，`worker_panic_records_check_failure` 验证检查任务异常。`timeout_does_not_block_other_results_and_retry_clears_it` 验证超时不阻塞其他结果且成功重试清除超时。`timed_out_brew_check_returns_nonzero_without_upgrading` 单独运行真实 60 秒超时并确认未执行升级；`timed_out_check_can_be_retried_interactively` 使用伪终端验证真实超时后选择重试并成功退出。

<!-- spec-tasks -->
```json
{
  "tasks": [
    {
      "id": "checks.actual-timeout",
      "title": "验收实际 60 秒检查超时后的退出状态",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "UPDT_INSTALL_FISH_COMPLETION=0 cargo test --locked --test homebrew timed_out_brew_check_returns_nonzero_without_upgrading -- --ignored",
        "verifiedAt": "2026-12-19"
      }
    },
    {
      "id": "checks.interactive-retry",
      "title": "用隔离伪终端验收超时后的交互重试",
      "status": "done",
      "verification": {
        "kind": "automated",
        "result": "passed",
        "command": "UPDT_INSTALL_FISH_COMPLETION=0 cargo test --locked --test cli_workflow timed_out_check_can_be_retried_interactively -- --ignored",
        "verifiedAt": "2026-12-19"
      }
    }
  ]
}
```
