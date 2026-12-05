# SciArk GTK 4 客户端（Linux，M2.3a + M2.3.2 + M2.4 + M2.5 + M3.2 + M3.3 + M3.4 + M4.1 + M4.2）

智研方舟 SciArk 的 Linux 原生客户端。纯 Rust + gtk4-rs（GTK 4.22）+ WebKitGTK 6.0
（只有应用内「校园登录」窗口使用 WebView），没有 legacy desktop；界面是浅色纸感的 SciArk
视觉，而非默认 Adwaita 紫。

当前里程碑对应 `docs/native/migration-architecture.md` 的 **M2.2 PDF 附件（导入 /
外部打开）+ M2.3a RIS 导入 + M2.3.2 应用内校园登录（WebKitGTK 6.0）+ M2.4 校园认证源
与学校选择 + M2.5 Gate M4 页面规则 + M3 写作舱基础 + M3.1 编译预览 + M3.2 模板 /
自动保存 / 版本历史 / 引用 + M3.3 结构化引用与标注层 + M3.4 应用内 PDF 标注与
参考文献页签 + M4.1 AI 设置与页面规则细化 + M4.2 计算任务**：

- 启动器：最近课题列表、新建课题、打开课题、刷新；
- 新建课题表单：标题、方向、核心问题、摘要、研究类型、初始阶段；
- 工作区：课题侧栏 + 12 个模块入口，M1 接通「研究工作台」，M2 接通「文献雷达」，
  M3 接通「写作舱」（草稿标题 / 章节列表 / LaTeX 源码与章节正文编辑，经
  `drafts.list/get/save` 读写 native core），M4 接通「计算任务」，其余模块为
  M4–M5 占位页；
- 已收入文献库：模块 02 顶部的「已收入文献」卡片经 `papers.list` 显示课题文献总数
  与最近 50 篇（标题 / 年份 / 期刊或会议 / 来源）；打开课题即读取，导入成功后立即刷新，
  空库与读取失败是两种独立状态；
- PDF 附件（M2.2）：卡片右上角「导入 PDF」用 GTK 文件选择器（只列 PDF）把本地 PDF 交给
  `papers.importPdf`，core 复制到数据目录并返回 `{paperId, title, hasPdf, pdfSize, duplicate}`；
  每行显示 PDF 徽标与大小（`PDF · 609 B` / `无 PDF`），有附件时可点「阅读标注」在
  应用内打开（M3.4，见下），也可点「打开 PDF」经 `papers.pdf` 取回真实路径并交给系统
  查看器（外部查看器，`pdftoppm` 缺失或渲染失败时这是回退入口）。重复导入（DOI 或
  标题相同）会挂到已有记录并显示「已挂到现有记录」，源文件不存在、超过 50 MiB、
  记录没有附件都显示 core 的真实错误；
- RIS 导入（M2.3a）：卡片右上角「导入 RIS」用 GTK 文件选择器（只列 `.ris`）读取本地
  UTF-8 文本（上限 10 MiB）交给 core 的 `papers.importRis`，固定带 `source: "campus"`
  与 `tags: ["Campus"]`；成功后显示 core 返回的「已导入 N 篇」/「M 条已存在」/「部分导入」
  三态中文状态并立即刷新 `papers.list`，core 版本过旧或拒绝文件时显示明确原因；
- 校园学校（M2.4）：文献库顶部「选择学校」用 `campus.searchSchools` 检索
  `name` / `roots` / WebVPN 主机 / 接入方式 / 入口数，点「使用该校」调用
  `campus.applySchool` 把选择写入 core 的设置；当前学校卡片显示 WebVPN 主机、
  产品、入口数、CARSI IdP 与派生时间。core 没有「清除学校」方法，因此界面只展示
  当前选择、不发送 `campus.school: null`，也不伪造清除按钮；
- 校园入口派生（M2.4）：文献库顶部「校园源」仍列出 core 的 33 条
  `literature.campusSources`；选中学校后，`campus-db-N` 行优先使用
  `campus.selectedSchool` 返回的 `templates[id]`（`campus.deriveEntry` 的派生 WebVPN
  地址，界面标「WebVPN 派生」），没有派生地址时回退到目录里的原始 `searchUrl`；
  每行提供「在应用内打开」（进 M2.3.2 的 WebKitGTK 窗口）与「系统浏览器」
  （`gtk::show_uri`）两个入口；SciArk 自身不读取或保存密码与 Cookie；
- 页面规则（M2.5，Gate M4）：文献库顶部「页面规则」管理 `campus.pageSchemas`
  的结果页提取规则：已保存列表可删除；「导入 JSON」页签从文件或粘贴框读入规则，
  本地校验十项选择器、`generatedBy` 与 `confidence` 后经 `campus.savePageSchema`
  保存；「探测生成」页签粘贴 legacy desktop/手工采集的 probe JSON，经
  `campus.proposePageSchema` 生成启发式规则、显示 confidence/notes 并可保存。
  「探测生成」页签仍接受粘贴的 probe JSON；M2.3.2 起也可以在应用内校园窗口直接
  「分析页面结构」，probe 来自同一个 `platforms/shared/campus-page.js` 桥；
- AI 设置（M4.1）：启动器标题栏「设置」→「AI」页签经 `ai.settings` /
  `ai.saveSettings` 读写 provider / baseUrl / model / temperature / maxTokens /
  enabled；密钥只写入数据目录的 `ai-key`（0600，仅本机文件，不是系统钥匙串），
  界面只显示「已配置/未配置」、不回显内容；「测试连接」会对 OpenAI 兼容的
  `/chat/completions` 发一次真实请求并显示耗时、模型、回复片段或中文错误。页面规则
  「探测生成」页签在多出「用 AI 细化」按钮：把 ≤2500 字符的 probe 摘要交给 AI，
  只接受探测里真实出现过的选择器，其余字段保留启发式值，保存时写
  `generatedBy:"ai"` 与 `aiModel`；
- 计算任务（M4.2）：模块 10 在**项目目录**内运行 Python / R / Shell 脚本。脚本路径经
  GTK 文件选择器限定在项目目录内（提交给 core 的是相对路径），参数按空白拆分并支持
  引号，超时 1–86400 秒；`jobs.create` 后由 `gio::Subprocess` 启动（stdout 与 stderr
  合并），主循环每 250ms 取一次日志、按 ≤4 Hz、单块 ≤60000 字符批量写
  `jobs.update.logChunk`；到达超时先 SIGTERM、宽限期后 `force_exit`；进程退出后扫描
  产物目录，把 `{name, bytes}` 随终态一次写回。启动页面时调用
  `jobs.reconcileInterrupted` 把上次残留的 queued/running 标为「已中断」，同一项目
  同时只允许一个任务；状态、运行时不可用与失败原因全部中文；
- 应用内校园登录（M2.3.2）：文献库「校园源」→ 行内「在应用内打开」进入
  「校园登录 · M2.3.2」窗口（GTK 4 + WebKitGTK 6.0，`webkit6` crate）。窗口有
  地址栏、后退/前进/刷新/停止，地址与每一次导航都先过**页面级白名单**：白名单由
  `literature.campusSources` 的来源域名 + 已选学校的 `roots`/`vpnHost`/派生入口
  组成，越界导航被拒绝并在提示条显示完整 URL 与中文原因（并建议改用系统浏览器）。
  「我已登录」先经桥脚本 `probe()` 读页面结构（`loginWall`/`captcha`），再按
  `CampusLoginGate` 的规则写入四键本地会话记录 `<数据目录>/campus-session.json`
  （`state`/`origin`/`sourceId`/`lastCheckedAt`，8 小时窗口、5 分钟时钟偏移；
  登录墙、验证码、越界地址一律记为 `blocked`，不算登录）。「提取文献」调用桥的
  `extract(50)` 后经 `papers.import` 收入当前课题（来源 `campus`）；「分析页面结构」
  生成规则并可直接保存/删除；「退出并清除」清除会话记录与 WebKit
  `WebsiteDataManager` 的 cookies/本地存储/缓存，并删除校园 WebView 配置目录
  （失败时如实分项报错）。会话只是本机记录，SciArk 不验证学校服务端会话；
- 写作舱：课题没有草稿时自动经 `drafts.save` 建一份三节空白骨架草稿，左侧草稿列表
  与章节列表、右侧「LaTeX 源码（主）」与「章节内容」两个页签；保存时把标题、章节与
  LaTeX 原文整体提交给 core，并显示 core 返回的更新时间与章节字数合计。界面明确标注
  「LaTeX 源码模式，模板 / 自动保存 / 版本 / 引用 M3.2」；
- 模板（M3.2）：「从模板新建…」读取 core 的 `drafts.templates`（article-en /
  ctexart-zh / report / ieee 四个静态目录，不依赖数据库），选定后用模板的
  `latexSource` 与 `sectionTitles` 调 `drafts.save` 建草稿并写入 `templateId`；
- 自动保存（M3.2）：编辑器或标题停止输入 1.5 秒后自动调 `drafts.save`，状态 chip 在
  「未保存 / 保存中… / 已保存」之间切换；恢复快照期间暂停自动保存，避免把旧内容写回；
- 版本历史（M3.2）：「版本历史」页签把当前草稿存成快照（`drafts.snapshot`，可填标签，
  留空由 core 命名「未命名快照」），列表来自 `drafts.versions`（最新在前，core 最多
  保留 30 条）。点「恢复」先弹确认框，确认后先显式调 `drafts.snapshot` 存一份
  「恢复前自动快照」再调 `drafts.restore`——core 不会隐式建快照，因此这一步由界面补上；
- 引用（M3.2）：「插入引用…」从 `papers.list` 勾选已入库文献，经 `papers.bibtex`
  取回稳定 key 与自洽的 `thebibliography` 块，在 LaTeX 源码的光标处插入
  `\cite{key}`（有选区则替换选区）；参考文献只保留一个
  `\section*{References}` + `thebibliography` 块，已出现过的 key 跳过，
  第二次插入时合并进同一块而不是再追加一份；
- 编译预览（M3.1）：第三个页签调用 core 的 `latex.status` 检测本机 Tectonic，调用
  `latex.compile` 把当前 LaTeX 原文编译为临时 PDF；界面显示引擎、耗时、PDF 路径与
  Tectonic 原始日志，LaTeX 报错按 core 返回的行号/消息列出。应用内不做 PDF 渲染，
  PDF 交给系统默认查看器（明确标注「外部预览」）；引擎不可用、编译失败、超时都显示
  真实原因，不会伪造成功或预览结果，也不会因编译修改草稿；
- 应用内 PDF 阅读器（M3.4）：文献库每行的「阅读标注」打开独立窗口，先用 `pdfinfo`
  读页数，再用 `pdftoppm -r 110 -png -f N -l N -singlefile` 把每一页渲染成 PNG
  （放在 `$XDG_RUNTIME_DIR/sciark-pdf-*` 或 `std::env::temp_dir()` 下的临时目录，
  关窗时整个目录删除）。页面用 `gtk::Picture` 显示，原 PDF 只读；缺 `pdfinfo` /
  `pdftoppm`（poppler-utils 未装）或渲染失败时，窗口显示中文原因与
  `sudo dnf install poppler-utils` 提示，并保留「外部打开」按钮交给系统查看器；
