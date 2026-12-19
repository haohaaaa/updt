# 文档常见问题

## 新 Agent 如何接手项目？

1. 从 `REPO_ENTRY` 找到仓库和任务所属模块的 `DEV_GUIDE`。在 `DEV_GUIDE` 中查阅构建与测试命令，并找到相关 `SPEC` 和 `DEV_MATERIALS` 的入口。见 [`DEV_GUIDE`](document-architecture.md#2-dev_guide)。
2. 阅读相关 `SPEC`，确认本次任务涉及的行为、边界和验收条件。见 [`SPEC` 架构](specification-architecture.md)。
3. 按任务查阅 [`TOOLING`](document-architecture.md#32-tooling) 和 [`WORKFLOW`](document-architecture.md#31-workflow)，了解有哪些工具、如何使用，以及常见任务的执行和验证步骤。
4. 需要查找官方资料、工具文档或源码入口时，从 [`REFERENCE`](document-architecture.md#33-reference) 定位。遇到已知问题时查阅 [`PITFALL`](document-architecture.md#34-pitfall)。需要复用以往的调研结论时查阅 [`RESEARCH`](document-architecture.md#35-research)，并核对其适用条件。

## 如何判断文档是否足够明确？

**检验标准**：如果新开一个 Agent 对话，不需要人类再次与 Agent 讨论即可让 Agent 自主准确理解设计意图、边界与取舍，那么文档就是明确的；否则就说明文档依赖了某种不可知源头（例如过往对话历史、某个时间段内某个人类的大脑中、口头默契或未写出的背景前提）。

发现此类缺口时，按[`SPEC` 架构的自包含与零猜测规则](specification-architecture.md#5-在对话中确认-spec-变更)补齐正向设计原因、反向不设计原因（排除方案）与具体样例，直到脱离当前会话仍能独立读懂。
