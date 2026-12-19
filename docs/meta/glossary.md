# 文档术语表

在其他文档的正文、标题和链接文字中，指代下表概念时使用带 Markdown 反引号的英文标识，例如 `DEV_GUIDE`。中文名用于本表的查阅与释义。文件名、命令和源码标识按原样书写。

| 中文名     | 英文标识          | 定义与出处                                                                                                                                                                           |
| ---------- | ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 仓库入口   | `REPO_ENTRY`      | 根目录的 `AGENTS.md`，提供仓库地图和必读路径。见[接入说明](initial-setup.md#接入-repo_entry)。                                                                                       |
| 开发指南   | `DEV_GUIDE`       | `DEVELOPMENT.md`，记录对应范围的开发与维护要求，并提供按任务查阅资料的入口。见[文档架构](document-architecture.md#2-dev_guide)。                                                     |
| 开发资料   | `DEV_MATERIALS`   | 由 `DEV_GUIDE` 按任务链接的工作流程、工具说明、参考入口、问题记录、调研结论、决策记录和验收记录。见[文档架构](document-architecture.md#3-dev_materials)。                            |
| 规格       | `SPEC`            | `*-SPEC.md`，记录已确认的行为约定与验收条件。见[文档架构](document-architecture.md#1-spec)。                                                                                         |
| 规格任务块 | `SPEC_TASK_BLOCK` | `SPEC` 中以 `<!-- spec-tasks -->` 标记的 JSON 块，保存任务状态和最近一次验收结果。见[任务规则](document-architecture.md#11-spec_task_block)。                                        |
| 路线图     | `ROADMAP`         | `*-ROADMAP.md`，只允许记录尚未纳入当前需求的未来方向。见[文档架构](document-architecture.md#1-spec)。                                                                                |
| 工作流     | `WORKFLOW`        | 记录**可重复**执行的任务路径、分支条件、完成标准和交接信息。见[文档架构](document-architecture.md#31-workflow)。                                                                     |
| 工具说明   | `TOOLING`         | 说明工具的用途、适用条件、调用方式及结果判断。见[文档架构](document-architecture.md#32-tooling)。                                                                                    |
| 参考资料   | `REFERENCE`       | `*-REFERENCE.md`，纯粹的“去哪查”索引地图，汇集官方/工具文档、源码或导出数据的查找入口及适用范围，不直接承载长篇正文或验收记录。见[文档架构](document-architecture.md#33-reference)。 |
| 踩坑记录   | `PITFALL`         | 记录实际遇到的问题、避免后续再犯、有效处理方式和适用版本或验证日期。见[文档架构](document-architecture.md#34-pitfall)。                                                              |
| 调研       | `RESEARCH`        | 仅保存难以重复获取的证据、结论及验证边界。见[文档架构](document-architecture.md#35-research)。                                                                                       |
| 决策记录   | `ADR`             | `*-ADR.md`（或 `SPEC` 内 `<!-- ADR -->`），记录架构路线选型、权衡结论及排除依据。见[文档架构](document-architecture.md#36-adr)。                                                     |
| 验收记录   | `VERIFICATION`    | `*-VERIFICATION.md`，保存从 `SPEC` 剥离的详尽实机验证步骤、场景矩阵与验收基线。见[文档架构](document-architecture.md#37-verification)。                                              |
| 总规格     | `PROJECT_SPEC`    | 精简记录项目范围、主要边界、跨模块关系和整体验收。见[规格层级](specification-architecture.md#4-spec-层级与粒度)。                                                                    |
| 模块规格   | `MODULE_SPEC`     | 精简记录模块职责、对外行为、关键约束和验收条件。见[规格层级](specification-architecture.md#4-spec-层级与粒度)。                                                                      |
| 子模块规格 | `SUBMODULE_SPEC`  | 精简记录子模块职责、局部契约和关键边界。见[规格层级](specification-architecture.md#4-spec-层级与粒度)。                                                                              |
| 专题规格   | `TOPIC_SPEC`      | 围绕单一主题集中说明完整规则，例如交换协议或兼容策略。见[规格层级](specification-architecture.md#4-spec-层级与粒度)。                                                                |
| 细节规格   | `DETAIL_SPEC`     | 记录可逐条验收的行为细节，例如字段格式、边界值、规则优先级和失败结果。见[规格层级](specification-architecture.md#4-spec-层级与粒度)。                                                |
