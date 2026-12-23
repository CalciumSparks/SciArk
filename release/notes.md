SciArk 0.29.0 — 新手引导、体验收敛与发布运营（Phase 6）

- 版本统一 0.29.0（core / Windows / Android，Android versionCode 17）。本版无新增核心 RPC/迁移；native-core contract 保持 1。
- Windows 新手引导：研究工作台「研究入门」六步清单（连接模型 → 检索文献 → 收入课题文献库 → 摘录证据卡 → 生成/确认断言建议 → 采纳建议与复核），按本机真实数据打勾，提供「继续下一步」「刷新进度」「跳过引导」及随时重开（标题栏按钮 / `F1` / `Ctrl+Shift+H`）；跳过状态保存在本机 `onboarding.json`，文案强调本地完成与密钥只存本机。
- 快捷键与窄屏：保留 `Ctrl+1..6` 站点切换、`Ctrl+Shift+C` Copilot、`Ctrl+K` 入口、`Esc` 停止生成；新增 `Ctrl+Shift+H` 引导、`Ctrl+Shift+M` 模型与隐私、`Ctrl+Shift+R` 刷新；切站后焦点落到主输入框；左栏随窗口宽度 232 / 184 / 72px 收窄，隐藏标签保留 ToolTip，适配窄屏与高 DPI。
- 旧兼容页边界：`WorkspacePage` 顶部固定「旧版兼容工作区」提示条与「打开研究工作台」入口；旧版写作/诊断/长文模块提示推荐路径，不再与六站主路线竞争入口。
- Android 伴侣：启动页与案头新增「研究入门」清单（可跳过、可重开）；长文、本地 ONNX 模型、批量与 OCR 步骤统一显示「在 Windows 完成」提示；新增仪器化验收源集（`CoreFlowSmokeTest`、`OnboardingInstrumentationTest`）与 `testInstrumentationRunner`；新增 `verifyReleaseSigningConfig` 任务（只输出签名是否配置与缺失变量名，不打印口令），沿用 `SCIARK_KEYSTORE_*` 签名。
- 可选本地重排：新增 `LocalRerank` 与词法回退（确定性评分、回退原因可见）。`bge-reranker-v2-m3` 因尚未固定模型文件 SHA-256 保持 `pending-pin`，不提供下载、不冒充已交付；嵌入包 `multilingual-e5-small-qint8` 保持原有固定 SHA-256 下载校验。
- 验证：Rust fmt/clippy/test 全通过（619 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 598/598；Android JUnit 609 项与 release APK 构建通过；`node scripts/campus-fixtures.mjs` 31/31 适配器 + 9/9 行为用例通过。仪器化测试需连接设备/模拟器运行，CI 默认不执行。
- 文档：`docs/DEV-SETUP.md` 第 6 节（仪器化、签名、模型包状态）、`docs/design/UI-REDESIGN.md` 第 12 节与 `docs/ROADMAP-VNEXT.md` 状态同步；未配置签名时产物保持未签名。
