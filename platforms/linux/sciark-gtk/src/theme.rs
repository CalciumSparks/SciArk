//! SciArk 的浅色纸感主题。
//!
//! 不用默认 Adwaita 的紫色强调色：以暖纸底色、墨绿主色和细描边构成克制的
//! 科研工作台气质。配色取自 legacy desktop 版 `src/renderer/src/styles/base.css`，
//! 但在 GTK 中重新组织为控件样式（GTK CSS 不支持自定义变量）。

/// 主题版本号，显示在启动器状态栏，便于核对样式来源。
pub const THEME_NAME: &str = "SciArk Paper";

const CSS: &str = r#"
window, .sciark-window {
  background-color: #f2efe6;
  color: #17201c;
  font-family: "Noto Sans SC", "Source Han Sans SC", "Noto Sans", sans-serif;
  font-size: 14px;
}

headerbar {
  background-color: #f8f5ec;
  background-image: none;
  border-bottom: 1px solid #e2dccd;
  box-shadow: none;
  min-height: 46px;
  padding: 0 12px;
  color: #17201c;
}
headerbar .title {
  font-weight: 700;
  color: #17201c;
}
headerbar .subtitle {
  color: #78847c;
  font-size: 12px;
}

headerbar button.titlebutton {
  min-width: 24px;
  min-height: 24px;
  padding: 2px 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  color: #33443b;
}
headerbar button.titlebutton:hover {
  background-color: #e9e4d6;
  border-color: #d6cfbf;
}
headerbar button.titlebutton:focus-visible {
  outline-color: #244d40;
}

label {
  color: inherit;
}

.eyebrow {
  color: #78847c;
  font-size: 11px;
  font-weight: 700;
}
.muted {
  color: #78847c;
  font-size: 12px;
}
.faint {
  color: #5f6e63;
  font-size: 12px;
}
.brand {
  font-size: 26px;
  font-weight: 800;
  color: #17201c;
}
.brand-en {
  color: #a39a86;
  font-size: 11px;
  font-weight: 700;
}
.hero-title {
  font-family: "Noto Serif CJK SC", "Noto Serif", serif;
  font-size: 29px;
  font-weight: 700;
  color: #17201c;
}
.section-title {
  font-size: 17px;
  font-weight: 700;
  color: #17201c;
}
.card-title {
  font-size: 15px;
  font-weight: 700;
  color: #17201c;
}
.card-sub {
  font-size: 12px;
  color: #78847c;
}
.detail-value {
  font-size: 13px;
  color: #33443b;
}
.detail-key {
  font-size: 11px;
  font-weight: 700;
  color: #a39a86;
}

panel, .panel {
  background-color: #f8f5ec;
  border: 1px solid #e2dccd;
  border-radius: 16px;
}
.panel-warm {
  background-color: #ede7d7;
  border: 1px solid #e2dccd;
  border-radius: 18px;
}
.panel-deep {
  background-color: #e9e4d6;
  border: 1px solid #e2dccd;
  border-radius: 14px;
}
.hairline {
  background-color: #e2dccd;
  min-height: 1px;
}
.sidebar {
  background-color: #ede7d7;
  border-right: 1px solid #d6cfbf;
}
.content {
  background-color: #f2efe6;
}
.statusbar {
  background-color: #e9e4d6;
  border-top: 1px solid #d6cfbf;
  padding: 6px 14px;
  color: #5f6e63;
  font-size: 12px;
}
.hero-band {
  background-color: #ede7d7;
  border-right: 1px solid #d6cfbf;
}

button {
  background-color: #f8f5ec;
  background-image: none;
  border: 1px solid #d6cfbf;
  border-radius: 10px;
  box-shadow: none;
  padding: 8px 14px;
  color: #33443b;
  font-weight: 600;
  transition: 120ms ease-in-out;
}
button:hover {
  background-color: #fffdf7;
  border-color: #bfb6a4;
  color: #17201c;
}
button:active {
  background-color: #e9e4d6;
}
button:focus-visible {
  outline: 2px solid #a6bc35;
  outline-offset: 1px;
}
button:disabled {
  background-color: #ede7d7;
  color: #a39a86;
}

