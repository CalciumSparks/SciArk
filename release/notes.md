SciArk 0.22.0 — Windows 完整研究台 + Android 伴侣

- 版本统一 0.22.0；Linux/GTK 客户端与打包链移除，保留核心 v1 兼容 RPC。
- 核心：增量迁移账本与自动备份；document.* CAS 修订/恢复；证据卡、断言锚点、BM25+向量 RRF 混合检索；长文/规则/去重修复；AI 任务契约与确定性引用/保真校验；本地 AI 用量账本与每日 Token 预算（ai_usage 迁移 002）。
- Windows：五空间研究台（案头/发现/研读/综合/成稿）+ 证据副驾；流式 SSE 回答、停止生成、引用校验、预算拦截与记账；模型密钥 DPAPI + origin 绑定；本地 ONNX multilingual-e5-small 嵌入模型包（MIT，384 维，按需下载、逐文件固定 SHA-256 校验、篡改拒绝）。
- Android：伴侣五目的地、证据/成稿/修订、流式 Copilot；AI 用量预算与记账（ai.usage.* 与每日预算拦截/记账、SSE 用量解析）；debug APK 41,237,339 字节（测试 43 套件 / 423 项）。
- 本 Windows 包为 win-x64 自包含未签名构建，附 WinUI 资源索引与 onnxruntime 原生库；首次使用本地嵌入模型需在「模型与隐私」下载约 129 MiB 模型文件。

- 打包：Windows win-x64 自包含包补回 SciArk.WinUI.pri 资源索引（修复缺少 PRI 时的启动崩溃）；release/manifest.json 与 CHECKSUMS.txt 已生成并通过校验。

尚未交付：本地重排/版面 CNN/RNN 实验、旧写作舱部分能力回迁、Windows 代码签名、Android 发布签名与真机仪器化测试。