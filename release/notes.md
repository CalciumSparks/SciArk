SciArk 0.32.0 — Phase 8 跨模型对抗审稿与本地工作流检查点

- 版本统一 0.32.0（core / Windows / Android，Android versionCode 21）。native-core contract 保持 1，新增迁移 `010_workflow_runs`。
- **Phase 8.1 跨模型对抗审稿**：
  · `models.profiles.*` 新增可选非机密字段 `role`（`executor` / `reviewer`，默认 `executor`）；禁止将 `local-cli` 设为 `reviewer`。
  · 新增 AI 任务 `paper.adversarialReview` 与 `ai.verify` 校验：要求中立 JSON（`summary`、`verdict: pass|revise|major`、`findings<=12`），校验 `sectionKey` 存在、`quote` 为原段连续子串，并拒绝「造假/伪造/篡改/抄袭/学术不端/欺诈」等指控性结论词。
  · 双端新增 `AdversarialReviewRules` / `Phase8Rules` 独立性检查：拒绝执行者与评审者使用同一 transport + baseUrl + model。
- **Phase 8.2 本地工作流检查点与单步重跑**：
  · 迁移 `010_workflow_runs` 与 5 个内置确定性模板（`review-draft`、`evidence-table`、`figure-plan`、`response-letter`、`submission-pack`）。
  · 新增 RPC：`workflow.templates / create / list / get / updateCheckpoint / rerunStep / cancel / stepArtifact`；支持检查点暂停、选项框锁定、按步覆盖模型 `profileId`、要求核对卡与单步重跑保留历史产物版本。
- 延续 `0.31.0` Meridian 2.0 信息架构、交互式引导、上下文估算、三层记忆、澄清回合、本地 Skill 库与 CI/CD 优化。
- 未配置签名时产物保持未签名。