button.primary,
button.suggested-action {
  background-color: #244d40;
  border-color: #18372d;
  color: #fffdf7;
}
button.primary:hover,
button.suggested-action:hover {
  background-color: #2d5c4c;
  color: #fffdf7;
}
button.primary:active,
button.suggested-action:active {
  background-color: #18372d;
}
button.quiet {
  background-color: transparent;
  border-color: transparent;
  color: #244d40;
}
button.quiet:hover {
  background-color: #e3ebe4;
  border-color: #c9d8cb;
  color: #18372d;
}
button.hero-action {
  padding: 11px 18px;
  font-size: 15px;
  border-radius: 12px;
}
button.add-project {
  padding: 9px 16px;
}

entry, spinbutton, textview {
  background-color: #fffdf7;
  background-image: none;
  color: #17201c;
}
entry, spinbutton {
  border: 1px solid #d6cfbf;
  border-radius: 9px;
  padding: 8px 10px;
  box-shadow: none;
}
entry:focus,
entry:focus-within,
spinbutton:focus,
spinbutton:focus-within {
  border-color: #244d40;
  box-shadow: inset 0 0 0 1px #244d40;
  outline: 1px solid #244d40;
  outline-offset: 0;
}
entry:disabled {
  background-color: #ede7d7;
  color: #a39a86;
}
textview {
  border: 1px solid #d6cfbf;
  border-radius: 9px;
  padding: 4px;
}
textview text {
  background-color: #fffdf7;
  color: #17201c;
}
textview:focus-within,
textview:focus {
  border-color: #244d40;
  box-shadow: inset 0 0 0 1px #244d40;
  outline: 1px solid #244d40;
  outline-offset: 0;
}
entry placeholder, textview placeholder {
  color: #a39a86;
}

dropdown > button {
  background-color: #fffdf7;
  border: 1px solid #d6cfbf;
  border-radius: 9px;
  padding: 7px 12px;
  color: #17201c;
  font-weight: 600;
}
dropdown > button:hover {
  background-color: #fffdf7;
  border-color: #bfb6a4;
}
popover {
  background-color: #fffdf7;
  border: 1px solid #d6cfbf;
  border-radius: 10px;
}
popover listview row {
  border-radius: 7px;
  padding: 7px 10px;
}

scrolledwindow {
  background-color: transparent;
}
scrolledwindow undershoot.top,
scrolledwindow undershoot.bottom,
scrolledwindow undershoot.left,
scrolledwindow undershoot.right,
scrolledwindow overshoot.top,
scrolledwindow overshoot.bottom,
scrolledwindow overshoot.left,
scrolledwindow overshoot.right {
  background-image: none;
  background-color: transparent;
  border: none;
}
scrollbar {
  background-color: transparent;
  border: none;
}
scrollbar slider {
  background-color: #cfc7b5;
  border-radius: 6px;
  min-width: 6px;
  min-height: 42px;
  margin: 3px;
}
scrollbar slider:hover {
  background-color: #bfb6a4;
}

list, listview {
  background-color: transparent;
}

list row, row.project-row {
  background-color: transparent;
  border-radius: 12px;
  padding: 0;
}
list row:hover, row.project-row:hover {
  background-color: #f8f5ec;
}
list row:selected {
  background-color: #e3ebe4;
}

.sidebar list row {
  border-radius: 10px;
  padding: 0;
  margin: 1px 0;
}
.sidebar list row:hover {
  background-color: #e3ebe4;
}
.sidebar list row:selected {
  background-color: #244d40;
}
.sidebar list row:selected label {
  color: #fffdf7;
}
.sidebar list row:selected .module-number {
  color: #d9ed72;
}
.module-number {
  color: #a39a86;
  font-size: 11px;
  font-weight: 700;
}
.module-name {
  font-size: 13px;
  font-weight: 600;
  color: #33443b;
}
.module-name-en {
  color: #a39a86;
  font-size: 10px;
}

