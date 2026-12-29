<#
  SciArk 原生打包入口（Windows Tauri 2 + Android KMP；legacy WinUI 3 为可选过渡开关）。

  版本唯一来源是 core/Cargo.toml 的 [workspace.package]；脚本先核对 5 处主线版本
  （core、Android、desktop Cargo/package.json/tauri.conf.json），若存在旧 WinUI 项目则一并核对。

  用法：
    pwsh -File scripts/package-native.ps1 -Platform all
    pwsh -File scripts/package-native.ps1 -Platform windows -Sign
    pwsh -File scripts/package-native.ps1 -Platform windows -DesktopExePath <path-to-exe>
    pwsh -File scripts/package-native.ps1 -Platform windows -LegacyWinUI -Sign
    pwsh -File scripts/package-native.ps1 -Platform android

  产物：
    release/SciArk-<version>-win-x64.zip            （默认：Tauri 2 主线）
    release/SciArk-<version>-winui-legacy-x64.zip   （仅传 -LegacyWinUI 时生成）
    release/SciArk-<version>-android.apk
    release/stage/                                  中间目录，可随时删除

  Windows 签名是可选钩子：设置 SCIARK_SIGNTOOL（signtool.exe 路径）与 SCIARK_SIGN_PFX
  （PFX 路径），再传 -Sign 才会签名；否则包保持未签名。
