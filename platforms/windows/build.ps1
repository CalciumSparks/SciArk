# 构建 SciArk Windows 原生壳
[CmdletBinding()]
param(
    [ValidateSet('Debug', 'Release')]
    [string]$Configuration = 'Debug',
    [switch]$Run
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSCommandPath

$project = Join-Path $root 'SciArk.WinUI\SciArk.WinUI.csproj'
Write-Host "dotnet build $project -c $Configuration -p:Platform=x64" -ForegroundColor Cyan
dotnet build $project -c $Configuration -p:Platform=x64
if ($LASTEXITCODE -ne 0) {
    Write-Host "构建失败，退出码 $LASTEXITCODE" -ForegroundColor Red
    exit $LASTEXITCODE
}

$exe = Join-Path $root "SciArk.WinUI\bin\x64\$Configuration\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.exe"
Write-Host "产物: $exe" -ForegroundColor Green

if (-not (Test-Path $exe)) {
    Write-Error "构建报告成功，但找不到产物：$exe"
    exit 1
}

if ($Run) {
    Start-Process -FilePath $exe
}
