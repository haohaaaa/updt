# 仓库的 `DEV_GUIDE`

[项目说明](../README.md) · [贡献指南](../CONTRIBUTING.md) · [仓库入口](../AGENTS.md) · [文档架构](meta/document-architecture.md)

`updt` 是单个 Rust crate。`src/` 包含命令行入口、更新检查、选择和升级流程；`tests/` 包含集成测试；`build.rs` 生成命令补全。面向使用者的命令、平台范围和行为说明以 [README](../README.md) 为入口。

项目边界、跨模块契约和整体验收入口见[项目范围规格](project-SPEC.md)。

## 按任务查阅

- 修改更新目标的检查、升级或平台策略时，先阅读[更新目标 `DEV_GUIDE`](update-targets/DEVELOPMENT.md)。
- 修改命令行参数、选择流程或补全时，先阅读[命令行入口规格](cli-SPEC.md)，从 `src/cli/`、`src/selection.rs`、`src/flow/` 和 `src/completion/` 定位相关实现，并检查 `tests/` 中的 CLI 与交互测试。
- 整理现有行为时，先阅读[初始化与迁移](meta/initial-setup.md)；待确认行为见[更新目标迁移记录](update-targets/legacy-behavior-RESEARCH.md)。

## 开发与验证

安装 Rust 后，在仓库根目录运行：

```bash
cargo build
cargo test --locked
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
```

按改动范围运行测试；修改解析、选择、平台策略或命令编排时，参照[贡献指南](../CONTRIBUTING.md)覆盖相应行为。修改用户可见命令或平台策略时同步检查 README。已有规格只覆盖明确列出的范围，其他旧行为仍需逐步迁移。

macOS 上的三项耗时验收默认不包含在 `cargo test` 中：隔离 fish 构建、实际 60 秒超时、超时后的交互重试。各自的运行命令及结果见[命令行规格](cli-SPEC.md#fish-安装与刷新)和[检查失败规格](update-targets/check-failure-SPEC.md#验收)。CI 的 macOS 任务会单独运行它们。设置 `UPDT_INSTALL_FISH_COMPLETION=0` 可避免验证时改动用户的 fish 补全。

## 文档工具

文档工具与 Rust 程序独立，使用 Node.js 24 或更新版本、pnpm 和 Git。在仓库根目录安装锁定的开发依赖后运行：

```bash
pnpm install --frozen-lockfile
pnpm docs:check
pnpm typecheck:docs
pnpm test:docs
pnpm docs:tasks
```

`pnpm docs:check` 按[检查配置](meta/docs-check.config.json)检查根目录文档、`docs/` 和仓库内所有 `*-SPEC.md`，包括 Git 已跟踪及未忽略的新文件；它检查本地链接和锚点、规格任务 JSON Schema、重复任务 ID、验收结果和报告路径。`pnpm docs:check --json` 输出结构化诊断。`pnpm docs:tasks` 列出未完成任务，支持 `--all`、`--status`、`--id` 和 `--kind`；任务编辑接口位于 `docs/meta/tools/docs.ts task-edit`。

验证导航时，从 [AGENTS.md](../AGENTS.md) 进入[更新目标指南](update-targets/DEVELOPMENT.md)，再进入 [Homebrew 规格](update-targets/homebrew-SPEC.md)。新增或修改文档前先阅读文档架构。