- 标注层（M3.4）：每页叠一层透明 `GtkDrawingArea`，坐标全部归一化到 0..1
  （换 DPI / 缩放不漂移）。四类标注——荧光笔（横/纵拖动一次算一条，多行时按拖动
  轨迹拆成多个 `quads`）、墨迹（自由笔画，最多 4000 点）、矩形、备注（弹出文本框，
  上限 2000 字）；五色（与 core 的样例色一致）、撤销当前页、清空当前页（先确认）、
  点选删除（命中框含 `rect`/`quads`/点集包围盒，细笔画有容差）。保存走
  `papers.saveAnnotation`（同 `id` 即更新，新建时 `id` 与时间戳由 core 生成），
  删除走 `papers.deleteAnnotation`；每次保存都用 core 回传的最新列表重绘，界面只
  回传收到的 annotation 对象，不手工拼 `createdAt`/`updatedAt`；
- 标注导出（M3.4）：工具条「导出带标注的 PDF…」弹简单对话框，可填 1 基页码范围
  （`1-3,5`，中英文逗号、`～`/`–` 都认）与「包含备注文字」，调 `papers.annotatedPdf`
  后提示真实输出路径，并提供「打开所在文件夹」。core 0.10.0 忽略 `pages` 且不返回
  `includedPages`，此时界面明确写出「页码范围没有被采纳，实际导出的是全文副本」，
  不假装按页导出；
- 参考文献页签（M3.4）：「结构化引用」页下半部分调 `drafts.bibliography`，按正文
  marker 首次出现顺序列条目（同篇论文的多个标记合并成别名），显示条目数、缺题名
  提示与正文里没有账本节点的孤立标记；「追加到 LaTeX 源码」把 core 返回的完整
  `thebibliography` 块插到 `\end{document}` 之前（旧的 `\section*{References}` 区块
  先整块替换，然后仍需保存）；「重新编号」先弹确认框，确认后调
  `drafts.renumberCitations`，只把 core 返回的 `text` 写回编辑器并在 `changed=true`
  时保存，界面同时列出 `[P7]→[P1]` 这样的映射与 `orphans` 里被跳过的标记；
- 存储恢复：core 返回 `storage_error` 时显示真实数据目录 / 数据库路径 / 失败类型，
  并允许另选一个可写数据目录，而不是静默空列表；
- 数据默认来自共享 Rust core（`core/sciark-core`，SQLite），请求/响应使用
  `protocol/native-core-v1.md` 的 JSON envelope；
- 也可用 `--fixture` 或 `--no-default-features` 以本地 JSON 样例独立运行
  （样例不联网：文献检索、文献库、草稿、版本、BibTeX 与 PDF 附件都会明确提示改用
  native core，模板目录是 core 的静态数据，样例后端照原样返回，不伪造其它数据）。

![启动器](screenshots/launch.png)

| 新建课题 | 工作区 |
| --- | --- |
| ![新建课题](screenshots/create-project.png) | ![工作区](screenshots/workspace.png) |

文献雷达（native core，真实 `literature.search`：Crossref / OpenAlex 各 20 条，去重后 10 条）：

![文献雷达](screenshots/literature.png)

勾选一条结果后经 `papers.import` 收入课题，界面显示 core 返回的入库/去重计数，
「已收入文献」卡片同时刷新为 `papers.list` 返回的真实总数：

![文献入库](screenshots/literature-imported.png)

关闭并重新打开课题后，文献库卡片在打开时重新调用 `papers.list`（不是进程内缓存）。
下图是 M2.3a 导入后的文献库：顶部状态行是 core 对 `papers.importRis` 返回的真实
计数（「已导入 2 篇 RIS 文献」），列表里是两条从 RIS 导入的记录（来源 `campus`、
标签 `Campus`、`无 PDF`）；课题里还有一条 M2.2 导入的 PDF 记录（`hasPdf` /
`pdfSize` 来自 core，滚动列表可见其「PDF · 609 B」徽标与「打开 PDF」按钮）：

![已收入文献](screenshots/library.png)

点「打开 PDF」后，`papers.pdf` 返回真实附件路径并交给系统默认查看器；界面标注
「外部查看器」，应用内不渲染 PDF。下图是 WSLg 里交给 Chromium 后的真实状态：

![打开 PDF](screenshots/library-pdf.png)

应用内校园登录（M2.3.2，真实 WebKitGTK 6.0 渲染 + 真实 `literature.campusSources`
白名单与会话记录）：下图在 WSLg 里加载 Google Scholar 首页，点「我已登录」后桥脚本
`probe()` 判定不是登录墙/验证码、来源在白名单内，于是写入「已登录」会话记录；状态行
与「本机会话」都显示本机记录的真实时间与来源：

![应用内校园登录](screenshots/m2_3_2-campus-login.png)

白名单拦截（同一窗口，地址栏输入 `https://example.com/`）：导航被拒绝，WebView
不加载该页，提示条显示完整 URL、「已拦截：来源 … 不在校园白名单内。」以及
「如学校登录需要其他域名，请改用「系统浏览器」」：

![白名单拦截](screenshots/m2_3_2-campus-blocked.png)

写作舱（native core，真实 `drafts.list/get/save`）：空白课题自动创建三节骨架草稿，
填入标题、LaTeX 原文与「引言」正文后保存；状态与字数为 core 返回结果：

![写作舱](screenshots/writing.png)

版本历史（M3.2，真实 `drafts.snapshot` / `drafts.versions`）：填入快照标签后点
「保存快照」，列表显示 core 返回的快照（标签、时间、标题、字数），每行可「恢复」：

![版本历史](screenshots/writing-versions.png)

模板（M3.2，真实 `drafts.templates`）：四个静态模板来自 core，含名称、id、说明与
章节清单；选定后调 `drafts.save` 写入 LaTeX 源码与 `sectionTitles` 建草稿：

![模板选择](screenshots/writing-template.png)

引用（M3.2，真实 `papers.list` / `papers.bibtex`）：勾选已入库文献后插入
`\cite{key}`，同时维护唯一的参考文献块；重复 key 跳过，第二次插入合并进同一块：

![插入引用](screenshots/writing-citation.png)

编译预览（native core，真实 `latex.status` / `latex.compile` + 本机 Tectonic）：
显示引擎状态、编译耗时、临时 PDF 路径、Tectonic 原始日志与 LaTeX 错误；PDF 明确
标注为外部预览，应用内不渲染、不伪造预览。下图是 M3.2 界面的真实编译：`已编译 ·
tectonic · 1831 ms`，PDF 40550 字节（Tectonic 缓存预热后一次成功；冷缓存首次编译
ctex 需联网取字体与宏包，可能超过 core 的 75 秒上限而返回 `compile_timeout`，
此时界面照实显示超时原因与日志，不伪造成功）：

![编译预览](screenshots/writing-compile.png)

应用内 PDF 标注（M3.4，真实 `pdfinfo` + `pdftoppm` 渲染，真实
`papers.annotations` / `saveAnnotation`）：两页样例 PDF 由 `papers.importPdf` 入库，
四条标注（荧光笔 / 墨迹 / 矩形 / 备注）先经 core 保存再打开阅读器，所以页面上的
高亮、笔画与备注标记全部来自 core 回传的标注数据；原 PDF 只读，状态行写明
「已渲染 2 页 · 4 条标注」：

![PDF 标注](screenshots/m3_4-pdf-reader.png)

同一次会话往下滚一点，四类标注就都在画面里：蓝色墨迹、橙色矩形框、紫色备注标记
（备注文本存在 core 的 `note` 字段，点标记后可在「删除选中 / 撤销本页」菜单里管理）：

![PDF 标注细节](screenshots/m3_4-pdf-reader-annotations.png)

导出对话框（`papers.annotatedPdf`）：页码范围与「包含备注文字」都是界面真实参数，
下图分别为默认全文与填入 `1` 之后的状态（截图链另外直接调用一次 core 验证语义：
全文 `pages=2 · includedPages=[]`，只导第 1 页 `pages=1 · includedPages=[1]`，
落盘文件用 `pdfinfo` 复核为 `Pages: 1`）：

| 导出对话框 | 填了页码范围 |
| --- | --- |
| ![导出对话框](screenshots/m3_4-pdf-export.png) | ![页码范围](screenshots/m3_4-pdf-export-pages.png) |

参考文献页签（M3.4，真实 `drafts.bibliography`）：正文里放 `[P1]` 与 `[P3]` 两个标记
且都指向同一篇文献，core 把它们合并成一条、后来的标记进 `aliases`；条目来自 core 的
`thebibliography`；「追加到 LaTeX 源码」只在 core 返回完整环境时可用，「重新编号」
先弹确认框（下图第二张），确认后才调 `drafts.renumberCitations` 并写回保存：

| 参考文献 | 重新编号确认 |
| --- | --- |
| ![参考文献](screenshots/m3_4-bibliography.png) | ![重新编号确认](screenshots/m3_4-renumber.png) |

M3.4 的截图链由 `SCIARK_M34_CAPTURE=1` 驱动：新建课题 → 生成两页样例 PDF 并
`papers.importPdf` 入库 → 经 `papers.saveAnnotation` 写入四条标注 → 用
`papers.annotatedPdf` 分别导全文与第 1 页做端到端核对 → 打开阅读器截图 → 点「导出带标注
的 PDF…」→ 切写作舱的「结构化引用」页保存含标记的正文、写入 `[P1]`/`[P3]` 引用节点、
生成参考文献并点「重新编号」。需要 poppler-utils 与真实图形会话（WSLg）：

```bash
SCIARK_M34_CAPTURE=1 \
SCIARK_DATA_DIR=/tmp/sciark-m34-data \
DISPLAY=:0 WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/run/user/1000 \
WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  cargo run -- --capture /tmp/sciark-m34-shots
```

core 返回 `storage_error` 时的恢复窗口（真实损坏数据库：schema_missing）：

![存储恢复](screenshots/storage-error.png)

> 以上截图来自 native core + 临时数据目录（`SCIARK_DATA_DIR=/tmp/sciark-m3-data`，
> M3.2 的五张为 `/tmp/sciark-gtk-m32/data4`；M3.4 的六张为 `/tmp/sciark-m34-final`，
> 用 `SCIARK_M34_CAPTURE=1` 在 WSLg 下重新生成；`library.png` / `library-pdf.png` 为
> M2.3a 的 `/tmp/sciark-gtk-m23a-capture6`，同一张图也保留了 M2.2 的 PDF 附件状态；
> 更早的 M2.2 数据目录为 `/tmp/sciark-gtk-m22` 与 `/tmp/sciark-gtk-m22b`），
> 不是样例数据；`sciark.db` 由 core 创建，
> 文献检索使用的是真实网络请求，PDF 附件由 core 复制进该数据目录。

## Fedora 依赖

在 Fedora 43/44（含 WSL 的 FedoraLinux-43）上：

```bash
sudo dnf install gtk4-devel webkitgtk6.0-devel pkg-config gcc rust cargo
# 中文界面所需的 CJK 字体
sudo dnf install google-noto-sans-cjk-fonts google-noto-serif-cjk-fonts
```

- `gtk4-devel` 会带入 glib/pango/gdk-pixbuf/graphene 的 pkg-config 文件；
  本项目由 cargo 直接构建，不额外调用 meson/ninja。
- `gcc` 同时用于 `rusqlite` 的 bundled SQLite（core 依赖），因此无需系统 sqlite-devel。
- 已验证版本：Fedora 44、GTK 4.22.1、rustc/cargo 1.96、Rust 2021 edition
  （本 crate `rust-version = 1.92`，对应 gtk4 0.11）。
