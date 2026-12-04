# 旧 Electron 客户端（已退役）

2026-12-04，SciArk 从 Electron 2.10.0 迁移到三端原生客户端：

- Windows：WinUI 3 + Windows App SDK（C#）
- Android：Kotlin + Jetpack Compose
- Linux：GTK 4（Rust + WebKitGTK 6）

仓库中的 `src/`、`tests/`、`package.json`、`pnpm-lock.yaml`、Electron/Vite 配置、
`build/`、`skills/` 与 Electron 专用的 `resources/` 已删除。`resources/campus/` 保留，
因为 Rust 内核在编译期内嵌这两个 JSON。

## 还保留什么

- 本目录下的历史文档（`ARCHITECTURE` 已被原生版替换）与旧截图仍可用于追溯设计决策。
- Git 历史保留全部 Electron 提交；删除前最后一版（含 AN-1 原型）在本地分支
  `archive/electron-final`。
- `core/` 仍兼容 Electron 形状的 `projects` 表与 `recent-projects.json`，方便旧数据打开。

## 不再承诺

- Electron 2.10.0 的功能在原生客户端上并非逐项等价；以
  [`docs/platform-migration/PARITY.md`](platform-migration/PARITY.md) 为准。
- 旧 Electron 构建、安装包与自动更新不再维护；`release/` 中只保留原生 0.15.0 产物。
