SciArk 0.39.0 — Phase 15 隐私审计、数据库健康/备份、课题迁移与本地只读分享（RoadMap V2 收官）

- 版本统一 0.39.0（core / Windows / Android，Android versionCode 28）。native-core contract 保持 1，新增迁移 `016_shares`（至此共 16 个增量迁移）。
- **隐私与安全守卫**：新增 `privacy.scan`（邮箱/手机号/IPv4/`sk-`/`Bearer `/URL token/自定义脱敏词，只报告不改写）与 `privacy.audit`（绝不输出密钥）。
- **数据库健康与备份**：新增 `db.health`（完整性与外键检查、迁移清单、表统计）、`db.backup`（`VACUUM INTO` 备份与 SHA-256）与 `db.restore`（校验完整性并先做安全备份）。
- **课题迁移与本地只读分享**：新增 `project.export / import / relocate`（不含密钥与库文件）；新增 `share.create / list / revoke / read`（仅存令牌哈希、校验过期/撤销与范围隔离、全程记审计日志）。
- **RoadMap V2 全线达成**：Phase 7–15（`v0.31.0`–`v0.39.0`）全部交付。未配置签名时产物保持未签名。
