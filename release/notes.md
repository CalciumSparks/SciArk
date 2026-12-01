SciArk 0.15.0（M5.1）发布说明

本版把三端打包与更新检查接到同一条链路上：release/version.json 是唯一版本源，
scripts/package-native.ps1 负责 Windows / Linux / Android 原生包，
scripts/release-manifest.mjs 生成更新检查使用的 sciark-release@1 清单与校验和。

- 核心 0.15.0：app.updateSettings / app.saveUpdateSettings / app.checkUpdate，
  只读更新检查，不下载、不安装、不启动任何程序。
- WinUI / GTK / Android：设置页新增“更新”卡片，可保存清单地址并检查当前与最新版本。
- 包默认未签名；Windows 仅在提供 SCIARK_SIGNTOOL / SCIARK_SIGN_PFX 且传入 -Sign 时签名。
- 本版不含安装器、公证或自动更新；Apple 平台不在 M5 范围内。
