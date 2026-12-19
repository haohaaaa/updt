# 更新目标旧行为迁移记录

[更新目标指南](DEVELOPMENT.md) · [迁移方法](../meta/initial-setup.md#迁移旧模块行为)

## 当前范围与证据

截至本次整理，[Homebrew 的非 greedy 策略](homebrew-SPEC.md)和[检查失败退出状态](check-failure-SPEC.md)已依据用户明确要求写入规格。以下内容是迁移线索，不代表已确认的新规格，也不表示相关平台已经过实机验证。

| 范围 | 现有资料与实现入口 | 下一步 |
| --- | --- | --- |
| 平台和目标 | README 的 Platform Defaults；`src/profile.rs`、`src/targets.rs` | 对照平台检测与测试，列出边界和无法识别平台的行为。 |
| 检查与超时 | README 的 Interactive Flow；`src/checks.rs`、`src/flow/check.rs` | 核对命令失败、超时、重试和非交互退出结果。 |
| 升级编排 | `src/upgrade.rs`；`tests/cli_workflow.rs` | 核对顺序、失败汇总、权限交互和平台差异。 |
| Windows 延迟更新和进程占用 | README 的 Interactive Flow；`src/upgrade.rs` 的 Windows 测试 | 整理两种 Scoop 安装范围、自更新、进程占用和失败分支的证据。 |
| CLI 与补全 | README 的 CLI Reference；`src/cli/`、`src/completion/`、`tests/cli.rs` | 核对参数、退出状态及不同 shell 的补全范围。 |

后续每次选定一个范围，先按给定条件、操作、可观察结果整理候选行为和源码或测试证据。对理由未知、与直觉不符或需要改变的行为，单独列出并请维护者分诊；经确认后再写入相应规格，补齐可复现的验收。

## Homebrew 失败提示的观察

2026-12-19，依据 `src/checks.rs`、`src/upgrade.rs` 和 `src/main.rs` 阅读现有实现：检查命令失败、缺少 JSON 或 JSON 无法解析时分别记录检查失败；升级前的 `brew update` 失败和 `brew upgrade` 失败也分别输出失败提示。无检测到更新且检查失败时程序返回非零状态。这些提示的具体文案和其余跨目标退出行为尚未由维护者确认为规格，本次未改变实现，也未将其作为长期契约。

## CLI 迁移候选

2026-12-19，核对 `src/cli/definition.rs`、`src/targets.rs`、`tests/cli.rs` 和 README：当前公开入口包括默认流程、`update`、`fish`、`completions`、帮助和版本。`update` 至少需要一个目标，可用空格或逗号分隔；不认识的目标在检查前以状态码 2 拒绝。补全支持 bash、elvish、fish、powershell 和 zsh；现有测试检查命令名称及部分补全内容。

本节最初列出的重复目标、目标顺序、禁用目标、空值和检查失败退出状态，已有部分经维护者确认；现行约定分别见[命令行规格](../cli-SPEC.md)、[macOS 规格](macos-SPEC.md)和[检查失败规格](check-failure-SPEC.md)。参数解析失败与更新流程的退出状态仍应分别判断。

进一步核对发现：显式目标在检查调度和选择阶段均按首次出现去重（`src/flow/check.rs`、`src/selection.rs`），但检查任务并行运行，不能据此推断实际完成或升级顺序。`update` 缺少目标、未知目标及逗号分隔中的空目标均被解析器拒绝；`tests/cli.rs` 覆盖状态码 2 和无标准输出。最终仍有检查失败或超时时，即使其他更新成功也返回非零；维护者确认的约定和验收见[检查失败规格](check-failure-SPEC.md)。

早期实现中，有其他可升级目标时，检查失败只显示警告，若选中的升级全部成功且没有检查超时，可能返回 0；未解决的检查超时则返回 1。这个差异可能影响依赖退出码的脚本。升级遍历内置目标列表而非按用户输入顺序执行，Arch Linux 的 pacman 有特殊位置，Windows 还有延迟任务；完整顺序及失败后是否继续仍需按平台验证。

隔离复现曾显示检查失败而其他升级成功时返回 0。维护者随后确认统一返回非零；新约定和验收见[检查失败退出状态规格](check-failure-SPEC.md)。

## 平台策略候选

`src/profile.rs` 原先让 Termux 检测优先于操作系统类型；维护者现已确认 macOS 必须优先，代码和 [macOS 规格](macos-SPEC.md)已更新。Linux 上 Asahi 优先于 Arch。Fedora 的 Asahi 判定接受明确的 `fedora-asahi-remix` ID，或 `fedora` ID 加设备树中的 `apple,arm-platform`。普通 Fedora 和未识别系统使用 Unknown 策略。README 所列六类默认目标由 `profile_target_matrix_matches_documented_defaults` 在纯状态下验证；这不验证各平台的系统文件探测，也不表示已在各平台实机运行。Linux 和 Windows 的平台细节仍留待后续迁移。

## npm 检查候选

`src/checks.rs` 调用 `npm outdated --json --global --prefer-online`：退出 0 被视为没有更新，退出 1 时解析 JSON 对象的键为包名，其他退出码和找不到有效对象时视为检查失败。旧实现通过 `first_json_payload` 截取第一个对象，可能误用数组或日志中的对象；维护者确认后现已改为要求标准输出是完整对象。`src/upgrade.rs` 以 `npm update -g --prefer-online` 升级，异常输出与混合失败均有 macOS 隔离测试。

维护者确认：退出码为 1 时标准输出必须是完整 JSON 对象；非对象 JSON 和夹杂日志均报告检查失败并返回非零。具体契约见[检查失败规格](check-failure-SPEC.md)。

## fish 补全候选

`build.rs` 在原生 macOS 或 Linux 构建、且 `UPDT_INSTALL_FISH_COMPLETION` 不为 `0` 时安装补全；`updt fish` 也调用相同安装函数。维护者说明没有手工维护该文件，并确认保留刷新时覆盖现有文件的行为；契约见[命令行规格](../cli-SPEC.md#fish-安装与刷新)。

## Cargo 与 rustup 测试证据

macOS 的 `tests/homebrew.rs` 使用独立 PATH 和假命令：验证普通 Cargo 包失败后以指定 Cargo 重试、重试再次失败返回非零、`updt` 自身排在其他 Cargo 包之后、非交互模式缺少 cargo-update 时不安装，以及 rustup 检查和升级均带 `--no-self-update`。`tests/cli_workflow.rs` 已使用隔离伪终端覆盖交互安装提示及主要失败分支。这些测试不执行真实更新；真实包管理器的升级结果不能由假命令测试证明。构建脚本可自动安装 fish 补全，需完全隔离构建副作用时，应在运行 Cargo 前设置 `UPDT_INSTALL_FISH_COMPLETION=0`。

## macOS 与共享流程候选验收矩阵

以下按 2026-12-19 源码整理，尚未因存在实现就视为维护者确认。对应入口可复现的场景由 `tests/homebrew.rs` 使用假命令覆盖；未注明测试的条目仍需补验收。

| 给定条件 | 操作和当前观察 | 依据与缺口 |
| --- | --- | --- |
| macOS，包含带 Termux 标记的环境 | 默认启用 Brew、npm、Cargo、rustup；对应命令不存在时跳过 | `src/profile.rs`、`src/checks.rs`；维护者确认 macOS 优先，默认目标有状态测试，命令缺失和带标记的环境有隔离验收。 |
| Brew 有可升级项 | 检查 `brew outdated --json=v2`；升级时先 `brew update --quiet`，成功后才 `brew upgrade` | 非 greedy 与 update 失败处理已确认并有假命令测试；缺少必要数组时应检查失败，见 Homebrew 规格。 |
| npm 检查退出 0 / 1 / 其他值 | 0 当作无更新；1 从完整输出对象读取包名；其他值为检查失败 | `src/checks.rs`；非对象 JSON、混合日志失败及退出 0 无需解析已确认，均有隔离验收。 |
| cargo-update 不存在 | 检查跳过；交互终端可提示安装，非交互不安装 | `src/flow/interactive.rs`，非交互和交互安装成功、失败、重查均有隔离测试。 |
| Cargo 检测到更新 | 通过 `cargo-install-update install-update --locked --list` 检查，按包执行更新；失败时指定 Cargo 编译重试，updt 自身最后更新 | `src/command.rs`、`src/upgrade.rs`；维护者确认子进程无法启动时直接失败、不重试，隔离测试覆盖该分支。 |
| rustup 检查退出 0 / 100 / 其他值 | 0 为最新；100 根据输出确定更新，过滤版本相同的更新行；其他值为检查失败；升级使用 `rustup update --no-self-update` | `src/checks.rs`、`src/upgrade.rs`；参数和非零失败分支有假命令测试，状态解释有单元测试。 |
| 一个目标升级失败，其他目标也被选中 | 继续执行其余目标，汇总失败并返回非零 | 维护者已确认，假 Brew 失败、npm 成功的跨目标测试覆盖该情况。macOS 顺序为 Brew、npm、Cargo、rustup，updt 自身最后执行；输入顺序不决定执行顺序。 |
| 不指定目标且存在更新 | 输出更新清单；标准输入、输出和错误输出均为终端时使用多选，否则逐项确认 | `src/selection.rs`；维护者已确认错误输出非终端时逐项确认，且检查无失败时 Esc、Ctrl+C 和 EOF 取消返回 0；这些分支均有测试。 |
| 显式指定重复目标 | 检查和选择按首次出现去重，只升级检测到更新的目标 | `src/flow/check.rs`、`src/selection.rs`；选择去重有单元测试，完整命令路径有假 Brew 验收。 |
| `updt fish` 的配置目录已有不同内容 | 将生成的补全写到目标路径，覆盖现有内容 | `src/completion/install.rs`；维护者已确认，隔离文件测试覆盖。 |

构建脚本的自动安装与 `updt fish` 共用安装函数，但测试命令应设置 `UPDT_INSTALL_FISH_COMPLETION=0` 避免影响用户配置；单独验收构建副作用时使用隔离的 HOME 和 XDG 配置目录。
