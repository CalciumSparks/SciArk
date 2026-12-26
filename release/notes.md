SciArk 0.41.0 — Phase 17 深度 PDF 解析适配器、坐标级锚点与 MV3 浏览器剪藏

- 版本统一 0.41.0（core / Windows / Android，Android versionCode 30）。native-core contract 保持 1，新增迁移 `017_bbox_anchors`。
- **可插拔 PDF 解析适配器**：新增 `pdf.parsers`（`lopdf-builtin` 默认回退、`docling-local`、`mineru-local`、`paddleocr-local`）、`pdf.ingestStructured`（严格校验 `[x0,y0,x1,y1]` 归一化坐标）与 `evidence.locateBbox`。
- **轻量浏览器剪藏（Chrome/Edge MV3）**：新增 `extensions/browser-clipper/` 与 `clipper.pair / clipper.ingest`；严格仅限 `127.0.0.1` / `localhost` 回环与一次性配对令牌，只收集可见题录元数据，零 Cookie 访问。
- 未配置签名时产物保持未签名。
