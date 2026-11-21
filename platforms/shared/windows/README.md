# platforms/shared/windows

Windows 客户端与 Rust 核心之间的共享原生资产约定。

- 本目录用于放置**可选的** `sciark_core.dll` 本地副本；`SciArk.NativeCore` 的解析器会把它作为
  仓库内搜索路径之一（`platforms/shared/windows/sciark_core.dll`）。
- 正式构建请把 DLL 复制到应用输出目录（见 `platforms/windows/copy-core.ps1`），或设置
  `SCIARK_CORE_DLL` 环境变量指向实际文件。
- 这里不放凭据、数据库文件、测试账号数据。SQLite 数据库归核心所有，客户端不直接读写。
- 该目录目前为空；保留它是为了让 Windows/未来其他共享层有稳定的落点，而不是把 DLL 散落在应用目录里。