- 编译预览需要 Tectonic（M3.1 不内置 TeX 引擎）。可用发行版包或 GitHub Release
  的静态二进制，确保 `tectonic` 在 `PATH` 中；也可用 `SCIARK_TECTONIC` 指向
  可执行文件，用 `SCIARK_TECTONIC_CACHE` 指定缓存目录。首次编译会下载 TeX 资源，
  需要网络；GTK 不会因未安装 Tectonic 而阻止草稿编辑与保存，只会禁用编译并显示原因。
- 应用内 PDF 阅读器（M3.4）是**运行期**依赖 poppler-utils，不是构建依赖：

  ```bash
  sudo dnf install poppler-utils   # 提供 pdfinfo 与 pdftoppm
  ```

  Debian/Ubuntu 同名包也是 `poppler-utils`。GTK 不链接 libpoppler，而是调用这两个
  命令行工具：`pdfinfo` 只用来读 `Pages:`，`pdftoppm` 负责把单页渲染成 PNG。
  没有它们时程序照常构建、测试与运行，只是阅读器窗口会显示「找不到 pdfinfo」/
  「找不到 pdftoppm」的中文提示与安装命令，并把「外部打开」按钮留在工具条上，
  用系统默认查看器兜底（不得伪造页面或静默失败）。

检查环境：

```bash
pkg-config --modversion gtk4          # 4.22.1
pkg-config --modversion webkitgtk-6.0 # 2.52.1
cargo --version                       # 1.96.0
```

## 构建与运行

仓库布局：本 crate 在 `platforms/linux/sciark-gtk`，共享 core 在
`core/sciark-core`，通过相对路径依赖链接。

```bash
cd platforms/linux/sciark-gtk
cargo build                        # debug，链接 native core
cargo build --release              # 发布
cargo run                          # 启动图形界面
```

仓库位于 Windows 盘（WSL 的 `/mnt/d`，9p 挂载）时，建议把编译产物放到 Linux
文件系统，可显著缩短增量构建时间，也避免 cargo 的 “performance hint”：

```bash
CARGO_TARGET_DIR=/home/$USER/.cache/sciark-gtk-target \
  cargo build --offline
```

首次构建会下载 core 的依赖（reqwest/rustls/rusqlite 等）；依赖就绪后
`--offline` 即可完成构建与测试。仅用内嵌样例、完全不依赖 `core/`：

```bash
CARGO_TARGET_DIR=/home/$USER/.cache/sciark-gtk-target \
  cargo build --no-default-features --offline
```

在 WSL 里从 Windows 终端构建（仓库挂载在 `/mnt/d`）：

```bash
wsl -d FedoraLinux-43 -- bash -lc \
  'cd /mnt/d/Users/wenyu/Documents/Dev/SciArk/platforms/linux/sciark-gtk && \
   CARGO_TARGET_DIR=/home/$USER/.cache/sciark-gtk-target cargo build --offline'
```

### 验证

```bash
CARGO_TARGET_DIR=/home/$USER/.cache/sciark-gtk-target cargo test --offline
# 146 passed：envelope / fixture（含 M3.2 模板目录、版本方法、M3.3 引用方法与
# M2.2 PDF、M2.3a RIS 方法的 unavailable，以及 M2.4/M2.5 campus 方法的
# unavailable）/ native core 往返
# （含 drafts.templates / papers.bibtex / snapshot / restore / papers.importPdf /
# papers.pdf / papers.importRis / campus.searchSchools / campus.applySchool /
# campus.selectedSchool / campus.proposePageSchema / campus.pageSchemas /
# campus.savePageSchema / campus.deletePageSchema / drafts.citations /
# drafts.saveCitation / drafts.deleteCitation）/
# M2 契约参数 / papers.list / M2.2 PDF 导入与打开的契约参数、徽标与大小文案、
# 文件名→标题、pdf 错误文案、官方样例负载解析 /
# M2.3a RIS 导入与去重契约参数、campus/Campus 固定来源标签、BOM/空文件/超限提示、
# 成功·全部重复·部分重复三态文案与错误文案 /
# M2.4 学校检索与选择契约参数、共享 native-m2_4 样例、学校卡片与入口 URL 文案 /
# M2.5 页面规则解析/裁剪/错误文案、保存·列表·删除·探测契约参数、共享
# native-m2_5 样例（真实 core 0.9.0 响应）/
# M3 drafts 契约参数与草稿信封 /
# M3.1 latex.status·latex.compile 契约与错误文案 / M3.2 drafts.templates·
# drafts.versions·drafts.snapshot·drafts.restore·papers.bibtex 契约参数 /
# 模板章节键、\cite 收集、\bibitem 解析、参考文献块去重与重建、CJK 字符偏移 /
# M3.3 结构化引用纯逻辑：默认 [P<n>] 按 papers.list 序号、同一篇复用同一标记、
# 定位符/前缀 trim 与 200 字符裁剪、光标处插入与空白补位（CJK 字符偏移）、空标记
# 拒绝、按标记序号排序（无号在后、同号按 createdAt）、标签拼接、正文缺标记与
# 孤儿标记提示、删除后列表刷新、错误文案，以及共享 native-m3_3 样例 /
# 截图样例 PDF 的结构（头、页面对象、xref 偏移、%%EOF）/ storage_error 解析 /
# M2.3.2 校园窗口纯逻辑：session 四键往返与 fail-closed（坏 JSON/未知 state/坏 origin/
# 坏时间戳）、8 小时窗口与 5 分钟时钟偏移、ISO-8601 解析与格式化、URL/origin 规范化、
# 白名单构建与拒绝（file://、javascript:、空地址、非白名单域名、域名后缀伪装）、
# 登录门禁六分支（未加载/协议/白名单/探测不可用/验证码/登录墙/允许）、probe 与
# extract 解析（空 title 跳过、作者去重、year 0→None、50 条上限）、地址补全、
# 退出并清除的结果矩阵、配置目录删除守卫
```

其中 `backend::native::tests::native_core_round_trips_contract_methods` 会在临时目录
创建真实 `sciark.db`，走完 `version → bootstrap → create → list → open →
papers.import → papers.list → drafts.list/get/save → drafts.templates →
papers.bibtex（含 not_found）→ drafts.snapshot → drafts.versions →
drafts.restore（含 not_found）→ papers.importPdf → papers.pdf（含 not_found）→
papers.importRis → papers.list → campus.searchSchools → campus.applySchool →
campus.selectedSchool → campus.pageSchemas → campus.proposePageSchema →
campus.savePageSchema → campus.deletePageSchema → drafts.citations →
drafts.saveCitation → drafts.deleteCitation → latex.status`，验证客户端序列化与
core 方法表一致，并核对真实语义：模板 id 顺序为 article-en / ctexart-zh / report / ieee、
`papers.bibtex` 保持请求顺序且每个条目都有 `\bibitem{key}`、快照标签留空时由 core
命名为「未命名快照」、恢复不改 `createdAt` 也不会隐式新建快照、
`papers.importPdf` 会把 PDF 复制进数据目录并让 `papers.list` 出现 `hasPdf`/`pdfSize`、
`papers.pdf` 返回的文件真实存在且大小一致、重复导入挂到同一条记录（`duplicate:true`）、
缺失的源文件是 `invalid_params`；`papers.importRis` 导入两条 RIS 后
`{imported:2, duplicates:0}`、`papers.list` 总数从 3 变为 5 且 RIS 行的 `source` 为
`campus`、`tags` 含 `Campus`，第二次导入同一条目为 `{imported:0, duplicates:2}`、
总数不变；M2.4 的学校检索返回 QUST 的 `roots` / `vpnHost` / `entryCount`，
`campus.applySchool` 的 `templates` 含 `campus-db-1` 且 `campus.selectedSchool` 读回
同一选择；M2.5 的 probe 生成规则 `generatedBy` 恒为 `heuristic`、confidence 在
0.2–0.9，保存后列表包含该 id，删除后 `deleted:true` 且列表不再包含它；
M3.3 的引用节点在真实 `draft_citations` 表里往返：缺省 `marker` 由 core 按
`papers.list` 的 1 基序号补成 `[P1]`、定位符两端空白被 trim、250 个字符的定位符
回来只剩 200 个字符、同一 id 再保存是更新（条数不变且保留 `createdAt`）、不存在的
`paperId` 是 `not_found`、删除返回 `deleted:true` 且列表少一条，再删一次是幂等的
`deleted:false`
（core 尚未实现某个方法时该分支按契约错误跳过，不产生假数据）。

### 命令行参数

| 参数 | 作用 |
| --- | --- |
| `--fixture <path>` | 改用本地 JSON 样例（默认走 native core） |
| `--capture <dir>` | 截图模式：依次保存 `launch.png`、`create-project.png`、`workspace.png`、`literature.png`、`literature-imported.png`、`library.png`、`library-pdf.png`、`writing.png`、`writing-versions.png`、`writing-template.png`、`writing-citation.png`、`writing-citations.png`、`writing-citations-source.png`、`writing-citations-deleted.png`、`writing-compile.png` 后退出；设置 `SCIARK_CAMPUS_CAPTURE=1` 时只截校园窗口，设置 `SCIARK_M34_CAPTURE=1` 时只截 M3.4 的阅读器 / 导出 / 参考文献流程，设置 `SCIARK_JOBS_CAPTURE=1` 时只截 M4.2 的计算任务页与一次真实 Python 任务（`m4_2-jobs-page/running/finished.png`，见下） |
| `--capture-delay <ms>` | 截图前等待首帧的时间，默认 1200 |
| `--keep-open` | 截图后不退出，便于人工检查 |
| `--help` / `--version` | 帮助 / 版本 |

截图模式使用 GTK 自身的 `GskRenderer::render_texture`，不依赖 `grim`、
`gnome-screenshot` 等外部工具，方便在 WSLg 中做冒烟验证。文献页会真的发起一次
`literature.search`（等待最多 16 秒）并尝试导入第一条结果，随后关闭并重开课题，
验证 `papers.list` 与 `drafts.list/get/save` 在打开课题/保存草稿时的真实读写；
重开课题前会用与界面按钮相同的代码路径（`library::import_pdf_path` →
`papers.importPdf`）导入一份脚本生成的最小 PDF，再走 `library::import_ris_path` →
`papers.importRis` 导入两条脚本生成的 RIS 记录，因此 `library.png` 是真实
`papers.list` 的 `hasPdf`/`pdfSize` 与 `papers.importRis` 计数（「新增 2 · 重复 0」）
渲染结果，`library-pdf.png` 是点「打开 PDF」后
`papers.pdf` 返回真实路径并交给系统查看器的状态；
写作页会先改一段 LaTeX 但**不点保存**，验证 1.5 秒防抖自动保存（日志里可看到
`未保存 · 有未保存修改` → `已保存 · 已保存 · <core 时间>`），再真实建快照
（`drafts.snapshot` → `drafts.versions`），随后打开模板与引用两个独立对话框分别
截图（对话框是独立 toplevel，按标题截图后关闭，不改变草稿）；接着切到 M3.3 的
「结构化引用」页，选中第一篇已入库文献、填好 `p. 12` / `see `，点「插入引用」真实
调用 `drafts.saveCitation`（截 `writing-citations.png`，列表里是 core 返回的节点），
再切回源码页截 `writing-citations-source.png`（正文末尾确实多了 `[P1]`），最后删掉
该节点截 `writing-citations-deleted.png`（列表回到 0 条，页面同时提示「引用列表为空，
但正文里还有 1 个没有节点的标记：[P1]」）；之后真实调用
`latex.compile`，轮询到成功/失败终态后截 `writing-compile.png`（最多等 100 秒），
因此需要网络、可写的 core 数据目录与本机 Tectonic：

