# 架构 / Architecture（原生单栈）

> 本文描述 2026-12-04 之后的产品形态。旧 Electron 客户端的架构文档已随客户端退役，
> 见 [`LEGACY-ELECTRON.md`](LEGACY-ELECTRON.md)。

## 1. 运行形态

SciArk 由三端原生客户端 + 一个共享 Rust 内核组成。没有云端账户，也没有 SciArk 自建后端；
课题数据保存在本地文件夹，模型调用由各端直接发起，内核只做数据与规则。

```text
┌──────────────────────────────┐
│ Windows: WinUI 3 + WebView2  │  C# / .NET 9 / Windows App SDK 1.8
│ Linux:   GTK 4 + WebKitGTK 6 │  Rust
│ Android: Compose + WebView   │  Kotlin
└──────────────┬───────────────┘
               │ 请求/响应：UTF-8 JSON（C ABI / JNI）
┌──────────────▼───────────────┐
│ sciark-core（Rust）           │
│  · SQLite，迁移只增不删       │
│  · 项目/文献/PDF/标注/写作    │
│  · 校园目录/任务账本/协作/更新│
│  · 无网络、无密钥、唯一写入者 │
└──────────────────────────────┘
```

## 2. 契约

- 契约文件：[`protocol/native-core-v1.md`](../protocol/native-core-v1.md)（`contract 1`）。
- 传输：单个 JSON 对象，UTF-8；桌面端经 C ABI，Android 经 JNI。
- 错误：`{ok:false, error:{code, message, ...}}`。`code` 在 v1 内稳定，客户端按 `code` 分支，
  不解析英文 `message`；`invalid_params` 额外带字段名。
- 版本：`core.version` 返回 `version`、`contract`、`platform`；客户端只要求主版本契约一致。

## 3. 内核边界

内核是唯一写入者，负责：

- 课题与最近项目索引；
- 题录、PDF 字节、标注、引用与参考文献；
- 草稿、模板、版本快照、自动保存；
- 校园目录（编译期内嵌 `resources/campus/`）与页面结构规则；
- 计算任务账本（只记账，不启动进程）；
- 局域网协作记录（只存非密钥记录，密钥由客户端保管）；
- 更新设置与只读清单检查（不下载、不安装）。

内核**不做**：HTTP 调用、模型调用、进程启动、密钥存储、账号密码/Cookie 保存。

## 4. 客户端职责

| 端 | UI | 密钥 | 网络 | 特有边界 |
| --- | --- | --- | --- | --- |
| Windows | WinUI 3 / XAML | DPAPI | HttpClient | WebView2 独立配置目录；Probe 覆盖真实内核往返 |
| Linux | GTK 4 / Rust | 数据目录 0600 文件 | soup3 | 阅读器依赖 `pdfinfo`/`pdftoppm`；WSLg 截图验证 |
| Android | Compose | Android Keystore | HttpURLConnection / 原生 Socket | 计算任务只读；局域网只加入不托管；桌面排版不支持 |

## 5. 数据与迁移

- 每个课题一个文件夹，含 `sciark.db`、`attachments/`、`snapshots/` 等。
- 数据目录由用户选择并落地到 `native-data-dir.txt`（Windows）或等价配置；缺失时回退到默认路径。
- 迁移只增列/增表，不删列、不重建；缺关键列报 `storage_error` 而不是“修”数据库。
- 兼容旧 Electron 数据形状（`projects` 表、`recent-projects.json`、`.sciarkproj`），
  但不创建空库来掩盖存储失败。

## 6. 安全与合规

- 密钥永不进入内核、SQLite 或日志。
- 校园登录由用户在应用内窗口完成；只记录 `state/origin/sourceId/lastCheckedAt` 四键。
- 不绕过付费墙、订阅、验证码、DRM；不抓取知网/万方/WOS 全文。
- 局域网配对与摘要是明文 HTTP，同网段可观察；Android 不做主机。
- 发布产物未签名；无自动更新。
