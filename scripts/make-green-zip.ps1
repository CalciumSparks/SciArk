<#
  Build the green (no-install) ZIP from the electron-builder unpacked output.
  Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts/make-green-zip.ps1
  Requires: pnpm exec electron-builder --win dir  (or package:win) first.
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$package = Get-Content -Raw (Join-Path $root 'package.json') | ConvertFrom-Json
$version = $package.version
$unpacked = Join-Path $root 'release\win-unpacked'
$exe = Join-Path $unpacked 'SciArk.exe'
if (-not (Test-Path -LiteralPath $exe)) {
  throw "Missing $exe. Run 'pnpm exec electron-builder --win dir' or 'pnpm package:win' first."
}

$stageRoot = Join-Path $root 'release\zip-stage'
$stage = Join-Path $stageRoot "SciArk-$version-win64"
$zip = Join-Path $root "release\SciArk-$version-win64-portable.zip"
if (Test-Path -LiteralPath $stageRoot) { Remove-Item -LiteralPath $stageRoot -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item -Path (Join-Path $unpacked '*') -Destination $stage -Recurse -Force
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt') -Force

$guide = @(
"智研方舟 SciArk $version（绿色版 / portable）",
'====================================',
'',
'1. 将整个文件夹解压到任意可写目录（不建议放在 Program Files）。',
'2. 双击 SciArk.exe 启动，无需安装。',
'3. 课题数据默认在「文档\SciArk Projects\<课题名>\」，每个课题一个文件夹，',
'   内含 .sciarkproj、sciark.db、exports/ 与 attachments/。',
'   设置、加密凭据与最近课题在 %APPDATA%\SciArk。',
'   删除绿色版文件夹不会删除课题数据；如需彻底清理，请先备份再删除。',
'4. 也支持 Web 控制台（WSL / 服务器 / 手机）：',
'   node out\server\index.cjs --host 0.0.0.0 --port 7788',
'   需要为 SCIARK_WEB_TOKEN 设置一个长 token；详见 README。',
'5. AI 功能需要你在“设置 → AI 引擎”填入自己的 OpenAI 兼容 API Key。',
'   没有 Key 时仍可使用文献检索、数据清洗、统计、图表、PDF、分子工作台与手动写作。',
'6. 当前构建未做代码签名；Windows SmartScreen 可能提示“未知发布者”。',
'   请核对 ZIP 来自本项目 release 目录，并在分发前自行签名。',
'7. 系统要求：Windows 10/11 x64。需要联网访问 AI、开放文献源和学校 VPN。',
'8. 校园通道：应用内独立浏览器窗口，请使用自己的学校账号登录；SciArk 不保存学校密码，不绕过订阅。',
'9. 本 ZIP 只包含运行文件、LICENSE 与这份说明；完整文档见发布页或项目源码 README。',
'10. 与 Ester Studio / Papilot 协作需要本机安装对应应用；SciArk 通过文件与本地 API 对接，不打包它们的代码。',
'',
'注意：演示课题中的数据集是合成的，不能用于真实研究；AI 输出必须由研究者核对。'
) -join "`n"
Set-Content -LiteralPath (Join-Path $stage '使用说明.txt') -Value $guide -Encoding UTF8

if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
  $stage,
  $zip,
  [System.IO.Compression.CompressionLevel]::Optimal,
  $true
)
Remove-Item -LiteralPath $stageRoot -Recurse -Force

$sizeMb = [math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 1)
Write-Host "Created $zip ($sizeMb MB)"

