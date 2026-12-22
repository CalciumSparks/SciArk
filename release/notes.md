SciArk 0.22.0 — Windows 完整研究台 + Android 伴侣

- 版本统一 0.22.0；Linux/GTK 客户端与打包链移除，保留核心 v1 兼容 RPC。
- 核心：修复规则分析样本量识别（如「180 shift workers」）；免费文献源扩展至 9 个（Crossref、Europe PMC、arXiv、PubMed、OpenAlex、DOAJ、Semantic Scholar、Google Scholar、Google Research），新增并行聚合检索、逐源状态、来源交错与去重；新增 `literature.expand` / `literature.rank` AI 任务契约；保留证据卡、BM25+向量 RRF 混合检索、引用与保真校验、AI 用量账本及每日 Token 预算。
- Windows / Android：新增文献聚合检索与 AI 智能检索（检索词扩写、候选排序、中文分析摘要，模型不可用时回退本地关键词排序）；接入 30 个校园网平台登录与自动检索（31 个站点结构适配器、19 个直接代入查询、14 个入口页自动填写，支持学校 WebVPN/CARSI 登录白名单，登录墙或验证码时暂停且不绕过）；证据 Copilot 流式问答、段落审阅、逐句精讲与引用校验。
- 本 Windows 包为 win-x64 自包含未签名构建，附最新 sciark_core.dll、WinUI 资源索引 SciArk.WinUI.pri 与 onnxruntime 原生库；Android 包为未签名 release APK（49 个测试套件 / 453 项通过）；NativeCore Probe 342/342（含学校 WebVPN/CARSI 登录白名单检查）。
- release/manifest.json 与 CHECKSUMS.txt 已生成并通过校验。

尚未交付：本地重排/版面 CNN/RNN 实验、Windows 代码签名、Android 发布签名与真机仪器化测试。
