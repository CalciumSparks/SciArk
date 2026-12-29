# SciArk local phase release helper: validates version parity and release notes,
# creates an annotated v<version> tag, and pushes the current branch + tag to origin.
param(
    [switch]$DryRun,
    [switch]$AllowDirty,
    [switch]$UseSsh443
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargo = Get-Content 'core\Cargo.toml' -Raw
$coreMatch = [regex]::Match($cargo, '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
if (-not $coreMatch.Success) { throw 'Cannot parse [workspace.package].version from core/Cargo.toml' }
$coreVer = $coreMatch.Groups[1].Value

$gradle = Get-Content 'platforms\android\app\build.gradle.kts' -Raw
$andMatch = [regex]::Match($gradle, 'versionName\s*=\s*"([^"]+)"')
if (-not $andMatch.Success) { throw 'Cannot parse versionName from app/build.gradle.kts' }
$andVer = $andMatch.Groups[1].Value

$deskCargo = Get-Content 'platforms\desktop\Cargo.toml' -Raw
$deskCargoMatch = [regex]::Match($deskCargo, '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
if (-not $deskCargoMatch.Success) { throw 'Cannot parse [workspace.package].version from platforms/desktop/Cargo.toml' }
$deskCargoVer = $deskCargoMatch.Groups[1].Value

$deskPkg = Get-Content 'platforms\desktop\package.json' -Raw | ConvertFrom-Json
$deskPkgVer = [string]$deskPkg.version

$deskTauri = Get-Content 'platforms\desktop\src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json
$deskTauriVer = [string]$deskTauri.version

if ($coreVer -ne $andVer -or $coreVer -ne $deskCargoVer -or $coreVer -ne $deskPkgVer -or $coreVer -ne $deskTauriVer) {
    throw "Version mismatch: core=$coreVer android=$andVer desktopCargo=$deskCargoVer desktopPkg=$deskPkgVer desktopTauri=$deskTauriVer"
}

$winuiPath = 'platforms\windows\SciArk.WinUI\SciArk.WinUI.csproj'
if (Test-Path -LiteralPath $winuiPath) {
    $csproj = Get-Content $winuiPath -Raw
    $winMatch = [regex]::Match($csproj, '<Version>([^<]+)</Version>')
    if (-not $winMatch.Success) { throw 'Cannot parse <Version> from SciArk.WinUI.csproj' }
    $winVer = $winMatch.Groups[1].Value
    if ($coreVer -ne $winVer) {
        throw "Version mismatch with deprecated WinUI 3: core=$coreVer windows=$winVer"
    }
}

if (-not (Test-Path 'release\notes.md')) {
    throw 'release/notes.md is missing'
}
$notes = Get-Content 'release\notes.md' -Raw -Encoding UTF8
if ([string]::IsNullOrWhiteSpace($notes)) {
    throw 'release/notes.md is empty'
}
if ($notes.Length -gt 2000) {
    throw "release/notes.md exceeds 2000 chars ($($notes.Length))"
}

if (-not $AllowDirty) {
    $dirty = git status --porcelain --untracked-files=no
    if ($dirty) {
        throw "Tracked working tree changes exist; commit them first or pass -AllowDirty:`n$dirty"
    }
}

$tag = "v$coreVer"
$branch = (git branch --show-current).Trim()
if ([string]::IsNullOrWhiteSpace($branch)) {
    throw 'Detached HEAD; checkout a branch before releasing.'
}

Write-Host "Release check OK: version=$coreVer tag=$tag branch=$branch notes=$($notes.Length) chars"

if ($DryRun) {
    Write-Host 'DryRun mode: skipping git tag and git push.'
    exit 0
}

$existingTag = git tag --list $tag
if (-not $existingTag) {
    git tag -a $tag -m "SciArk $coreVer"
    if ($LASTEXITCODE -ne 0) { throw "Failed to create tag $tag" }
} else {
    Write-Host "Tag $tag already exists locally."
}

if ($UseSsh443) {
    $sshCmd = 'ssh -p 443 -o BatchMode=yes -o ConnectTimeout=15 -o StrictHostKeyChecking=accept-new'
    $remoteUrl = 'ssh://git@ssh.github.com:443/CalciumSparks/SciArk.git'
    git -c "core.sshCommand=$sshCmd" push $remoteUrl $branch $tag
    if ($LASTEXITCODE -ne 0) { throw "Failed to push $branch and $tag via SSH:443" }
} else {
    git push origin $branch
    if ($LASTEXITCODE -ne 0) { throw "Failed to push branch $branch (try -UseSsh443 if port 22 is blocked)" }
    git push origin $tag
    if ($LASTEXITCODE -ne 0) { throw "Failed to push tag $tag (try -UseSsh443 if port 22 is blocked)" }
}

Write-Host "Pushed $branch and $tag. GitHub Actions CI/CD will build and publish Release $tag."