.chip {
  background-color: #e3ebe4;
  color: #244d40;
  border-radius: 999px;
  padding: 2px 9px;
  font-size: 11px;
  font-weight: 700;
}
.chip-count {
  background-color: #e9e4d6;
  color: #5f6e63;
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 11px;
  font-weight: 700;
}
.chip-outline {
  background-color: transparent;
  border: 1px solid #d6cfbf;
  color: #78847c;
  border-radius: 999px;
  padding: 1px 8px;
  font-size: 11px;
}
.stage-question { background-color: #e6eef3; color: #3f5f71; }
.stage-literature { background-color: #f1e7d5; color: #7a5c2e; }
.stage-design { background-color: #e3ebe4; color: #244d40; }
.stage-data { background-color: #e5edf0; color: #4a6b7c; }
.stage-writing { background-color: #f6e7d9; color: #8a4f2c; }
.stage-done { background-color: #dfe9d8; color: #3f5c2e; }

.error-card {
  background-color: #fbeee9;
  border: 1px solid #e3b9ab;
  border-radius: 14px;
  color: #7a2f1f;
  padding: 14px;
}
.error-title {
  color: #7a2f1f;
  font-weight: 700;
}
.warning-label {
  color: #c84b31;
  font-size: 12px;
}
.signal-dot {
  background-color: #a6bc35;
  border-radius: 999px;
  min-width: 7px;
  min-height: 7px;
}
.empty-title {
  font-size: 16px;
  font-weight: 700;
  color: #17201c;
}
.workspace-title {
  font-size: 20px;
  font-weight: 700;
  color: #17201c;
}
.pill-version {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
  border-radius: 999px;
  padding: 3px 10px;
  color: #5f6e63;
  font-size: 11px;
  font-weight: 600;
}
.notice {
  background-color: #f8f5ec;
  border: 1px solid #e2dccd;
  border-left: 3px solid #b08d57;
  border-radius: 10px;
  color: #5f6e63;
  padding: 10px 12px;
  font-size: 12px;
}
.module-hero {
  background-color: #ede7d7;
  border: 1px solid #e2dccd;
  border-radius: 16px;
}
.placeholder-grid {
  background-color: #f8f5ec;
  border: 1px solid #e2dccd;
  border-radius: 16px;
}

.metric-chip {
  border-radius: 999px;
  padding: 1px 9px;
}

.window-controls {
  margin-left: 10px;
}
.win-control {
  min-width: 28px;
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  color: #5f6e63;
  font-size: 15px;
  font-weight: 700;
}
.win-control:hover {
  background-color: #e9e4d6;
  border-color: #d6cfbf;
  color: #17201c;
}
.win-control:active {
  background-color: #dcd4c2;
}
.win-control:focus-visible {
  outline: 2px solid #244d40;
  outline-offset: 1px;
}
.win-control.win-close:hover {
  background-color: #c84b31;
  border-color: #b23f27;
  color: #fffdf7;
}

.sidebar list row:selected .chip,
.sidebar list row:selected .chip-live {
  background-color: #d9ed72;
  color: #18372d;
}
.chip-live {
  background-color: #d9ed72;
  color: #18372d;
}

paned > separator {
  background-color: #d6cfbf;
  min-width: 1px;
  min-height: 1px;
}
paned > separator:hover {
  background-color: #bfb6a4;
}

/* ---- M2 文献雷达 ---- */
.lit-search-row {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
  border-radius: 14px;
  padding: 8px;
}
.lit-search-row entry {
  min-height: 30px;
}
.lit-source-row {
  padding: 0 4px;
}
.lit-source-row checkbutton {
  min-height: 24px;
}
.lit-reports {
  margin-top: 2px;
  margin-bottom: 2px;
}
.lit-report-ok {
  background-color: #e3ebe4;
  color: #18372d;
}
.lit-report-empty {
  background-color: #ede7d7;
  color: #5f6e63;
}
.lit-report-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
}
.lit-results {
  background-color: #f8f5ec;
  border: 1px solid #e2dccd;
  border-radius: 14px;
}
.lit-result {
  padding: 10px 12px;
  border-bottom: 1px solid #ede7d7;
}
.lit-result:last-child {
  border-bottom: none;
}
.lit-result:hover {
  background-color: #f2efe6;
}
.lit-result-title {
  color: #17201c;
  font-size: 14px;
  font-weight: 600;
}
.lit-result-meta {
  color: #5f6e63;
  font-size: 12px;
}
.lit-result-doi {
  color: #6c8fa3;
  font-size: 11px;
}
.lit-source-chip {
  background-color: #e3ebe4;
  color: #244d40;
}
.lit-empty {
  padding: 40px 24px;
}
.lit-empty .empty-title {
  font-size: 16px;
}

/* ---- M2.1 已收入文献 ---- */
.library-panel {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
  border-radius: 14px;
  padding: 12px 14px;
}
.library-panel .card-title {
  font-size: 15px;
}
.library-count {
  background-color: #e3ebe4;
  color: #244d40;
}
.library-count-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
}
.library-status {
  font-size: 12px;
}
.library-status-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
  border-radius: 8px;
  padding: 6px 8px;
}
.library-status-warning {
  background-color: #f7ecd2;
  color: #7a5200;
  border-radius: 8px;
  padding: 6px 8px;
}
.library-list {
  background-color: #fcfaf4;
  border: 1px solid #e2dccd;
  border-radius: 10px;
}
.library-list-error {
  border-color: #e6c3b8;
}
.library-row {
  padding: 1px 10px;
  border-bottom: 1px solid #ede7d7;
}
.library-row:last-child {
  border-bottom: none;
}
.library-title {
  color: #17201c;
  font-size: 14px;
  font-weight: 600;
}
.library-meta {
  color: #5f6e63;
  font-size: 12px;
}
/* M2.2：PDF 徽标（有附件时带大小，没有时如实写「无 PDF」）。 */
.library-pdf-badge {
  background-color: #e3ebe4;
  color: #244d40;
  border-radius: 8px;
  padding: 2px 8px;
  font-size: 11px;
}
.library-pdf-none {
  background-color: transparent;
  color: #8c988f;
  border: 1px dashed #d6cfbf;
}
.library-footer {
  font-size: 11px;
  margin-top: 2px;
}

/* ---- 存储恢复 ---- */
.storage-panel {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
}
.storage-warning {
  color: #8f2f1d;
  font-weight: 600;
}
.storage-path {
  color: #33443b;
  font-family: "JetBrains Mono", monospace;
  font-size: 12px;
}
.storage-status {
  color: #5f6e63;
  font-size: 12px;
}
.storage-actions {
  margin-top: 4px;
}

/* ---- M3 写作舱 ---- */
.writing-banner {
  background-color: #f8f5ec;
  border: 1px solid #e2dccd;
  border-left: 3px solid #244d40;
  border-radius: 12px;
  padding: 9px 12px;
}
.writing-mode-title {
  font-size: 14px;
  font-weight: 700;
  color: #18372d;
}
.writing-mode-body {
  font-size: 12px;
  color: #5f6e63;
}
.writing-toolbar {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
  border-radius: 12px;
  padding: 7px 8px;
}
.writing-toolbar entry {
  min-height: 30px;
}
.writing-status-row {
  padding: 0 2px;
}
.writing-status {
  background-color: #e9e4d6;
  color: #5f6e63;
}
.writing-status-saved {
  background-color: #e3ebe4;
  color: #18372d;
}
.writing-status-dirty {
  background-color: #f1e7d5;
  color: #7a5c2e;
}
.writing-status-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
}
.writing-wordcount {
  font-size: 12px;
}
.writing-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
  border: 1px solid #e6c3b8;
  border-radius: 8px;
  padding: 7px 9px;
  font-size: 12px;
}
.writing-sidebar {
  padding: 2px 0;
}
.writing-count {
  background-color: #e9e4d6;
  color: #5f6e63;
}
.writing-draft-list,
.writing-section-list {
  background-color: #fcfaf4;
  border: 1px solid #e2dccd;
  border-radius: 10px;
}
.writing-draft-row {
  border-radius: 8px;
  border-bottom: 1px solid #ede7d7;
}
.writing-draft-row:last-child {
  border-bottom: none;
}
.writing-draft-current {
  background-color: #e3ebe4;
}
.writing-draft-open {
  background-color: transparent;
  background-image: none;
  border: 1px solid transparent;
  border-radius: 8px;
  padding: 0;
  box-shadow: none;
}
.writing-draft-open:hover {
  background-color: #f2efe6;
  border-color: #e2dccd;
}
.writing-draft-title {
  font-size: 13px;
  font-weight: 600;
  color: #17201c;
}
.writing-draft-meta {
  font-size: 11px;
  color: #5f6e63;
}
.writing-section-row {
  border-radius: 8px;
}
.writing-section-row:selected {
  background-color: #e3ebe4;
}
.writing-section-index {
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 10px;
  font-weight: 700;
  color: #a39a86;
  min-width: 20px;
}
.writing-section-title {
  font-size: 13px;
  font-weight: 600;
  color: #17201c;
}
.writing-section-key {
  font-size: 10px;
  color: #a39a86;
}
.writing-section-words {
  font-size: 10px;
  color: #5f6e63;
}
.writing-hint {
  font-size: 11px;
}
.writing-editor {
  background-color: #f8f5ec;
  border: 1px solid #d6cfbf;
  border-radius: 12px;
}
.writing-tabs > header {
  background-color: transparent;
  border-bottom: 1px solid #e2dccd;
  box-shadow: none;
}
.writing-tabs > header > tabs > tab {
  padding: 6px 12px;
  color: #5f6e63;
  font-size: 12px;
  font-weight: 600;
}
.writing-tabs > header > tabs > tab:checked {
  color: #18372d;
  box-shadow: inset 0 -2px 0 #244d40;
}
.writing-editor-caption {
  font-size: 12px;
  font-weight: 700;
  color: #33443b;
}
.writing-latex,
.writing-section {
  background-color: #fffdf7;
  border: 1px solid #d6cfbf;
  border-radius: 9px;
}
.writing-latex text,
.writing-section text {
  background-color: #fffdf7;
  color: #17201c;
}
.writing-latex {
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 13px;
}
.writing-section {
  font-size: 14px;
}
.writing-compile-status {
  background-color: #e9e4d6;
  color: #5f6e63;
}
.writing-engine-reason {
  background-color: #f7e3dc;
  color: #8f2f1d;
  border-radius: 8px;
  padding: 8px 10px;
  font-size: 12px;
}
.writing-compile-errors {
  background-color: #f7e3dc;
  color: #8f2f1d;
  border-radius: 8px;
  padding: 7px 10px;
  font-size: 12px;
}
.writing-pdf-path {
  font-size: 12px;
}
.writing-log-expander {
  margin-top: 2px;
}
.writing-log {
  font-family: "JetBrains Mono", "DejaVu Sans Mono", monospace;
  font-size: 12px;
  background-color: #fffdf7;
  color: #17201c;
}
/* M3.2：自动保存状态、模板/版本/引用对话框。 */
.writing-autosave {
  background-color: #e9e4d6;
  color: #5f6e63;
}
.writing-autosave-unsaved {
  background-color: #f1e7d5;
  color: #7a5c2e;
}
.writing-autosave-saving {
  background-color: #e6ecec;
  color: #2f5350;
}
.writing-autosave-saved {
  background-color: #e3ebe4;
  color: #18372d;
}
.writing-cite-status {
  font-size: 11px;
}
.writing-dialog {
  background-color: #fbf8f1;
}
.writing-template-list,
.writing-version-list {
  background-color: #fcfaf4;
  border: 1px solid #e2dccd;
  border-radius: 10px;
}
.writing-template-list row,
.writing-version-list row {
  border-bottom: 1px solid #ede7d7;
  padding: 2px 4px;
}
.writing-template-list row:last-child,
.writing-version-list row:last-child {
  border-bottom: none;
}
.writing-template-list row:selected {
  background-color: #e3ebe4;
}
.writing-version-label {
  font-size: 13px;
  font-weight: 600;
  color: #17201c;
}
.writing-version-status {
  font-size: 11px;
}
.writing-version-empty {
  font-size: 12px;
  padding: 14px 12px;
}

/* M3.4：应用内 PDF 阅读器与标注层。纸面由 gtk::Picture 绘制，标注层是透明
   DrawingArea；页码/工具条沿用写作舱的浅色卡片风格。 */
.pdf-toolbar {
  background-color: #fbf8f1;
  border: 1px solid #e2dccd;
  border-radius: 10px;
  padding: 6px 8px;
}
.pdf-toolbar button.primary {
  background-color: #244d40;
  color: #f7f4ea;
}
.pdf-color-button {
  min-width: 22px;
  min-height: 22px;
  border-radius: 999px;
  border: 2px solid #fbf8f1;
  box-shadow: 0 0 0 1px #d6cfbf;
  padding: 0;
}
.pdf-color-button:checked {
  border-color: #17201c;
  box-shadow: 0 0 0 2px #d9ed72;
}
/* 五色标注盘：和 backend::ANNOTATION_COLORS / core 的样例色一致。 */
.pdf-color-0 {
  background-color: #f2c14e;
}
.pdf-color-1 {
  background-color: #e8743b;
}
.pdf-color-2 {
  background-color: #4f9d6b;
}
.pdf-color-3 {
  background-color: #3f7fbf;
}
.pdf-color-4 {
  background-color: #8c5bb5;
}
.pdf-scroll {
  background-color: #e9e4d6;
}
.pdf-pages {
  background-color: #e9e4d6;
  padding: 14px;
}
.pdf-page-card {
  background-color: #fbf8f1;
  border: 1px solid #e2dccd;
  border-radius: 8px;
  padding: 8px;
}
.pdf-page-label {
  font-size: 11px;
  font-weight: 700;
  color: #5f6e63;
}
.pdf-page-frame {
  background-color: #ffffff;
  border: 1px solid #d6cfbf;
}
.pdf-page-picture {
  background-color: #ffffff;
}
/* 标注层透明：只画荧光笔 / 墨迹 / 矩形，不遮住下面的页面图像。 */
.pdf-page-canvas {
  background-color: transparent;
}
.pdf-hint {
  font-size: 11px;
  color: #5f6e63;
}
.pdf-status-error {
  background-color: #f7e3dc;
  color: #8f2f1d;
  border-radius: 8px;
  padding: 6px 8px;
}
/* 文献行里「打开 PDF」是外部查看器回退，弱化成描边按钮，避免和「阅读标注」抢注意力。 */
.pdf-external-fallback {
  border: 1px solid #d6cfbf;
  color: #5f6e63;
}
"#;

/// 载入主题。返回 false 表示没有可用的 display（无图形环境）。
pub fn install() -> bool {
    let Some(display) = gtk::gdk::Display::default() else {
        return false;
    };

    let provider = gtk::CssProvider::new();
    provider.connect_parsing_error(|_, section, error| {
        let start = section.start_location();
        eprintln!(
            "CSS 解析错误（第 {} 行，第 {} 列）：{error}",
            start.lines() + 1,
            start.line_chars() + 1
        );
    });
    provider.load_from_string(CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
    true
}