```bash
SCIARK_DATA_DIR=/tmp/sciark-m32-data \
SCIARK_TECTONIC=$HOME/.local/bin/tectonic \
  cargo run -- --capture /tmp/sciark-m32-capture
```

没有 Tectonic 时程序仍可编译/测试，截图中的编译页会显示真实的引擎不可用状态与
安装提示，而不会伪造 PDF 或成功状态。冷缓存下 Tectonic 首次编译 ctex 文档需要
联网下载 bundle，可能超过 core 的 75 秒上限而返回 `compile_timeout`——界面会照实
显示超时原因与日志，不会把超时当成功。

用样例后端截图（不联网，文献检索、文献库、草稿与版本都会显示 “unavailable” 错误条，
样例后端不伪造文献或草稿；模板目录是 core 的静态数据，样例后端照原样返回）：

```bash
cargo run -- --fixture ../../shared/linux/bootstrap.fixture.json \
  --capture /tmp/sciark-capture
```

### 校园窗口截图（M2.3.2）

`SCIARK_CAMPUS_CAPTURE=1` 让 `--capture` 只做校园窗口：打开 `SCIARK_CAMPUS_URL`
（缺省用 `campus-db-1` 的入口，即 Web of Science 检索页），等待
`SCIARK_CAMPUS_WAIT_MS`（默认 18000）毫秒，保存整窗 `m2_3_2-campus-login.png` 与
WebKit 页面本体 `m2_3_2-campus-login-page.png`。可选
`SCIARK_CAMPUS_ACTION=campus-mark-signed-in|campus-analyze|campus-extract` 在截图前
真实点击对应按钮（再等 2.6 秒），因此能截到会话记录、规则对话框或导入结果的真实状态：

```bash
SCIARK_CAMPUS_CAPTURE=1 \
SCIARK_CAMPUS_URL=https://scholar.google.com/ \
SCIARK_CAMPUS_ACTION=campus-mark-signed-in \
SCIARK_DATA_DIR=/tmp/sciark-campus-data \
SCIARK_CAMPUS_WAIT_MS=12000 \
  cargo run -- --capture /tmp/sciark-campus-capture
```

WebKitGTK 需要真实的图形会话（WSLg 的 `DISPLAY`/`WAYLAND_DISPLAY`）；WSL 下
`WEBKIT_DISABLE_DMABUF_RENDERER=1` 是常见的兼容开关（客户端在检测到 WSL 且变量
未设置时会自动设置它，也可手动设 `WEBKIT_DISABLE_COMPOSITING_MODE=1` 排查渲染问题）。
本仓库的两张 M2.3.2 截图来自 native core + 临时数据目录 `/tmp/dataA`
（会话记录 `/tmp/dataA/campus-session.json`），页面是真实网络请求。

### 数据位置

native core 从环境变量解析数据库位置（与 Windows/Android 客户端一致）：

1. `SCIARK_DB_PATH`（显式数据库文件）；
2. `SCIARK_DATA_DIR` / `SCIARK_USER_DATA`（目录下的 `sciark.db` 与 `settings.json`）；
3. 默认平台数据目录。

存储恢复窗口中选择的新目录会写入用户配置（`$XDG_CONFIG_HOME/sciark-gtk/data-dir.txt`
或 `~/.config/sciark-gtk/data-dir.txt`），下次启动自动生效；显式设置的环境变量
仍然优先。

冒烟测试可以用临时目录，避免污染真实课题库：

```bash
SCIARK_DATA_DIR=/tmp/sciark-data cargo run
```

`--capture` 在空课题库上会通过新建表单真实创建一个课题再截图，因此全新数据目录
也能得到完整的启动器 / 工作区 / 文献页证据。

### WSLg

需要 WSLg 提供 `DISPLAY=:0` 或 `WAYLAND_DISPLAY=wayland-0`。没有图形会话时，
程序会给出明确错误而不是 panic。Vulkan 软渲染可能打印
`libvulkan_powervr_mesa` / `MESA: error: Zink ...` 警告，属于 WSLg 环境噪音，
不影响 GL/软件渲染与截图。

## 数据后端

`Transport` 是唯一的数据出入口，界面只依赖 `backend::CoreClient`：

- **Native**（默认）：`src/backend/native.rs` 把请求交给
  `sciark_core::Core::dispatch`，由 core 解析方法、读写 SQLite。GTK 层没有任何
  业务逻辑，也不直接打开数据库。
- **Fixture**（`--fixture` / `--no-default-features`）：`src/backend/fixture.rs`
  实现同一套 envelope，数据来自 `platforms/shared/linux/bootstrap.fixture.json`
  （编译期内嵌，可用 `SCIARK_GTK_FIXTURE` 覆盖）。新建课题只在该进程内可见。

两种后端使用相同的 `Protocol v1` 信封与方法表：

`core.version`、`app.bootstrap`、`projects.list`、`projects.open`、
`projects.create`、`settings.get`、`literature.sources`、`literature.search`、
`papers.import`、`papers.list`、`papers.importPdf`、`papers.pdf`、`papers.importRis`、
`papers.bibtex`、
`drafts.list`、`drafts.get`、`drafts.save`、`drafts.templates`、`drafts.versions`、
`drafts.snapshot`、`drafts.restore`、`drafts.citations`、`drafts.saveCitation`、
`drafts.deleteCitation`、`latex.status`、`latex.compile`、
`literature.campusSources`、`campus.registry`、`campus.searchSchools`、`campus.school`、
`campus.deriveEntry`、`campus.selectedSchool`、`campus.applySchool`、
`campus.pageSchemaContract`、`campus.proposePageSchema`、`campus.pageSchemas`、
`campus.savePageSchema`、`campus.deletePageSchema`。

`literature.search` 由 core 负责网络、超时、去重与 DOI 归一化；单个来源失败时
仍返回 `ok:true`，GTK 层按 `reports` 渲染每个来源的 ok/empty/error 状态。
`papers.import` 只发送用户勾选的归一化记录，入库与去重同样由 core 完成。

`papers.list` 参数是 `{projectId, limit, offset}`（`limit` 默认 50，范围 1–200；
`offset` 默认 0），返回 `{total, papers:[…]}`，按入库时间倒序、同一时间按 id 升序。
`papers` 表尚不存在时返回空列表而不是错误；客户端只渲染当前页，总数大于已显示
条数时在卡片底部标注还有更多。样例后端对 `papers.list` 返回 `unavailable`，
不返回任何编造文献。

M2.2 的 PDF 附件使用三个方法：`papers.importPdf {projectId, sourcePath, title?,
authors?, year?, doi?}` → `{paperId, title, hasPdf, pdfSize, duplicate}`、
`papers.pdf {projectId, paperId}` → `{path, size, fileName}`，以及 `papers.list` 新增的
`hasPdf` / `pdfSize` 两个只读列（旧 core 不返回时按 `false` / 缺省处理，界面显示
「无 PDF」）。GTK 只传本地路径，PDF 由 core 复制到 `<dataDir>/attachments/<uuid>.pdf`
并做 50 MiB 上限与重复检测：DOI 归一化后相同、或标题归一化后相同即视为同一条文献，
`duplicate:true` 且 PDF 挂到已有记录上，列表中不会多出一行。源文件不存在、不是 PDF、
超过上限都是 `invalid_params`；`papers.pdf` 找不到附件是 `not_found`——客户端按 code
显示不同文案，不把失败当成功。样例后端对这两个方法返回 `unavailable`。

M2.3a 的 RIS 导入使用 `papers.importRis {projectId, ris, source?, tags?}` →
`{imported, duplicates}`。GTK 只读取本机 UTF-8 文本（去掉 BOM、拒绝空文件与超过
10 MiB 的文件），固定发送 `source: "campus"` 与 `tags: ["Campus"]`；RIS 记录
（`TY`/`TI`/`AU`/`PY`/`DO` 等）的解析、DOI 与标题去重、500 条上限都由 core 完成，
客户端不解析条目、不伪造计数。`imported` / `duplicates` 决定「已导入 / 全部已存在 /
部分导入」三态；`method_not_found` 显示「需要 sciark-core 0.7.0」，
`invalid_ris` / `ris_too_large` / `too_many_records` / `not_found` / `storage_error`
分别给出中文原因。导入成功后立即用 `papers.list` 刷新计数与列表。样例后端对
`papers.importRis` 返回 `unavailable`，不产生任何编造记录。

M2.4 学校选择使用 `campus.searchSchools {query, limit}` →
`{query, total, schools:[CampusSchoolSummary]}`、`campus.selectedSchool {}` →
`{school: CampusSchoolSelection|null}` 与 `campus.applySchool {name}` →
`{school, settings}`。客户端把 `limit` 固定为 30，学校行显示 `name` / `roots` /
`vpnHost` / `vpnProduct` / `access` / `entryCount`，`access` 映射为
WebVPN / CARSI / 门户 / 无认证；应用后当前学校卡片显示 `vpnHost`、`vpnType`、
`entryCount`、`carsiIdp` 与 `derivedAt`。`CampusSchoolSelection.templates` 是
`campus-db-N` / `cnki` / `wanfang` / `scholar` 到派生 URL 的映射（没有 WebVPN 时为空），
校园源对话框只在模板存在时替换目录 URL，并标「WebVPN 派生」；其余仍用目录里的
`searchUrl`。core 目前没有清除学校的方法，客户端不会写 `campus.school: null`，
界面也不显示不可用的清除按钮。

M2.5 页面规则使用 `campus.pageSchemas {}`、`campus.savePageSchema {schema}`、
`campus.deletePageSchema {id}` 与 `campus.proposePageSchema {probe}`。
`CampusPageSchema` 的 `id` 为空时由 core 生成 UUID，同一 id 重复保存是 upsert；
客户端本地校验十项选择器均为字符串、item/title/link 非空、`generatedBy` ∈
`heuristic` / `ai` / `user`、`confidence` 是 0.0–1.0 的有限数、`url` 非空，并把
选择器裁剪到 400 字符，然后才发给 core；core 仍会做自己的规范化。探测页签发的是
legacy desktop/手工采集的 probe JSON（`url` 必填），返回的规则 `generatedBy` 恒为
`heuristic`，confidence 在 0.2–0.9，界面展示 `notes` 且保存前不伪造规则。样例后端对
M2.4/M2.5 方法返回 `unavailable`，不返回编造的学校或规则。

M3 写作舱使用 `drafts.list {projectId}`、`drafts.get {projectId, draftId?}` 与
`drafts.save {projectId, draft}`。`drafts.list` 返回按更新时间倒序的草稿摘要
（标题、字数、章节数、更新时间）；`drafts.get` 省略 `draftId` 时取最新草稿，
项目没有草稿返回 `not_found`；`drafts.save` 是 upsert，core 生成 id 与时间戳、
按 CJK/拉丁词重算字数，并返回落库后的 `DraftDocument`。`DraftDocument` 没有顶层
`wordCount`，字数在 `sections[].wordCount` 中，写作舱未修改时显示各节字数合计。
空课题首次打开写作舱时，客户端会显式调用 `drafts.save` 建一份「引言 / 方法 / 结论」
空白骨架草稿，再按 core 返回的 id 读取，不伪造本地草稿。样例后端对三个 `drafts.*`
方法返回 `unavailable`。

