<#
  SciArk 原生打包入口（M5.1）。

  版本唯一来源是 release/version.json；脚本先核对 core / Android / GTK / WinUI 的版本，
  不一致就以中文报错停止，避免打出“版本号对不上”的包。

  用法：
    pwsh -File scripts/package-native.ps1 -Platform all
    pwsh -File scripts/package-native.ps1 -Platform windows -Sign
    pwsh -File scripts/package-native.ps1 -Platform linux -SkipBuild
    pwsh -File scripts/package-native.ps1 -Platform android

  产物：
    release/SciArk-<version>-win-x64.zip
    release/SciArk-<version>-linux-x64.tar.gz
    release/SciArk-<version>-android.apk
    release/stage/                 中间目录，可随时删除

  Windows 签名是可选钩子：设置 SCIARK_SIGNTOOL（signtool.exe 路径）与 SCIARK_SIGN_PFX
  （PFX 路径），再传 -Sign 才会签名；否则包保持未签名。可选 SCIARK_SIGN_PASSWORD 与
  SCIARK_SIGN_TIMESTAMP。Android 签名由 gradle 环境变量（SCIARK_KEYSTORE_*）决定，
  本脚本不生成也不伪造 keystore。
#>
[CmdletBinding()]
param(
  [ValidateSet('all', 'windows', 'linux', 'android')]
  [string]$Platform = 'all',

  # 跳过实际编译，只重新组装已有的构建输出。
  [switch]$SkipBuild,

  # 请求 Windows 代码签名；缺少环境变量时保持未签名并打印原因。
  [switch]$Sign
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $root 'release'
$stageRoot = Join-Path $releaseDir 'stage'
$versionFile = Join-Path $releaseDir 'version.json'

$winuiProject = Join-Path $root 'platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj'
$winuiCoreDll = Join-Path $root 'platforms\windows\SciArk.WinUI\sciark_core.dll'
$linuxCrate = Join-Path $root 'platforms\linux\sciark-gtk'
$linuxBinary = Join-Path $linuxCrate 'target\release\sciark-gtk'
$androidDir = Join-Path $root 'platforms\android'
$wslDistro = 'FedoraLinux-43'

function Write-Step([string]$Message) {
  Write-Host ''
  Write-Host "== $Message ==" -ForegroundColor Cyan
}

function Get-Sha256([string]$Path) {
  (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function ConvertTo-WslPath([string]$WindowsPath) {
  $full = [System.IO.Path]::GetFullPath($WindowsPath)
  if ($full -notmatch '^([A-Za-z]):\\(.*)$') {
    throw "无法把路径转换为 WSL 路径：$WindowsPath"
  }
  $drive = $Matches[1].ToLowerInvariant()
  $rest = $Matches[2] -replace '\\', '/'
  return "/mnt/$drive/$rest"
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

function Read-ReleaseVersion {
  if (-not (Test-Path -LiteralPath $versionFile)) {
    throw "缺少 $versionFile；请先创建 { ""version"": ""x.y.z"", ""channel"": ""stable"" }。"
  }
  $release = Get-Content -Raw -LiteralPath $versionFile | ConvertFrom-Json
  if (-not $release.version) { throw "$versionFile 缺少 version 字段。" }
  if ($release.version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
    throw "$versionFile 的版本号 '$($release.version)' 不是 MAJOR.MINOR.PATCH[-suffix]。"
  }
  return $release
}

function Assert-VersionsMatch([string]$Version) {
  $coreVersion = Get-CargoSectionVersion (Join-Path $root 'core\Cargo.toml') 'workspace.package'
  $androidVersion = Get-RegexVersion (Join-Path $androidDir 'app\build.gradle.kts') 'versionName\s*=\s*"([^"]+)"'
  $gtkVersion = Get-CargoSectionVersion (Join-Path $linuxCrate 'Cargo.toml') 'package'
  $winuiVersion = Get-RegexVersion $winuiProject '<Version>\s*([^<]+?)\s*</Version>'

  $sources = @(
    [pscustomobject]@{ Name = 'core/Cargo.toml [workspace.package]'; Value = $coreVersion },
    [pscustomobject]@{ Name = 'platforms/android/app/build.gradle.kts versionName'; Value = $androidVersion },
    [pscustomobject]@{ Name = 'platforms/linux/sciark-gtk/Cargo.toml version'; Value = $gtkVersion },
    [pscustomobject]@{ Name = 'platforms/windows/SciArk.WinUI/SciArk.WinUI.csproj <Version>'; Value = $winuiVersion }
  )

  $bad = @($sources | Where-Object { $_.Value -ne $Version })
  if ($bad.Count -eq 0) {
    Write-Host "版本一致：$Version（release/version.json、core、Android、GTK、WinUI）" -ForegroundColor Green
    return
  }

  $detail = ($sources | ForEach-Object {
      $value = if ($_.Value) { $_.Value } else { '<缺失>' }
      '  {0,-58} {1}' -f $_.Name, $value
    }) -join "`n"
  throw "版本不一致，已停止打包。`n  release/version.json = $Version`n$detail`n请先把以上文件统一到 $Version 再运行。"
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

function Invoke-WindowsPackage([string]$Version) {
  Write-Step "Windows x64 - SciArk $Version"
  $stage = Join-Path $stageRoot 'win-x64'
  $zip = Join-Path $releaseDir "SciArk-$Version-win-x64.zip"

  # WinUI 自包含发布在 exe 被占用时会失败；这是本项目的进程，直接结束。
  $running = Get-Process -Name 'SciArk.WinUI' -ErrorAction SilentlyContinue
  if ($running) {
    Write-Host "停止运行中的 SciArk.WinUI（$($running.Count) 个进程）以释放发布目录。"
    $running | Stop-Process -Force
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
    Write-Host "跳过编译，复用 $stage"
  }

  $exe = Join-Path $stage 'SciArk.WinUI.exe'
  if (-not (Test-Path -LiteralPath $exe)) { throw "发布目录缺少 SciArk.WinUI.exe：$stage" }

  # 原生核心是单独部署的；dotnet publish 不负责它。
  $coreDll = Join-Path $stage 'sciark_core.dll'
  if (-not (Test-Path -LiteralPath $coreDll)) {
    if (Test-Path -LiteralPath $winuiCoreDll) {
      Write-Host "复制原生核心：$winuiCoreDll -> $coreDll"
      Copy-Item -LiteralPath $winuiCoreDll -Destination $coreDll -Force
    }
  }
  if (-not (Test-Path -LiteralPath $coreDll)) {
    throw "发布目录缺少 sciark_core.dll，且项目目录也没有：$winuiCoreDll"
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

function Invoke-LinuxPackage([string]$Version) {
  Write-Step "Linux x64 - SciArk $Version"
  $stage = Join-Path $stageRoot 'linux-x64'
  $tarball = Join-Path $releaseDir "SciArk-$Version-linux-x64.tar.gz"

  if (-not $SkipBuild) {
    $wslCrate = ConvertTo-WslPath $linuxCrate
    Write-Host "WSL ${wslDistro}: cd $wslCrate && cargo build --release"
    & wsl -d $wslDistro -- bash -lc "cd '$wslCrate' && cargo build --release"
    if ($LASTEXITCODE -ne 0) { throw "Linux cargo build 失败（exit $LASTEXITCODE）。" }
  }
  else {
    Write-Host '跳过编译，复用 target/release/sciark-gtk。'
  }

  if (-not (Test-Path -LiteralPath $linuxBinary)) {
    throw "缺少 Linux 构建产物：$linuxBinary（先运行 cargo build --release）"
  }

  New-CleanDirectory $stage
  Copy-Item -LiteralPath $linuxBinary -Destination (Join-Path $stage 'sciark-gtk') -Force
  Copy-Item -LiteralPath (Join-Path $linuxCrate 'README.md') -Destination (Join-Path $stage 'README.md') -Force

  $desktop = @(
    '[Desktop Entry]',
    'Type=Application',
    'Name=SciArk',
    'Name[zh_CN]=智研方舟',
    'Comment=Native Linux research workspace (GTK 4)',
    'Exec=sciark-gtk',
    'Terminal=false',
    'Categories=Office;Education;Science;',
    'StartupWMClass=sciark-gtk'
  ) -join "`n"
  Set-Content -LiteralPath (Join-Path $stage 'sciark-gtk.desktop') -Value ($desktop + "`n") -Encoding utf8NoBOM

  if (Test-Path -LiteralPath $tarball) { Remove-Item -LiteralPath $tarball -Force }
  $wslStage = ConvertTo-WslPath $stage
  $wslTar = ConvertTo-WslPath $tarball
  # 在 WSL 里打包，保留可执行位；README 里说明系统 GTK/WebKitGTK 依赖。
  & wsl -d $wslDistro -- bash -lc "cd '$wslStage' && chmod +x sciark-gtk && tar -czf '$wslTar' ."
  if ($LASTEXITCODE -ne 0) { throw "Linux tar.gz 打包失败（exit $LASTEXITCODE）。" }

  Write-Host "生成 $tarball" -ForegroundColor Green
  Write-Host '签名状态：未签名（Linux 包不做 GPG 签名）。'
  return (Get-ArtifactSummary $tarball)
}

function Invoke-AndroidPackage([string]$Version) {
  Write-Step "Android - SciArk $Version"
  $apkOut = Join-Path $releaseDir "SciArk-$Version-android.apk"

  # Gradle 8.10.2 不支持 Java 25，构建必须固定到 JDK 21（可用 SCIARK_JAVA_HOME 覆盖）。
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
      Write-Host "JAVA_HOME=$env:JAVA_HOME"
      Write-Host "ANDROID_HOME=$env:ANDROID_HOME"
      & .\gradlew.bat --no-daemon assembleRelease
      if ($LASTEXITCODE -eq 0) {
        $buildKind = 'release'
      }
      else {
        Write-Warning "assembleRelease 失败（exit $LASTEXITCODE），回退 assembleDebug；产物是 debug 签名，不能当正式发布包。"
        & .\gradlew.bat --no-daemon assembleDebug
        if ($LASTEXITCODE -ne 0) { throw 'Android 构建失败（assembleRelease 与 assembleDebug 均失败）。' }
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
  if (-not $sourceApk) { throw '未找到 Android APK（既没有 release 也没有 debug 产物）。' }

  Copy-Item -LiteralPath $sourceApk -Destination $apkOut -Force

  $fileName = Split-Path -Leaf $sourceApk
  $signing = if ($fileName -match 'unsigned') {
    '未签名（release unsigned；gradle 未配置 SCIARK_KEYSTORE_* 时属正常）'
  }
  elseif ($buildKind -eq 'debug') {
    'debug keystore 签名（不是发布签名）'
  }
  else {
    'release 签名（由 gradle signingConfig 生成）'
  }
  if ($buildKind -eq 'debug') {
    Write-Warning "Android 包来自 assembleDebug（$fileName）；如需正式包，先配置 SCIARK_KEYSTORE_PATH 等签名环境变量。"
  }

  Write-Host "生成 $apkOut" -ForegroundColor Green
  Write-Host "签名状态：$signing"
  return (Get-ArtifactSummary $apkOut)
}

# ---------------------------------------------------------------- 主流程

New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
$release = Read-ReleaseVersion
$version = $release.version
Assert-VersionsMatch $version

if (-not $SkipBuild) {
  # stage 每次重建，避免旧文件混进新包；-SkipBuild 时保留已有 stage。
  New-Item -ItemType Directory -Path $stageRoot -Force | Out-Null
}

$results = @()
switch ($Platform) {
  'windows' { $results += Invoke-WindowsPackage $version }
  'linux' { $results += Invoke-LinuxPackage $version }
  'android' { $results += Invoke-AndroidPackage $version }
  'all' {
    $results += Invoke-WindowsPackage $version
    $results += Invoke-LinuxPackage $version
    $results += Invoke-AndroidPackage $version
  }
}

Write-Step "打包完成 - $version"
$results | Format-Table -AutoSize Name, Bytes, Sha256
Write-Host ''
Write-Host '下一步：node scripts/release-manifest.mjs 生成 release/manifest.json 与 release/CHECKSUMS.txt。'
