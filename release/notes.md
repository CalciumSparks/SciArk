SciArk 0.30.1 — 模型 ID 支持拉取模型列表

- 版本统一 0.30.1（core / Windows / Android，Android versionCode 19）。native-core contract 保持 1，无迁移。
- TokenDance 网关与 BYOK 的模型 ID 输入框旁新增「拉取模型列表」：
  · 客户端向 OpenAI 兼容 `GET {baseUrl}/models` 发送一次请求（沿用同一 HTTPS/回环地址策略、拒绝重定向、1 MiB 响应上限、20 秒超时、不发送提示词/正文/证据；仅 TokenDance 主机附带 X-App-URL 归因头，BYOK 不附带）。
  · 解析 `data[].id`，同时容忍 `models[]`（对象或字符串）与顶层数组；去重、跳过空白/控制字符、单条 ≤200 字符、最多 500 个。
  · 结果显示为可筛选的模型列表，由用户点选填入模型 ID，不静默覆盖手填值；空列表、未保存密钥、401/403、超时、非 JSON 等均如实显示原因。
  · TokenDance 使用已保存的 TokenDance 网关密钥；BYOK 优先使用编辑器中新填写的 API Key（保存配置时可同时用本机凭据存储加密保存），否则使用该配置已保存的同源密钥。
  · 本地 CLI（模型覆盖由 Agent 决定）与本地 ONNX（固定本地包）不显示该按钮。
- Windows：`ModelGateway.ListModelsAsync` / `TryParseModelListJson` / `TryBuildModelListEndpoint`；模型与隐私对话框内嵌可筛选的模型选择面板，「使用所选模型」确认后才写入。
- Android：`AiClient.listModels` 与 `ModelListRules`；编辑器新增「拉取模型列表」按钮、筛选框与可点选模型列表，BYOK 编辑器新增只写不显示的 API Key 草稿框（保存时同步写入 Android Keystore）。
- 文档：README、`docs/ARCHITECTURE.md`、`docs/PRIVACY.md` 补充模型列表拉取的网络边界说明。
- 验证：Rust fmt/clippy/test 全通过（626 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 665/665；Android JUnit 650 项通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。未配置签名时产物保持未签名。
