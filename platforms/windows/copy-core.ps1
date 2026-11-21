# 将 sciark_core.dll 复制到 Windows 壳的输出目录
[CmdletBinding()]
param(
    [string]$SourcePath,
    [ValidateSet('Debug', 'Release')]
    [string]$Configuration = 'Debug',
    [ValidateSet('x64', 'ARM64')]
    [string]$Architecture = 'x64'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSCommandPath
$repoRoot = Resolve-Path (Join-Path $root '..\..')

$candidates = @()
if ($SourcePath) { $candidates += $SourcePath }
$candidates += Join-Path $repoRoot 'core\target\release\sciark_core.dll'
$candidates += Join-Path $repoRoot 'core\target\debug\sciark_core.dll'
$candidates += Join-Path $root 'sciark_core.dll'

$source = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $source) {
    Write-Host "找不到 sciark_core.dll。已检查：" -ForegroundColor Yellow
    $candidates | ForEach-Object { Write-Host "  - $_" }
    Write-Host "请先在仓库根目录构建 Rust 核心： cargo build --release -p sciark-core" -ForegroundColor Yellow
    exit 1
}

$destination = Join-Path $root "SciArk.WinUI\bin\$Architecture\$Configuration\net9.0-windows10.0.19041.0\win-x64"
New-Item -ItemType Directory -Force -Path $destination | Out-Null
Copy-Item -LiteralPath $source -Destination $destination -Force
Write-Host "已复制 $source -> $destination" -ForegroundColor Green
