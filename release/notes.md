SciArk 1.2.0 — 零闪窗、论文检索与高校登录修复、Meridian Studio 全面升级

- 版本统一升级至 1.2.0（core / Windows Tauri 2 / Android KMP，Android versionCode 37）；`native-core` 契约保持 `1`，累计 21 个增量迁移，与 `1.0.0`–`1.1.1` 本地数据库完全兼容。
- **彻底消除 Windows 控制台闪窗**：为 `git`、Python/R 计算任务、Local CLI 与系统浏览器拉起全部补齐 `CREATE_NO_WINDOW`（`0x0800_0000`）。
- **论文检索可用性与诊断升级**：修正 `literature.search` 解析 `res.results`，新增学术源开关、每源耗时/报错诊断条、去重统计、一键收入课题与检索报告保存（`kind: "search"`）。
- **高校搜索与隔离校园登录修复**：未绑定高校时默认展开 3,278 所高校搜索（新增门户筛选与回车直选）；修复 `{q}` 空参数吞掉 `?` 及 `campus-*` 别名映射；限制 AES-128-CFB 模板仅用于 `wrdvpn` 网关，为 Sangfor/aTrust、CARSI（`https://fsso.cnki.net/`，杜绝误开 `/idp/shibboleth`）与门户高校提供可用入口；HTTPS-only 学术 SSO 白名单扩至 49 个域名，新增会话级「本次会话信任并继续」持久化及窗口关闭状态同步。
- **Meridian Studio 全站重构与 `Ctrl+J` AI 助手抽屉**：升级 7 大研究站界面与交互，新增可持久化流式 SSE 对话抽屉；同步修复 `papers.bibtex`（`entries`）、`editor.diagnostics`（`paragraphs`）、`claims.decide` 示范锚点及 Windows `\\?\` 计算任务路径校验等契约 Bug。
- **验证**：Rust/TS 单测与交叉编译通过，Windows 实机 25/25 实时 CDP 交互与视觉冒烟测试全通过（0 错误）。未配置签名时产物保持未签名。
