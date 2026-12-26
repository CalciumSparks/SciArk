SciArk 0.44.0 — Phase 20 零知识 E2EE 增量同步账本与活数据溯源

- 版本统一 0.44.0（core / Windows / Android，Android versionCode 33）。native-core contract 保持 1，新增迁移 `019_sync_ledger` 与 `020_data_bindings`（至此累计 20 个增量迁移）。
- **零知识同步账本**：新增 `sync.exportDelta / applyDelta / conflicts / resolveConflict`；只交换密文与 SHA-256 哈希，逻辑时钟并发冲突保留记录等待人工裁决，绝不静默 Last-Write-Wins 覆盖。
- **活数据溯源（Live Artifact Grounding）**：新增 `data.bind / list / check / reconcile`；监测 CSV/JSON/Marimo/Quarto 产出哈希，上游文件变动即标记 `stale` 并支持确认对齐。
- 未配置签名时产物保持未签名。
