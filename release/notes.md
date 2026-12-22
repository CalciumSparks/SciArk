SciArk 0.23.0 — 发现可观测性、校园平台校准与统一来源报告

- 版本统一 0.23.0（core / Windows / Android，Android versionCode 11）。
- 核心：`literature.search` 逐源报告新增 `rateLimited`、`suggestion`（限流/超时/一般失败分类与处理建议），顶层新增 `contributions[]`（每来源去重前后与合并计数）与 `totalUnique`；`literature.expand` / `literature.rank` 的 `ai.verify` 新增 `suggestions[]` 与逐条修复建议，排序 prepare egress 增加候选截断与摘要上限；`fulltext` 能力矩阵保持只读，区分开放全文/混合/仅题录与手动校园获取。
- 校园平台校准：新增 `campus.calibration`（`sciark-campus-calibration@1`）列出全部 31 个共享页面桥适配器的合成 DOM 夹具、行选择器、入口模式与 `calibrated:false`（真实站点待人工核验）；共享桥 `campus-page.js` 补齐入口页检索提示、会话过期识别与 `adapter` 回传；36 个离线夹具与 `scripts/campus-fixtures.mjs` 接入 CI（31 适配器夹具 + 9 行为用例全通过，涵盖登录墙/验证码/同源 iframe/入口页自动检索，不绕过任何访问控制）。
- AI 智能检索可观测性：展示实际使用的检索式、模型改写/排序是否生效与本地回退原因、候选是否截断、`ai.verify` 修复提示；同分候选按来源可信度、年份与开放获取链接确定性排序；预算与出站确认沿用既有账本。
- 统一发现报告：发现站展示逐源状态/耗时/限流建议、去重前后与唯一计数、来源贡献分布；查询、来源、去重与 AI 回退信息可保存为本机 JSON 报告（迁移 `004_discovery_reports` + `discover.report.save`/`discover.reports.list`），Windows/Android 支持「导出 JSON 报告」并复制到剪贴板；旧内核不支持保存时如实提示。
- Windows 校园批次暂停/继续：与 Android 对齐，登录墙、验证码或超时后保留当前与剩余校园队列，点「继续自动检索」从当前来源续跑；发现站展示 `fulltext.capabilities` 全文获取方式矩阵与校准摘要。
- 验证：Rust fmt/clippy/test 全部通过；Windows 解决方案构建 0 警告 0 错误，NativeCore Probe 针对 0.23.0 核心通过；Android JUnit 测试与 release APK 构建通过；`node scripts/campus-fixtures.mjs` 31/31 适配器 + 9/9 行为用例通过；`release/manifest.json` 与 `CHECKSUMS.txt` 由 CI 生成并校验。
- 边界：校园夹具为合成 DOM 回归，不代表真实校园站点/登录页已完成校准；媒体未提供真实账号验证；不绕过付费墙、验证码、DRM 或登录认证。Windows 包未签名、Android release APK 未配置发布签名时保持未签名。