#>
[CmdletBinding()]
param(
  [ValidateSet('all', 'windows', 'android')]
  [string]$Platform = 'all',

  # 跳过实际编译，只重新组装已有的构建输出。
  [switch]$SkipBuild,

  # 可选：指定已交叉编译好的 sciark-desktop.exe（例如 WSL cargo-xwin 产物）。
  [string]$DesktopExePath = '',

  # 显式构建/打包已弃用的 C# WinUI 3 过渡线（输出 winui-legacy-x64.zip）。
  [switch]$LegacyWinUI,

  # 请求 Windows 代码签名；缺少环境变量时保持未签名并打印原因。
  [switch]$Sign
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $root 'release'
$stageRoot = Join-Path $releaseDir 'stage'

$desktopDir = Join-Path $root 'platforms\desktop'
$desktopCargoToml = Join-Path $desktopDir 'Cargo.toml'
$desktopPkgJson = Join-Path $desktopDir 'package.json'
$desktopTauriConf = Join-Path $desktopDir 'src-tauri\tauri.conf.json'
$winuiProject = Join-Path $root 'platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj'
$winuiCoreDll = Join-Path $root 'platforms\windows\SciArk.WinUI\sciark_core.dll'
$androidDir = Join-Path $root 'platforms\android'

function Write-Step([string]$Message) {
  Write-Host ''
  Write-Host "== $Message ==" -ForegroundColor Cyan
}

function Get-Sha256([string]$Path) {
  (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-CargoSectionVersion([string]$Path, [string]$Section) {
  if (-not (Test-Path -LiteralPath $Path)) { return $null }
  $current = ''
  foreach ($line in Get-Content -LiteralPath $Path) {
    if ($line -match '^\s*\[([^\]]+)\]\s*$') {
      $current = $Matches[1].Trim()
      continue
    }
    if ($current -eq $Section -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
      return $Matches[1].Trim()
    }
  }
  return $null
}

function Get-RegexVersion([string]$Path, [string]$Pattern) {
  if (-not (Test-Path -LiteralPath $Path)) { return $null }
  $text = Get-Content -Raw -LiteralPath $Path
  $m = [regex]::Match($text, $Pattern)
  if ($m.Success) { return $m.Groups[1].Value.Trim() }
  return $null
}

function Get-JsonVersion([string]$Path) {
  if (-not (Test-Path -LiteralPath $Path)) { return $null }
  $obj = Get-Content -Raw -LiteralPath $Path | ConvertFrom-Json
  return [string]$obj.version
}

function Read-ReleaseVersion {
  $version = Get-CargoSectionVersion (Join-Path $root 'core\Cargo.toml') 'workspace.package'
  if (-not $version) { throw '无法从 core/Cargo.toml [workspace.package] 读取版本号。' }
  if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "core/Cargo.toml 的版本号 '$version' 不是 MAJOR.MINOR.PATCH[-suffix]。"
  }
  return [pscustomobject]@{ version = $version; channel = 'stable' }
}

function Assert-VersionsMatch([string]$Version) {
  $sources = @(
    [pscustomobject]@{ Name = 'core/Cargo.toml [workspace.package]'; Value = (Get-CargoSectionVersion (Join-Path $root 'core\Cargo.toml') 'workspace.package') },
    [pscustomobject]@{ Name = 'platforms/android/app/build.gradle.kts versionName'; Value = (Get-RegexVersion (Join-Path $androidDir 'app\build.gradle.kts') 'versionName\s*=\s*"([^"]+)"') },
    [pscustomobject]@{ Name = 'platforms/desktop/Cargo.toml [workspace.package]'; Value = (Get-CargoSectionVersion $desktopCargoToml 'workspace.package') },
    [pscustomobject]@{ Name = 'platforms/desktop/package.json version'; Value = (Get-JsonVersion $desktopPkgJson) },
    [pscustomobject]@{ Name = 'platforms/desktop/src-tauri/tauri.conf.json version'; Value = (Get-JsonVersion $desktopTauriConf) }
  )

  if (Test-Path -LiteralPath $winuiProject) {
    $sources += [pscustomobject]@{
      Name = 'platforms/windows/SciArk.WinUI/SciArk.WinUI.csproj <Version>'
      Value = (Get-RegexVersion $winuiProject '<Version>\s*([^<]+?)\s*</Version>')
    }
  }

  $bad = @($sources | Where-Object { $_.Value -ne $Version })
  if ($bad.Count -eq 0) {
    $label = if (Test-Path -LiteralPath $winuiProject) { 'core、Android、Desktop、legacy WinUI' } else { 'core、Android、Desktop' }
    Write-Host "版本一致：$Version（$label）" -ForegroundColor Green
    return
  }

  $detail = ($sources | ForEach-Object {
      $value = if ($_.Value) { $_.Value } else { '<缺失>' }
      '  {0,-62} {1}' -f $_.Name, $value
    }) -join "`n"
  throw "版本不一致，已停止打包。`n  core/Cargo.toml = $Version`n$detail`n请先把以上文件统一到 $Version 再运行。"
}

function Invoke-WindowsSigning {
  param(
    [Parameter(Mandatory = $true)][string[]]$Files,
    [switch]$Requested
  )

  if (-not $Requested) {
    Write-Host 'Windows 包未签名（未传 -Sign）。'
    return $false
  }

  $signtool = $env:SCIARK_SIGNTOOL
  $pfx = $env:SCIARK_SIGN_PFX
  if (-not $signtool -or -not $pfx) {
    Write-Warning 'Windows 包保持未签名：-Sign 需要同时设置 SCIARK_SIGNTOOL 与 SCIARK_SIGN_PFX。'
    return $false
  }
  if (-not (Test-Path -LiteralPath $signtool)) { throw "找不到 signtool：$signtool" }
  if (-not (Test-Path -LiteralPath $pfx)) { throw "找不到签名证书：$pfx" }

  $timestamp = if ($env:SCIARK_SIGN_TIMESTAMP) { $env:SCIARK_SIGN_TIMESTAMP } else { 'http://timestamp.digicert.com' }
  $arguments = @('sign', '/fd', 'SHA256', '/f', $pfx)
  if ($env:SCIARK_SIGN_PASSWORD) { $arguments += @('/p', $env:SCIARK_SIGN_PASSWORD) }
  $arguments += @('/tr', $timestamp, '/td', 'SHA256')
  $arguments += $Files

  Write-Host "签名 $($Files.Count) 个文件：$pfx"
  & $signtool @arguments | Write-Host
  if ($LASTEXITCODE -ne 0) { throw "signtool 签名失败（exit $LASTEXITCODE）。" }
  Write-Host 'Windows 签名完成。' -ForegroundColor Green
  return $true
}

function New-CleanDirectory([string]$Path) {
  if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Recurse -Force }
  New-Item -ItemType Directory -Path $Path -Force | Out-Null
}

function Get-ArtifactSummary([string]$Path) {
  $item = Get-Item -LiteralPath $Path
  [pscustomobject]@{
    Name = $item.Name
    Bytes = $item.Length
    Sha256 = Get-Sha256 $Path
  }
}

function Invoke-DesktopWindowsPackage([string]$Version) {
  Write-Step "Windows x64 (Tauri 2) - SciArk $Version"
  $stage = Join-Path $stageRoot 'win-x64'
  $zip = Join-Path $releaseDir "SciArk-$Version-win-x64.zip"

  $exeSource = $DesktopExePath
  if (-not $exeSource -and -not $SkipBuild) {
    Push-Location $desktopDir
    try {
      & npm run build
      if ($LASTEXITCODE -ne 0) { throw "桌面前端构建失败（exit $LASTEXITCODE）。" }
      & cargo build --release --locked --manifest-path src-tauri/Cargo.toml
      if ($LASTEXITCODE -ne 0) { throw "Tauri 2 桌面端编译失败（exit $LASTEXITCODE）。" }
    }
    finally {
      Pop-Location
    }
    $exeSource = Join-Path $desktopDir 'target\release\sciark-desktop.exe'
  }
  elseif (-not $exeSource) {
    $exeSource = Join-Path $desktopDir 'target\release\sciark-desktop.exe'
  }

  if (-not (Test-Path -LiteralPath $exeSource)) {
    throw "未找到 Tauri 2 可执行文件：$exeSource（如需打包 WSL cargo-xwin 产物，请传 -DesktopExePath）。"
  }

  New-CleanDirectory $stage
  $stageExe = Join-Path $stage 'sciark-desktop.exe'
  Copy-Item -LiteralPath $exeSource -Destination $stageExe -Force
  "SciArk Desktop (Tauri 2) v$Version`nRequires Microsoft Edge WebView2 Runtime." |
    Set-Content -Path (Join-Path $stage 'README.txt') -Encoding UTF8

  $signed = Invoke-WindowsSigning -Files @($stageExe) -Requested:$Sign

  if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  [System.IO.Compression.ZipFile]::CreateFromDirectory(
    $stage,
    $zip,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
  )
  Write-Host "生成 $zip" -ForegroundColor Green
  Write-Host ("签名状态：{0}" -f $(if ($signed) { '已签名' } else { '未签名' }))
  return (Get-ArtifactSummary $zip)
}

function Invoke-LegacyWinUIPackage([string]$Version) {
  if (-not (Test-Path -LiteralPath $winuiProject)) {
    throw "未找到已弃用的 WinUI 3 项目（$winuiProject）；可能已在后续阶段移除。"
  }

  Write-Step "Windows x64 (Legacy WinUI 3) - SciArk $Version"
  $stage = Join-Path $stageRoot 'winui-legacy-x64'
  $zip = Join-Path $releaseDir "SciArk-$Version-winui-legacy-x64.zip"

  $running = Get-Process -Name 'SciArk.WinUI' -ErrorAction SilentlyContinue
  if ($running) {
    Write-Host "停止运行中的 SciArk.WinUI（$($running.Count) 个进程）以释放发布目录。"
    foreach ($proc in $running) {
      try { Stop-Process -Id $proc.Id -Force -ErrorAction Stop } catch {}
    }
    Start-Sleep -Milliseconds 800
  }

  if (-not $SkipBuild) {
    New-CleanDirectory $stage
    & dotnet publish $winuiProject -c Release -r win-x64 --self-contained true -p:Platform=x64 -o $stage
    if ($LASTEXITCODE -ne 0) { throw "dotnet publish 失败（exit $LASTEXITCODE）。" }
  }
  else {
    $exe = Join-Path $stage 'SciArk.WinUI.exe'
    if (-not (Test-Path -LiteralPath $exe)) {
      throw "-SkipBuild 需要已存在的发布目录：$stage\SciArk.WinUI.exe"
    }
  }

  $exe = Join-Path $stage 'SciArk.WinUI.exe'
  if (-not (Test-Path -LiteralPath $exe)) { throw "发布目录缺少 SciArk.WinUI.exe：$stage" }

  $coreDll = Join-Path $stage 'sciark_core.dll'
  if (-not (Test-Path -LiteralPath $coreDll) -and (Test-Path -LiteralPath $winuiCoreDll)) {
    Copy-Item -LiteralPath $winuiCoreDll -Destination $coreDll -Force
  }
  if (-not (Test-Path -LiteralPath $coreDll)) {
    throw "发布目录缺少 sciark_core.dll，且项目目录也没有：$winuiCoreDll"
  }

  $stagePri = Join-Path $stage 'SciArk.WinUI.pri'
  if (-not (Test-Path -LiteralPath $stagePri)) {
    $priCandidates = @(
      (Join-Path $root 'platforms\windows\SciArk.WinUI\bin\x64\Release\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.pri'),
      (Join-Path $root 'platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.pri')
    )
    $priSource = $priCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $priSource) { throw '发布目录缺少 SciArk.WinUI.pri。' }
    Copy-Item -LiteralPath $priSource -Destination $stagePri -Force
  }

  $signed = Invoke-WindowsSigning -Files @($exe, $coreDll) -Requested:$Sign

  if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  [System.IO.Compression.ZipFile]::CreateFromDirectory(
    $stage,
    $zip,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
  )
  Write-Host "生成 $zip" -ForegroundColor Green
  Write-Host ("签名状态：{0}" -f $(if ($signed) { '已签名' } else { '未签名' }))
  return (Get-ArtifactSummary $zip)
}

