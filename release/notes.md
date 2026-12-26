SciArk 0.34.0 — Phase 10 文献筛选、交付物导出与 LaTeX 语法检查

- 版本统一 0.34.0（core / Windows / Android，Android versionCode 23）。native-core contract 保持 1，新增迁移 `013_screening`。
- **Phase 10.1 文献筛选与 PRISMA**：新增 `screening.set / get / list / prisma / exportCsv`；`prisma` 返回确定性计数与无脚本、已 XML 转义的 SVG 流程图，`exportCsv` 本地导出筛选表。
- **Phase 10.2 结构化交付物导出**：新增 `deliverable.list / build / export`（6 种内置模板），预览与导出附带缺失项与「AI 参与/数据真实性声明」待作者确认清单；仅写入 `<workspaceDir>/exports/` 新目录并附 `manifest.json` SHA-256。
- **Phase 10.3 LaTeX 语法检查**：新增 `latex.lint` 确定性 10 项检查（引用键、标签重复、未引用浮动体、中文包提示、图片路径提示等），不依赖外部 TeX 进程。
- **CI/CD 修复**：修复 `gh release edit --verify-tag` 非法参数、改用 Python 按 UTF-8 统计 `release/notes.md` 字符数、增强 Windows NativeCore Probe 干净目录初始化与失败日志上传。
- **文档**：全面重构 GitHub `README.md` 首页展示、Meridian 2.0 工作流表与 RoadMap V2 进度总表。
- 未配置签名时产物保持未签名。