M3.2 模板来自 `drafts.templates {}`：core 返回固定顺序的四个静态模板
（`article-en`、`ctexart-zh`、`report`、`ieee`），每个含 `id`、`name`、`description`、
`language`、`latexSource` 与 `sectionTitles`，不读写数据库。客户端点「用此模板新建」
时把该模板的 `latexSource` 原样作为草稿源码，`sectionTitles` 按顺序转换为章节
（键为 `section-1`…，标题为空的条目跳过，最多 200 节），并连同 `templateId`
一起交给 `drafts.save`。样例后端按契约返回同一份模板目录（静态数据，不需要 DB）。

M3.2 版本历史使用 `drafts.versions {projectId, draftId}` → `{versions:[…]}`、
`drafts.snapshot {projectId, draftId, label?}` → `{version}` 与
`drafts.restore {projectId, draftId, versionId}` → `{draft}`。`versions` 按
`createdAt` 倒序（最新在前）、core 最多保留 30 条，表尚未建立时返回空数组而不是错误；
`snapshot` 的 `label` 留空时由 core 命名为「未命名快照」，上限 120 字，且不会改动
草稿本身；`restore` 恢复标题、章节、LaTeX 原文与 `templateId`，保留 `createdAt`，
**不会隐式创建快照**——因此界面在恢复前会先显式调 `drafts.snapshot` 存一份
「恢复前自动快照」，先弹确认框，且该快照失败时直接取消恢复，不让旧版本覆盖未备份
的内容。样例后端对这三个方法返回 `unavailable`。

M3.2 引用使用 `papers.bibtex {projectId, ids}` → `{entries:[…], thebibliography}`。
请求字段名是 `ids`（不是 `paperIds`），一次最多 200 个、去重保序，任一条目不存在则
整体 `not_found`；返回的 `entries` 保持请求顺序，每条带由 core 生成的稳定 `key`
与 `bibtex`，`thebibliography` 是可直接编译的自洽块（不依赖外部 `.bib` 文件）。
客户端在 LaTeX 源码的光标处插入 `\cite{key}`（有选区则替换选区），并把
`thebibliography` 中的 `\bibitem` 合并进唯一的
`\section*{References}` + `thebibliography` 块：已引用过的 key 跳过，第二次插入只
合并新条目、重建同一块，不会出现两份参考文献列表。样例后端对该方法返回
`unavailable`。

M3.3 结构化引用使用 `drafts.citations {projectId, draftId}` → `{citations:[…]}`、
`drafts.saveCitation {projectId, draftId, citation}` → `{citation, citations}` 与
`drafts.deleteCitation {projectId, draftId, id}` → `{deleted, citations}`。节点是
`{id, paperId, marker, key, prefix, suffix, locator, createdAt}`（camelCase）：
`id` 留空时由 core 生成 UUID，`marker` 留空时由 core 按该文献在 `papers.list` 里的
1 基序号补成 `[P<n>]`，`marker` / `key` / `prefix` / `suffix` / `locator` 两端 trim
并裁剪到 200 字符，同一 `id` 再保存是更新（保留 `createdAt`），`paperId` 不在当前
课题里是 `not_found`，删除不存在的 id 是幂等 `deleted:false`；读取不会建表，表不存在
时返回空数组。写作舱新增「结构化引用」页：单选的已入库文献列表（显示 `[P<n>]` 与
作者/年份/来源）、可选定位符与前缀、`插入引用` 把 core 返回的 `marker` 写到 LaTeX
源码的光标处（前一字符不是空白时补一个空格，光标落在标记之后，CJK 按字符而不是字节
计算偏移），并立即用返回的 `citations` 刷新列表；每行显示文献标题、`[P1] · p. 12`、
core 时间戳与「删除」按钮。删除只删 core 节点、**不改 LaTeX 源码**，因此页面会明确
区分三种状态：标记齐全、正文里找不到 N 个标记（提示点「插入引用」补回）、以及
正文里还有 N 个没有节点的标记（删节点后会出现，重新插入会补回记录）。引用保存失败
时正文一个字符都不改，错误按 `method_not_found` / `unavailable` / `not_found` /
`invalid_params` / `storage_error` 分别给出下一步。样例后端对三个方法返回
`unavailable`，不伪造任何引用节点。

M3.1 编译预览使用 `latex.status {}` 与 `latex.compile {source, documentId?}`。前者
返回 `{available, engine, binary, cacheDir, reason}`：GTK 在进入写作舱和切到
「编译预览」页时都会读取，`available:false` 时禁用编译按钮并显示 core 给出的原因和
安装提示。后者把当前 LaTeX 原文（不是磁盘上的草稿副本）交给 core，成功时返回
`compiled:true` 与标准 base64 的 `pdfBase64`，LaTeX 语法错误时仍返回 `ok:true` 和
`compiled:false`、`log`、`errors`；只有缺少 Tectonic 才是 `engine_unavailable`，
超过 75 秒是 `compile_timeout`。GTK 只把 base64 解码成临时 PDF
（`$TMPDIR/sciark-preview-<pid>-<draft id>.pdf`）并交给系统默认查看器，应用内不渲染
PDF；编译不会改动草稿或上次成功预览，失败时仍保留上一份 PDF。样例后端对两个
`latex.*` 方法返回真实的不可用原因，不生成假 PDF。

core 打开数据库失败时返回 `storage_error`，`error.data` 带
`{dataDir, dbPath, storage:{kind,writable,dbExists}, projects}`。客户端据此显示
存储恢复窗口，可另选可写目录（写入用户配置的 `sciark-gtk/data-dir.txt`，并设置
`SCIARK_DATA_DIR` 后重试），不会静默展示空列表。

## 代码结构

```
src/
  main.rs              入口
  theme.rs             SciArk 浅色主题（GTK CSS，非 Adwaita 默认）
  format.rs            阶段/研究类型/模块目录、ISO-8601 时间格式化
  backend/
    envelope.rs        JSON 信封编解码
    mod.rs             契约类型、CoreError、Transport、CoreClient
    ai.rs              M4.1：AI 设置/密钥（0600）/OpenAI 兼容 HTTP/probe 摘要与细化合并
    native.rs          core/sciark-core 适配（默认）
    fixture.rs         本地样例传输层
  app/
    mod.rs             Options、AppState、后端选择、窗口控件、全局错误对话框
    launch.rs          启动器：最近课题 + 新建/打开
    create_dialog.rs   新建课题表单
    workspace.rs       工作区：模块侧栏 + 研究工作台
    literature.rs      M2 文献雷达：来源勾选、检索、结果与入库
    library.rs         M2.1 已收入文献 + M2.2 PDF 附件 + M2.3a RIS 导入：计数、分页列表、导入、徽标、外部打开
    campus.rs          M2.4/M2.5：学校选择与当前学校卡片、派生校园入口、页面规则导入/探测/保存/删除
    campus_browser.rs  M2.3.2：WebKitGTK 6.0 校园窗口、白名单、登录门禁、本地会话、提取/分析/退出并清除
    writing.rs         M3/M3.1/M3.2/M3.3 写作舱：草稿、章节、模板、自动保存、版本历史、BibTeX 引用、结构化引用节点、编译预览
    settings.rs        M4.1：设置窗口（通用信息 + AI 页签：设置/密钥/连接测试）
    jobs.rs            M4.2：计算任务（运行时探测、脚本/参数、日志分批、超时与产物）
    storage.rs         storage_error 恢复：数据目录 / 数据库路径 / 另选目录
    capture.rs         截图模式编排（含 M4.2 的真实 Python 任务）
```

## 已知限制

- 模块 01、03–05、07–09、11 为 M4–M5 占位，点击只展示里程碑说明。
- 写作舱只做「LaTeX 源码模式」：保存 LaTeX 原文与章节正文；LaTeX 与章节正文是
  两份独立字段，不自动双向同步。M3.1 的编译预览只把 PDF 交给系统外部查看器，应用内
  不嵌入 PDF 渲染，也不做模板排版或版式预览；Tectonic 缺失或编译失败时明确显示原因，
  不伪造成功。
- M3.2 的自动保存是 1.5 秒防抖后在 UI 线程同步调用 `drafts.save`：大文档保存时界面会
  短暂阻塞（本项目草稿量级下为毫秒级），恢复快照、切换草稿与新建草稿期间暂停自动保存，
  避免把旧内容写回。版本快照由 core 落库，最多保留 30 条，客户端不做无限历史。
- M3.2 的引用是「纯文本文献块」：`thebibliography` 直接写进 LaTeX 源码，不生成
  `.bib` 文件、不调用 BibTeX/biblatex；已存在的 `\cite`/`\bibitem` 只做去重与合并，
  不重排编号、不改写用户手写的条目文本。恢复快照会整体覆盖标题、章节与 LaTeX 原文。
- 写作舱不提供草稿删除与跨草稿复制；保存始终是整稿提交（标题 + 全部章节 + 源码）。
- M3.3 的结构化引用只解决「正文标记 ↔ core 引用节点」的对照：`[P<n>]` 是纯文本，
  删节点不会删源码、删源码也不会删节点（页面按缺标记/孤儿标记两种状态提示）；
  引用页的文献列表最多读 200 篇（`papers.list` 单页上限），暂不支持搜索/翻页，
  也不生成 `\cite{}`、`\bibitem` 或参考文献编号——那是 M3.2 的 BibTeX 路径。
- M2 只开放 Crossref / OpenAlex 两个来源；Europe PMC、校园/知网等来源由 core
  标记为不可用，界面只显示原因，不伪造结果。
- 文献检索不下载 PDF、不需要账号或密钥；结果只取元数据。
- 已收入文献库一次只显示最近 50 篇（`papers.list` 单页），卡片底部用 `total`
  标注课题真实总数；翻页/搜索留待后续里程碑。
- M2.2 只做「导入本地 PDF + 交给系统查看器」：应用内不渲染 PDF、不做批注/页码跳转，
  也不提供删除附件或替换附件的按钮（重复导入会挂到已有记录）。PDF 由 core 复制进
  数据目录（上限 50 MiB），因此移动或删除原始文件不影响附件；但要备份课题数据目录
  才能带走附件。
- `papers.importPdf` 的标题默认取文件名（去掉 `.pdf`），需要作者/年份时由 core 或后续
  里程碑补全；本里程碑界面不提供「导入时填写元数据」的表单。
- M2.3a 的 RIS 导入只接受本机 UTF-8 文本文件（10 MiB / 500 条上限由 core 执行），
  不支持在线抓取 RIS 或 GBK/Big5 等其它编码；来源固定为 `campus`、标签固定为
  `Campus`，界面暂不提供修改来源/标签的表单，也不做导入预览或逐条勾选。
- M2.3.2 的校园窗口**只验证渲染与本地门禁，尚未在 WSL 上用真实学校账号走完整登录**：
  已实测 WebKitGTK 6.0 能真实渲染校园页（Google Scholar 首页）并完成「我已登录」的
  probe/门禁/会话写入，也实测了白名单拦截页；但学校统一身份认证的账号密码、验证码、
  WebVPN 门户与 CARSI 跳转仍需在有真实账号的桌面会话里人工验证。会话记录是本机状态
  （8 小时窗口），客户端不验证学校服务端会话，也不保存密码、Cookie 或令牌。