function Invoke-AndroidPackage([string]$Version) {
  Write-Step "Android - SciArk $Version"
  $apkOut = Join-Path $releaseDir "SciArk-$Version-android.apk"

  if ($env:SCIARK_JAVA_HOME -and (Test-Path $env:SCIARK_JAVA_HOME)) {
    $env:JAVA_HOME = $env:SCIARK_JAVA_HOME
  }
  elseif (Test-Path 'D:\Program Files\Java\jdk-21') {
    $env:JAVA_HOME = 'D:\Program Files\Java\jdk-21'
  }
  if (-not $env:ANDROID_HOME -and (Test-Path 'D:\Android\sdk')) {
    $env:ANDROID_HOME = 'D:\Android\sdk'
  }
  if ($env:ANDROID_HOME) { $env:ANDROID_SDK_ROOT = $env:ANDROID_HOME }
  if (-not $env:JAVA_HOME) { throw '未设置 JAVA_HOME，且默认路径 D:\Program Files\Java\jdk-21 不存在。' }
  if (-not $env:ANDROID_HOME) { throw '未设置 ANDROID_HOME，且默认路径 D:\Android\sdk 不存在。' }

  $releaseApkDir = Join-Path $androidDir 'app\build\outputs\apk\release'
  $debugApk = Join-Path $androidDir 'app\build\outputs\apk\debug\app-debug.apk'
  $buildKind = ''

  if (-not $SkipBuild) {
    Push-Location $androidDir
    try {
      & .\gradlew.bat --no-daemon assembleRelease
      if ($LASTEXITCODE -eq 0) {
        $buildKind = 'release'
      }
      else {
        Write-Warning "assembleRelease 失败（exit $LASTEXITCODE），回退 assembleDebug。"
        & .\gradlew.bat --no-daemon assembleDebug
        if ($LASTEXITCODE -ne 0) { throw 'Android 构建失败。' }
        $buildKind = 'debug'
      }
    }
    finally {
      Pop-Location
    }
  }

  $sourceApk = $null
  if (Test-Path -LiteralPath $releaseApkDir) {
    $releaseApks = @(Get-ChildItem -LiteralPath $releaseApkDir -Filter '*.apk' -File |
        Sort-Object -Property @{ Expression = { $_.Name -eq 'app-release.apk' }; Descending = $true }, Name)
    if ($releaseApks.Count -gt 0) {
      $sourceApk = $releaseApks[0].FullName
      if (-not $buildKind) { $buildKind = 'release' }
    }
  }
  if (-not $sourceApk -and (Test-Path -LiteralPath $debugApk)) {
    $sourceApk = $debugApk
    if (-not $buildKind) { $buildKind = 'debug' }
  }
  if (-not $sourceApk) { throw '未找到 Android APK。' }

  Copy-Item -LiteralPath $sourceApk -Destination $apkOut -Force
  Write-Host "生成 $apkOut" -ForegroundColor Green
  return (Get-ArtifactSummary $apkOut)
}

# ---------------------------------------------------------------- 主流程

New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
$release = Read-ReleaseVersion
$version = $release.version
Assert-VersionsMatch $version

if (-not $SkipBuild) {
  New-Item -ItemType Directory -Path $stageRoot -Force | Out-Null
}

$results = @()
switch ($Platform) {
  'windows' {
    if ($LegacyWinUI) { $results += Invoke-LegacyWinUIPackage $version }
    else { $results += Invoke-DesktopWindowsPackage $version }
  }
  'android' { $results += Invoke-AndroidPackage $version }
  'all' {
    if ($LegacyWinUI) { $results += Invoke-LegacyWinUIPackage $version }
    else { $results += Invoke-DesktopWindowsPackage $version }
    $results += Invoke-AndroidPackage $version
  }
}

Write-Step "打包完成 - $version"
$results | Format-Table -AutoSize Name, Bytes, Sha256
Write-Host ''
Write-Host '下一步：node scripts/release-manifest.mjs 生成 release/manifest.json 与 release/CHECKSUMS.txt。'
