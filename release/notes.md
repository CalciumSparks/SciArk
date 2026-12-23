SciArk 0.30.0 — 可选模型连接：Local CLI 与 BYOK

- 版本统一 0.30.0（core / Windows / Android，Android versionCode 18）。native-core contract 保持 1，无数据库迁移。
- 三种模型连接方式并存，均无需强制 TokenDance 账号：
  · TokenDance 账户（原有）：浏览器授权，从 TokenDance 余额扣费。
  · BYOK（bring your own key）：填入 API Key、接口地址和模型，测试连接后直连模型服务商；费用由模型服务商收取，不消耗 TokenDance 额度。API Key 仅保存在本机凭据存储（Windows DPAPI / Android Keystore，按 profileId + origin 绑定），核心不接触密钥。
  · Local CLI（仅 Windows 本机）：使用电脑上已安装并登录的 Agent（Claude Code `claude`、Codex `codex`）非交互运行 SciArk 的 AI 功能；无需 TokenDance 账号；Agent 订阅或 API 费用照常计费。不读取、不上传 Agent 登录令牌；工具禁用 / 只读沙箱、安全模式、不持久化会话，提示词只经标准输入传入，带超时、取消与输出上限。
- 核心 `models.profiles.*`：传输新增 `byok` 与 `local-cli`（chat：openai/byok/local-cli；embedding/rerank：openai/byok/local-onnx；layout：local-onnx），新增可选 `cliAgent`（仅 `local-cli`，限定 claude|codex），local-cli 禁止 baseUrl/维度、model 可留空使用 Agent 默认；仍拒绝 apiKey 字段。
- Windows：模型与隐私对话框新增传输选择、BYOK 接口地址/预设（OpenAI、DeepSeek、自定义）/模型/API Key 输入与「保存并测试连接」；本地 CLI 选择 Claude Code / Codex、显示本机安装与登录状态、可选模型覆盖与「测试本地 CLI 连接」；配置列表与 Copilot 按传输判定就绪；发送前确认框按传输显示目标主机或本机 Agent 与计费说明；`LocalCliRunner` 本地执行与解析 JSON/JSONL、末条消息文件。
- Android：模型页新增 BYOK 配置（接口地址/模型/预设/API Key 保存与测试连接）与本地 CLI 配置同步（标注「仅 Windows 运行」，Android 不调用）；TokenDance OAuth 仅限 TokenDance 网关；Copilot 仅允许 TokenDance/BYOK 聊天配置。
- 引导与文档：新手引导/使用指南/模型页说明三种连接方式与各自计费；`protocol/native-core-v1.md`、`docs/PRIVACY.md`、`docs/ARCHITECTURE.md`、README 同步。
- 验证：Rust fmt/clippy/test 全通过（626 项，含 `local_cli_byok` 7 项）；Windows 构建 0 警告 0 错误，NativeCore Probe 639/639（含假 CLI 进程、安全参数、解析器与 BYOK 路由离线测试）；Android JUnit 622 项与 release APK 构建通过；`campus-fixtures` 31/31 适配器 + 9/9 行为用例通过。
- 边界：本地 CLI 需要本机已安装并登录对应 Agent，未安装/未登录会如实报错；模型可用性由 Agent 决定；未配置签名时产物保持未签名。