- 白名单从 `literature.campusSources` 与已选学校派生：学校登录若跳到白名单之外的
  域名（例如统一认证/邮箱/二次验证域名），导航会被拒绝，此时按提示改用「系统浏览器」
  完成登录并导出 RIS。页面若设置严格 CSP，桥脚本可能注入失败，窗口会显示明确原因，
  「提取文献」也会返回不可用而不是伪造结果。
- WSLg 下 WebKitGTK 6.0 需要关闭 DMABUF 合成（客户端在 WSL 且变量未设置时自动设置
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`；仍异常时可加 `WEBKIT_DISABLE_COMPOSITING_MODE=1`）。
  实测 WebKitGTK 2.52 同时给 WebView 设 `NetworkSession` 与 `UserContentManager` 会取消
  首个导航（`Operation was cancelled`），因此桥脚本改为页面加载后由 `ensure_bridge()`
  注入，「我已登录/提取/分析」在脚本前也重跑一次幂等注入。
- core 0.9.0 没有「清除已选学校」RPC，界面只显示当前学校与重新选择，不提供清除按钮；
  页面规则列表由 core 持有（最多 100 条），GTK 不做本地缓存或离线编辑。
- 打开本地 `.sciark` 工程文件：启动器只接受课题库中已登记 `filePath`
  的条目；导入/解析工程文件由 core 负责，待后续里程碑接线。
- M4.1 的 AI 调用只支持 OpenAI 兼容的 `POST {baseUrl}/chat/completions`：不流式、
  不做函数调用/多轮对话，每次请求在后台线程同步等待（60 秒超时），连接测试固定发
  一句短提示；AI 只用于「测试连接」和页面规则细化，不自动改写文献或草稿。
- AI 密钥只存本机数据目录的 `ai-key`（写入走临时文件 + rename，Linux 文件系统上
  权限为 0600），不进 core 的 `settings.json`、不回显、不写系统钥匙串，也没有
  「查看密钥」入口；数据目录若落在 WSL 的 DrvFs（`/mnt/...`）上，WSL 的 chmod 是
  模拟层，`ls` 可能仍显示 777，0600 只在 Linux 文件系统（如 `/tmp` 或 `$HOME`）上
  真实生效。
- AI 细化需要先在「设置 → AI」保存并启用配置：只接受探测 JSON 中出现过的选择器，
  回复不符合约定 JSON 时保留启发式规则；探测摘要上限 2500 字符，且只含标题/URL/
  来源、表单与候选选择器及少量样例标题，绝不含页面正文。
- 设置窗口在 M4.1 只可编辑 AI 设置；界面语言/主题/数据目录仍是只读展示，通用设置
  的编辑留待后续里程碑。
- M4.2 的运行时由客户端自己探测（`python3 --version` → `python --version`、
  `Rscript --version`，以及「运行时」面板里的手动路径）。协议没有 runtimes RPC，core
  也不保存计算设置，因此手动路径写在数据目录的 `compute-settings.json`（仅
  `pythonPath` / `rPath` 两个字段），不是 core 的 `settings.json`；删除该文件即回到
  自动探测。
- M4.2 的脚本必须位于项目目录内（先 canonicalize 再比较前缀，符号链接不能逃逸）；
  参数只做「空白拆分 + 单/双引号 + 双引号内反斜杠转义」的简单解析，不支持 shell
  管道、重定向、变量展开与嵌套引号，需要复杂命令请写成脚本。
- 任务日志由 `gio::Subprocess` 的合并管道经 `read_async` 在主循环读取（GIO 的
  `Subprocess`/`InputStream` 不是 `Send`，不能像 legacy desktop 那样放进工作线程），每
  250ms 最多写一块、单块 ≤60000 字符，因此界面上最多有约 250ms 延迟；`logTail`
  由 core 截断到末尾 200000 字符。
- 同一项目同时只允许一个任务（创建前检查 queued/running）；应用退出或关闭工作区
  窗口时会 SIGTERM 并 `force_exit` 当前子进程，下次打开页面由
  `jobs.reconcileInterrupted` 标为「已中断」。产物扫描只登记名称与字节数，不递归
  超过 200 条、不读取文件内容，也不自动打开产物。
- 未实现打包（RPM/Flatpak），M5 发布阶段处理。

## M2.3–M2.5 campus work

Library header → `校园源` lists the core `literature.campusSources` catalogue (33 entries).
With a school applied, entries with a `templates[id]` from `campus.selectedSchool` open
the derived WebVPN URL and are labelled `WebVPN 派生`; other entries keep the catalogue
URL. Each row offers two entry points: `在应用内打开` (the WebKitGTK 6.0 campus window)
and `系统浏览器` (`gtk::show_uri`). `选择学校` searches `campus.searchSchools` and applies
via `campus.applySchool`; `页面规则` manages `campus.pageSchemas` (import/paste JSON with
local selector validation, save, list, delete) and can propose a rule from a pasted probe
fixture or from the in-app browser's `分析页面结构`.

The M2.3.2 campus window (`src/app/campus_browser.rs`, crate `webkit6` 0.6 /
WebKitGTK 6.0) embeds `platforms/shared/campus-page.js` (the same bridge as WinUI and
Android) and enforces a page-level allowlist built from `literature.campusSources` plus
the selected school's `roots`/`vpnHost`/derived entries: every address-bar entry and
every navigation is checked, and a rejected URL shows its full address and a Chinese
reason instead of loading. `我已登录` probes the page (`loginWall`/`captcha`), applies
the `CampusLoginGate` order, and writes a local four-key record
`<data dir>/campus-session.json` (`state`/`origin`/`sourceId`/`lastCheckedAt`, 8-hour
window, 5-minute clock skew); login walls, captchas and off-allowlist pages are stored
as `blocked`, never as signed in. `提取文献` runs the bridge's `extract(50)` and imports
via `papers.import` with source `campus`; `分析页面结构` proposes and saves rules through
`campus.proposePageSchema` / `campus.savePageSchema` / `campus.deletePageSchema`;
`退出并清除` clears the session record and all WebKit `WebsiteDataManager`
cookies/storage/cache, then deletes the `campus-webview` profile directory and reports
any partial failure honestly. The session is a local record only: SciArk does not verify
the school's server-side session and never stores passwords, cookies or tokens.

Verified on WSLg: the real WebKitGTK 6.0 view renders a live campus page and the
login-gate/session flow works with real `literature.campusSources` data; a real school
account login (SSO, captcha, WebVPN/CARSI redirects) has **not** been exercised on WSL.

Build/test evidence (native core 0.9.0, offline):

```text
cargo test --offline   # 131 passed; 0 failed; 0 ignored
cargo build --offline  # Finished `dev` profile, no warnings
```

A WSLg capture run (`SCIARK_CAMPUS_CAPTURE=1`, `--capture`, scratch `SCIARK_DATA_DIR`)
produced `screenshots/m2_3_2-campus-login.png` (real Google Scholar page, session marked
signed in) and `screenshots/m2_3_2-campus-blocked.png` (example.com rejected by the
allowlist).

## M3.3 structured citations (GTK)

M3.3 adds a second, node-based citation path next to the M3.2 BibTeX one. The writing bay
gets a fifth editor tab, `结构化引用`, backed by `drafts.citations` /
`drafts.saveCitation` / `drafts.deleteCitation` (contract v1, core 0.10.0). The tab lists
the project's ingested papers with their default markers, takes an optional locator and
prefix, and `插入引用` writes the paper's `[P<n>]` marker into the LaTeX source at the
cursor and stores the node through core. The list shows title, `[P1] · p. 12` label and the
core timestamp, and every row can be deleted. Deleting removes only the core node, so the
page keeps telling the truth about the source: it reports missing markers when the node
exists but the body does not contain it, and orphan markers when the body still has a
token whose node was deleted (`引用列表为空，但正文里还有 1 个没有节点的标记：[P1]`).
The marker is inserted **after** the save succeeds, so a failed RPC never leaves a
dangling token in the draft.

Pure logic lives in `src/app/writing.rs` (`clamp_citation_text`,
`citation_marker_number`, `default_citation_marker`, `citation_label`,
`sort_citations`, `citation_markers_in_source`, `missing_citation_markers`,
`orphan_citation_markers`, `citation_status_text`, `insert_citation_marker`,
`citation_error_text`) and is covered by 11 unit tests; the real-core round trip
(marker defaulting, 200-char clipping, update-in-place, `not_found`, idempotent delete)
runs inside `backend::native::tests::native_core_round_trips_contract_methods`. Fixture
mode returns `unavailable` for all three methods and never fabricates a node.

Build/test evidence (native core 0.10.0, offline, WSL Fedora 43):

```text
cargo test --offline   # 146 passed; 0 failed; 0 ignored
cargo build --offline  # Finished `dev` profile, no warnings
```

A WSLg capture run (`--capture`, fresh `SCIARK_DATA_DIR`, real `literature.search` +
`papers.import`) produced `screenshots/writing-citations.png` (one node inserted, list and
status come from core), `screenshots/writing-citations-source.png` (the `[P1]` token is in
the LaTeX source at the cursor) and `screenshots/writing-citations-deleted.png` (node
deleted, list back to 0, orphan-marker hint visible).

## M4.1 AI settings and rule refinement (GTK)

M4.1 adds AI while keeping the secret out of core. Native core 0.12.0 owns the validated,
persisted settings through `ai.settings {}` → `{settings}` (always complete with defaults:
`deepseek` / `https://api.deepseek.com/v1` / `deepseek-chat` / `0.7` / `2048` / `false`) and
`ai.saveSettings {settings}` → `{settings}` (trims provider/baseUrl/model, clamps
temperature to 0–2 and maxTokens to 1–32768, preserves the rest of `settings.json`, and
rejects a bad provider/baseUrl/model with `invalid_params` naming the field). `settings.get`
and `app.bootstrap` still do not contain AI data. GTK stores only the API key, in
`<data dir>/ai-key`.

Backend (`src/backend/ai.rs`, module of `backend/mod.rs`):

- the key file is written atomically (temp file + `rename`), permissions are forced to
  0600 through `PermissionsExt`, reads trim the content, an empty key means unconfigured,
  and clear deletes the file; the UI states「仅本机 0600 文件，不是系统钥匙串」and never
  echoes the key (only `已配置` / `未配置`);
- HTTP uses `soup3` 0.9's synchronous `Session` inside a worker thread (the crate was
  already in `Cargo.lock` through `webkit6`, so `--offline` builds need no new dependency),
  with a 60-second timeout. It posts to `{baseUrl}/chat/completions` with
  `Authorization: Bearer <key>`, body
  `{model, messages:[{role:"user",content}], temperature, max_tokens, stream:false}`, and
  reads `choices[0].message.content` plus `usage`; 401/403/404/429/5xx/timeout are mapped
  to Chinese messages and non-2xx replies never look like success;
- the rule-refinement prompt carries a bounded probe summary (≤2500 characters: title,
  URL, source, ≤10 forms with selectors, ≤8 candidates with selectors and ≤3 sample
  titles — never page body text) and demands strict JSON
  `{"fields":{"<one of the ten selectors>":"<selector>"|null},"notes":"..."}`. The merge
  keeps only selectors that actually occur in the probe, keeps the heuristic value for
  missing/invalid fields, and on success stores `generatedBy:"ai"` plus `aiModel`; a bad
  reply or HTTP error keeps the heuristic rule and shows a Chinese status.

UI: the launcher header has a `设置` button; the settings window's `AI` tab exposes the
provider drop-down (deepseek/openai/custom), baseUrl, model, temperature, maxTokens,
enabled switch, a write-only key entry, save/clear-key buttons, and `测试连接`, which shows
elapsed milliseconds, the returned model, a reply fragment and usage or the mapped error.
The campus `页面规则 → 探测生成` tab gains `用 AI 细化` next to `保存生成的规则`; both share
the same window state, so the refined schema is what gets saved.

Verification (native core 0.12.0, offline, WSL Fedora 43):

```text
cargo test --offline   # 188 passed; 0 failed; 0 ignored
cargo build --offline  # Finished `dev` profile, 0 warnings
```

The 14 new tests are 11 in `backend/ai.rs` (defaults/validation, request/response shape,
status mapping, key 0600 + atomic roundtrip + clear, probe summary bounds and no body
text, selector filtering with heuristic fallbacks, fenced reply parsing), 2 `CoreClient`
RPC tests in `backend/mod.rs` (camelCase shape, no key/apiKey in params) and
`backend/native::tests::native_core_round_trips_ai_settings`, which runs against the real
core: defaults → save a deliberately messy custom baseUrl/model with out-of-range
temperature/maxTokens → read back the trimmed/clamped settings → a `provider:"magic"`
save returns `invalid_params` naming `provider`. Fixture mode answers `ai.settings` with
defaults and `ai.saveSettings` with `unavailable`, so the roundtrip cannot be a fixture.

Screenshots were produced with a local-only stub and a non-real key; no paid endpoint was
contacted:

```bash
SCIARK_AI_CAPTURE=1 SCIARK_DATA_DIR=/tmp/sciark-ai-capture-data \
DISPLAY=:0 XDG_RUNTIME_DIR=/run/user/1000 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  cargo run --offline -- --capture <repo>/screenshots --capture-delay 1500
```

| AI settings (key `已配置`, 0600 note) | connection test (`stub-chat`, 93 ms) |
| --- | --- |
| ![AI 设置](screenshots/m4_1-ai-settings.png) | ![AI 连接测试](screenshots/m4_1-ai-test.png) |

The stub log records `auth=Bearer sk-local-test` and the expected JSON body; the fake key
file was `-rw-------` (`0600`) and `settings.json` contains the `ai` block. Note: the
Lead's stub was bound to Windows `127.0.0.1` and is not reachable from WSL, so this run
used an equivalent Python `ThreadingHTTPServer` inside WSL on the same port
(`.research/ai-stub-wsl.py`, `127.0.0.1` only, no outbound requests) with the same
responses and special keys (`stub-401`, `stub-429`, `stub-500`, `stub-slow`).

Limits: no streaming, tool calls, multi-turn chat or model listing in the UI; the key is
not stored in a system keychain and cannot be read back; AI refinement is a manual step
in the page-rules panel and never rewrites papers or drafts; on a DrvFs data directory
(`/mnt/...`) WSL's chmod is synthetic, so the 0600 mode is only real on a Linux
filesystem (verified with `/tmp/sciark-ai-capture-data`: `-rw-------`).

## M4.2 compute jobs (GTK)

Native core 0.13.0 adds the `jobs.*` family while the envelope contract stays `1`.
`jobs.create {projectId, job}` stores a job as `queued`; `jobs.update {projectId, jobId,
patch}` appends `logChunk` (≤60000 chars per call, `logTail` keeps the newest 200000 with
the core-side truncation marker) and accepts one terminal status transition; `jobs.list`
returns newest-first; `jobs.get` answers `not_found` for unknown ids; `jobs.clear` removes
only terminal jobs unless explicit `jobIds` are given; `jobs.reconcileInterrupted` turns
stale `queued`/`running` rows into `interrupted`. The job record is camelCase
(`scriptPath`, `timeoutSeconds`, `artifactsDir`, `logTail`, `logBytes`, `createdAt`,
`startedAt`, `finishedAt`, `updatedAt`, `artifacts:[{name,bytes}]`).

GTK implementation (`src/backend/mod.rs`, `src/app/jobs.rs`, module 10 计算任务):

- `CoreClient` gained `jobs_create / jobs_update / jobs_list / jobs_get / jobs_clear /
  jobs_reconcile_interrupted`. `JobPatch` skips `None` fields so a log flush never rewrites
  status, and `JobInput` defaults `timeoutSeconds` to 900. Six RPC-shape tests pin the
  camelCase params and the error channel.
- The page detects runtimes itself: `python3 --version`, then `python --version`,
  `Rscript --version`, plus the manual paths saved in `<data dir>/compute-settings.json`
  (the protocol has no runtimes RPC and core stores no compute settings — this local file
  is the deliberate deviation). An unavailable runtime disables `开始运行` and shows the
  Chinese hint.
- Script selection is restricted to the project folder: the entry stores a relative path,
  `resolve_script` canonicalizes both sides, rejects escapes with 「脚本必须位于项目目录内。」,
  and the extension must match the kind (`.py/.pyw`, `.r/.R`, `.sh/.ps1/.bat/.cmd` or none
  for shell). Args use a small whitespace splitter with single/double quotes; timeout is
  1–86400 s.
- `jobs.create` → `gio::Subprocess` via `SubprocessLauncher` (`STDOUT_PIPE |
  STDERR_MERGE`, cwd = the job's artifacts folder, `PYTHONUNBUFFERED=1`). The merged pipe
  is drained with successive `read_async` callbacks on the main loop because GIO's
  `Subprocess`/`InputStream` are not `Send`. Every 250 ms at most one `logChunk` update is
  sent (≤4 Hz) and the visible log is capped at the same 200000 chars.
- `wait_async` records process exit (polling `has_exited()` before the wait finishes trips
  a GLib `pid == 0` assertion). On timeout the page sends SIGTERM, waits 3 s (cancel) or
  5 s, then calls `force_exit`. After exit it scans the artifacts folder recursively for
  `{name, bytes}` (relative names, ≤200 entries) and writes status, exit code, message,
  `finishedAt` and artifacts in one `jobs.update`.
- `jobs.reconcileInterrupted` runs when the page opens; only one job per project may run
  (the start button checks for `queued`/`running`). `取消任务` cancels a queued row directly
  and SIGTERMs a running child. Closing the workspace window kills the live child.

Verification (native core 0.13.0, offline, WSL Fedora 43, GTK 4.22):

```text
cargo test --offline   # 206 passed; 0 failed; 0 ignored
cargo build --offline  # Finished `dev` profile, 0 warnings
```

The 18 new tests are 6 `CoreClient` RPC tests in `backend/mod.rs`, 10 pure-logic tests in
`app/jobs.rs` (arg splitting and quoting errors, script containment/extension, artifacts
walk, log-chunk char boundaries, 200000-char clamp, ISO-8601 conversion, Chinese status,
project-folder fallback, missing runtime probe), 1 fixture test in `backend/fixture.rs`
(the six `jobs.*` calls stay `unavailable` instead of fabricating jobs) and
`backend/native::tests::native_core_round_trips_compute_jobs`, which runs against the real
core: create (queued, empty log/artifacts) → invalid kind → running → two `logChunk`
updates (checks UTF-8 `logBytes`) → succeeded with artifacts → list/get equality →
terminal rejection → clear by id → clear without ids keeps the queued row → reconcile →
interrupted with 「客户端上次退出时任务仍在运行」 → clear. The roundtrip accepts both
`not_found` and `CORE_NOT_FOUND` for the unknown-job case: core 0.13.0 emits the former,
while the protocol text names the latter.

Screenshots were produced by a real Python job against native core in a temp data dir
(`/tmp/sciark-m42-data`), not a fixture:

```bash
SCIARK_JOBS_CAPTURE=1 SCIARK_DATA_DIR=/tmp/sciark-m42-data DISPLAY=:0 \
  ./target/debug/sciark-gtk --capture /tmp/sciark-m42-shots --capture-delay 900
```

| compute page (runtimes + form) | running (streaming log) | succeeded (artifacts) |
| --- | --- | --- |
| ![计算任务页](screenshots/m4_2-jobs-page.png) | ![运行中](screenshots/m4_2-jobs-running.png) | ![已完成](screenshots/m4_2-jobs-finished.png) |

The captured job ran Python 3.14.3 on `jobs/m4_2-demo.py` with `--demo` and a 60 s
timeout; the finished page shows exit code 0, log 149 B and artifacts `result.csv` (36 B)
and `summary.md` (42 B). `job.logChunk` updates are one per 250 ms tick; the running shot
shows 「已运行 1 秒 · 产物：暂无（任务结束后扫描产物目录）」.

Limits/deviation notes: the compute settings file is client-local (`compute-settings.json`)
rather than a core setting; the log pipe is async on the GTK main loop instead of a reader
thread; artifacts live under `<project>/jobs/<unix-millis>/` because `jobs.create` accepts
no id and `jobs.update` has no `artifactsDir` patch (legacy desktop uses `compute/<id>`); args
parsing is intentionally minimal (no pipes/redirection/expansion).

## M4.3 LAN collaboration (GTK)

Native core 0.14.0 adds the `lan.*` family while the envelope contract stays `1`. Core keeps
only non-secret collaboration records: `lan.identity`, `lan.saveIdentity`, `lan.saveAccount`,
`lan.clearAccount`, `lan.createInvite`, `lan.redeemInvite`, `lan.importGrant`, `lan.grants`,
`lan.revokeGrant`, `lan.transferOwnership` and `lan.audit`. Invite codes are eight characters
from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`, stored as SHA-256 with a 5–1440 minute TTL, and
redemption answers `invite code expired`, `invite code does not match` or
`invite code already used` before a grant exists. Core never sees the pairing secret; each
client stores it in its own key store (GTK: `<data dir>/lan/<grantId>.key`, mode 0600).

GTK implementation (`src/lan.rs`, `src/app/lan/{mod,host,discovery}.rs`, module 08 协作台):

- `discovery.rs` broadcasts `{"proto":"sciark-lan@1",deviceId,name,account?,app,version,pairPort,projectCount}`
  over UDP 47899 every 3 s, expires peers after 15 s, and never includes project content.
- `host.rs` runs the small pairing/summary HTTP server on the chosen port (soup3,
  `TcpListener`-backed). `POST /sciark-lan/v1/pair` verifies the code through core and
  returns the 32-byte base64 secret plus the grant; `GET /sciark-lan/v1/summary?projectId=`
  requires `X-SciArk-Grant`, `X-SciArk-Timestamp` and
  `X-SciArk-Signature = hex(HMAC-SHA256(secret, grantId + "\n" + timestamp + "\n" + method + "\n" + path))`,
  where **path includes the query string** — the protocol was clarified after Windows and
  GTK disagreed here. The response is only the project title, four counts and recent drafts;
  a revoked grant fails the lookup, never a signature check.
- `lan.rs` implements HMAC-SHA256 (RFC 2104, cross-checked against RFC 4231 vectors), random
  secrets, constant-time comparison, the 0600 key file, `http_pair`/`http_fetch_summary`
  clients, and the grant id/`projectId` query encoding.
- The page covers device identity, account email, invite creation with TTL, host port,
  joining with a code, the grant list (select → revoke → transfer ownership), the signed
  read-only summary and the audit log. `转移所有权` requires the actor to be the current
  owner; core demotes the previous owner to participant.

Verification (native core 0.14.0, offline, WSL Fedora 43, GTK 4.22):

```text
cargo test --offline   # 223 passed; 0 failed; 0 ignored
cargo build --offline  # Finished `dev` profile, 0 warnings
```

The 16 new tests are 6 `CoreClient` RPC-shape tests in `backend/mod.rs`, 8 pure-logic tests in
`lan.rs` (HMAC vectors, record shape, query encoding, key file mode), one fixture test in
`backend/fixture.rs` (the eleven `lan.*` calls stay `unavailable`) and
`backend/native::tests::native_core_round_trips_lan_collaboration`, which runs the full
identity → invite → redeem → import grant → signed summary → revoke path against the real
core over loopback.

Screenshots were produced by the host pairing with itself over `127.0.0.1`, with one real
paper and four annotations seeded through `papers.importPdf` / `papers.saveAnnotation`:

```bash
SCIARK_LAN_CAPTURE=1 SCIARK_DATA_DIR=.research/gtk-lan-data DISPLAY=:0 \
  ./target/debug/sciark-gtk --capture .research/gtk-m43-shots --capture-delay 1200
```

| identity + discovery | invite code + host port | grants + signed summary + audit |
| --- | --- | --- |
| ![协作台](screenshots/m4_3-overview.png) | ![邀请码](screenshots/m4_3-invite.png) | ![授权与摘要](screenshots/m4_3-grants-summary.png) |

The captured summary reads 论文 1 · 草稿 1 · 批注 4 · 任务 0 with three audit rows
(invite created, invite redeemed, grant imported).

Limits/deviation notes: pairing and summaries are plain HTTP on the LAN — the protocol says
so explicitly and the UI shows 「主机监听 … · 配对与摘要均为明文 HTTP」; the beacon leaks the
device name, the optional account email and the project count to the same subnet; GTK hosts
only the project open in the current window; there is no file or annotation sync yet.

## M5.1 read-only update check (GTK)

`core.version` is 0.15.0. The settings module now has a third page, 「更新」, which stores an
optional `update.manifestUrl` in `settings.json` through `app.saveUpdateSettings`, calls
`app.checkUpdate` and renders 当前版本 / 最新版本 / 通道 / 资产 / 大小 / sha256 / 检查时间,
or a mapped error (`network_error`, `invalid_params`). Nothing is downloaded, installed or
started, and the page repeats 「检查只读发布清单：不下载、不安装」.

- Backend: `backend/mod.rs` exposes the three methods with `UpdateSettings`/`UpdateCheck`
  models; `native.rs` round-trips a real local manifest through the real core.
- UI: `app/settings.rs` owns `update-manifest-url`, `update-save`, `update-check`,
  `update-result` and `update-detail`; `SCIARK_UPDATE_CAPTURE=1` can write
  `m5_1-update-check.png` from a capture run.
- Verification: `cargo test --offline` **227 passed** (4 new: update defaults/save,
  wrong-scheme rejection, platform asset mapping, missing manifest), `cargo build --release`
  0 warnings, and `sciark-gtk --version` prints `0.15.0`.
- Limits: no signing certificate is available, so the Linux tarball is unsigned; there is no
  installer, auto-update or delta path; a file-based manifest is only as trustworthy as
  whoever writes it.

## M6 connector registry and run traces (GTK)

Module `13` 「连接器与轨迹」 is a read-only view of two M6 contract calls: `connector.registry`
(the 14-entry `sciark-connectors@1` catalogue compiled into core) and `trace.timeline` (runs
and connector events for the current project, newest first). Each connector card shows its
id, line tags, mode (只读 / 外部打开 / 需确认 / 确认后上传 / 本机), confirmation and account
requirements, and the boundary sentence; each timeline row shows title, status, type, time
and a shortened id. GTK has no record, run or confirmation button — those writes belong to the
workflow that actually triggers an operation.

- Backend: `ConnectorSpec`/`ConnectorRegistryResult`/`TraceEntry`/`TraceTimelineResult` in
  `backend/mod.rs`; `connector_registry()` and `trace_timeline(projectId, limit)` decode the
  real payloads.
- UI: `app/trace.rs` with `trace-counts`, `trace-refresh`, `trace-connector-list`,
  `trace-timeline-list`; wired as workspace module `13`.
- Capture: `SCIARK_TRACE_CAPTURE=1 sciark-gtk --capture <dir>` seeds one real `run.start` /
  `run.frame` / `run.finish` plus one `connector.record` (catalyzex, skipped) through the core,
  opens module 13 and writes `m6-trace.png` without contacting any external tool.
- Verification: `cargo test --offline` **231 passed** (4 new: mode/status labels, timeline meta
  formatting, registry and timeline decoding, real-core update version floor), `cargo build`
  0 warnings.
- Limits: the page never calls or opens a connector; `connector.record` and run frames are
  written by other workflows; the timeline is capped at 50 entries in this view (the contract
  allows 1–100).

## Packaging (M5)

`pwsh -File scripts/package-native.ps1 -Platform linux` builds the release binary in
WSL Fedora 43 and writes `release/SciArk-<version>-linux-x64.tar.gz` (binary,
`sciark-gtk.desktop`, README). The version comes from `release/version.json`; the
required GTK 4.22 / WebKitGTK 6.0 / libsoup3 system packages are not bundled. See
`docs/native/M5-RELEASE.md` for signing status and manifest generation.


## M7 full-text acquisition (GTK)

Module `14` 「全文获取」 is the first full-text workflow in a native client. It reads the
`fulltext.capabilities` matrix (12 sources: access level and acquisition mode, campus sources
marked 人工) and the project ledger (`fulltext.list`), then lets the operator fetch one paper
or register a local PDF.

- Fetch: only papers with a DOI are enabled. arXiv DOIs (`10.48550/arXiv.<id>`) become
  `https://arxiv.org/pdf/<id>`; other DOI sources are resolved through the Europe PMC REST API
  (`resultType=core`, first link whose `documentStyle` mentions pdf and `availability`
  mentions open/free). No DOI or no link ends as `needs_manual` / `no_open_access`.
- Validation: 30 s timeout, 40 MB cap, `%PDF-` magic check, `pdfinfo` page count, `pdftotext`
  text extraction, lowercase SHA-256; the PDF is archived under
  `<data_dir>/fulltext/<project_id>/<paper_id>.pdf` and the record is written with
  `fulltext.finish` (state `parsed`, pages, chars, bytes, sha256, httpStatus 200).
- Honesty path: HTTP/network failures are recorded as `failed` (`http_error` / `network_error`),
  non-PDF or unreadable bodies as `needs_manual`, and short text as `failed` / `empty_text`
  with the real char count kept.
- UI: `app/ft.rs` with `ft-counts`, `ft-paper-list`, `ft-detail`, `ft-attempt-list`,
  `ft-download`, `ft-import`; workspace module `14`. Downloads run on a worker thread with
  their own libsoup session; results return through `MainContext::invoke` and the widgets are
  updated on the GTK thread.
- Verification: `cargo test --offline` **237 passed** (6 new: state labels, arXiv DOI mapping,
  Europe PMC URL encoding and first-open-link selection, PDF magic/text bounds, SHA-256 form),
  `cargo build` 0 warnings. Capture: `SCIARK_FT_CAPTURE=1 sciark-gtk --capture <dir>` opens
  module 14 over a CLI-seeded ledger and writes `m7-fulltext.png`.
- Limits: this WSL image has no outbound network, so no real arXiv/Europe PMC download was
  exercised; the URL resolution and parsing pipeline are covered by unit tests, the local file
  registration path still needs a GUI run. The page downloads only what the source capability
  matrix marks as open access; campus subscriptions stay manual and no account or cookie is
  stored.

## M8 structured paper analysis (GTK)

- Core 0.18.0 adds `analysis.get`, `analysis.run`, `analysis.save`, `analysis.list` and
  `analysis.coverage`. Analysis is rule-based and lexical: it never invents a field, and every
  absent sample/design/method/finding/limitation/reproducibility entry is listed in `missing`.
- UI: `app/an.rs` (workspace module `15`) lists the papers with an analysed marker, shows one
  card (design, stance, evidence level, replicability, sample, labels, methods, findings,
  limitations and missing items) and renders the topic coverage table with gaps and the Markdown
  claim underneath. The comments state that coverage is a counting aid, not a final judgement.
- "运行规则分析" calls `analysis.run` on the real core and then refreshes the ledger; the button
  is disabled while the call is in flight. Coverage and list calls stay read-only.
- Verification: `cargo test --offline` **245 passed** (8 new in M8: mode/status/design labels,
  counts, entry meta, registry and timeline decoding, live-core analysis round trip);
  `cargo build` 0 warnings. Capture: `SCIARK_AN_CAPTURE=1 sciark-gtk --capture <dir>` opens
  module 15 over a CLI-seeded ledger (5 papers, 4 analysed, 1 unanalysed) and writes
  `m8-analysis.png`; it is archived at `screenshots/m8-analysis.png`.
- Limits: the rule engine reads title, abstract and user tags only; no AI provider call is made
  on this machine, coverage uses the first tag only (untagged papers become 未归类), and design
  and stance recognition is keyword-driven rather than a reading of the full text.

## M9 writing check (GTK)

- Core 0.19.0 adds `editor.diagnostics`, `editor.suggest`, `editor.createSuggestion`,
  `editor.listSuggestions`, `editor.decide`, `editor.provenance` and `editor.events`. Paragraphs
  are addressed by `sectionKey + blockIndex`; a suggestion carries the SHA-256 of the paragraph it
  was generated from, so accepting it after the paragraph changed returns `stale` and leaves the
  draft untouched.
- UI: `app/ed.rs` (workspace module `15`) has three columns — drafts and sections on the left,
  paragraph diagnostics (long sentence, stacked hedges, stock phrases, three-part lists) in the
  middle, and the suggestion ledger / provenance / event list on the right. Pending suggestions
  show accept and reject buttons; accepting rewrites only that paragraph and refreshes the draft,
  provenance and events from the core.
- Verification: `cargo test --offline` **251 passed** (6 new: backend decoding, suggestion accept,
  stale handling, provenance and event labels); `cargo build` 0 warnings. Capture:
  `SCIARK_ED_CAPTURE=1 sciark-gtk --capture <dir>` opens module 15 over a CLI-seeded project and
  writes `m9-editor.png`, archived at `screenshots/m9-editor.png`.
- Limits: the GTK page generates rule suggestions only; it never calls a model and never rewrites
  text itself. Diagnostics are lexical, not a judgement of the research content, and the event list
  is capped by the core (default 50).

## M10 project version history (GTK)

Module `17`「版本控制」reads the core's `vcs.*` ledger: branch, HEAD, commit count, clean
state, history (view diff / restore), an inline diff pane and the latest `vcs_events`.

- The repository lives under the GTK data dir (`vcs/<projectId>`); only `.sciark/state.json` is
  tracked. Restore asks for confirmation and only upserts the drafts recorded in that commit.
- Verification: `cargo test --offline` **258 passed** (7 new M10 tests), `cargo build` 0
  warnings; screenshot `screenshots/m10-vcs.png`.
- Boundary: drafts only; no branches, no remote, no push, no merge.