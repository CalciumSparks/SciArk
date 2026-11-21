#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the Windows C ABI (sciark_core.dll) through P/Invoke.

.DESCRIPTION
Loads the cross-built DLL, checks `sciark_core_version()`, then dispatches
projects.create / projects.list / app.bootstrap and a malformed request against a
throwaway database. Exits 0 when every check passes, 1 otherwise.

The database is created next to this script rather than in %TEMP% because some
endpoint-protection products sandbox freshly built executables and deny writes in
the temp directory.

.EXAMPLE
pwsh core/scripts/smoke-abi.ps1
pwsh core/scripts/smoke-abi.ps1 -DllPath .\build\sciark_core.dll
#>
param(
    [string]$DllPath = (Join-Path $PSScriptRoot '..\target\x86_64-pc-windows-gnu\release\sciark_core.dll'),
    [string]$WorkDir = $PSScriptRoot
)

$ErrorActionPreference = 'Stop'

$resolved = Resolve-Path -LiteralPath $DllPath -ErrorAction SilentlyContinue
if (-not $resolved) {
    throw "sciark_core.dll not found at '$DllPath' (build with: cargo build --release --target x86_64-pc-windows-gnu)"
}
$DllPath = $resolved.Path
$db = Join-Path (Resolve-Path -LiteralPath $WorkDir).Path ('sciark-abi-' + [guid]::NewGuid().ToString('N') + '.db')
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = Split-Path -Parent $db

if (-not ('SciArkCoreSmoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreSmoke
{
    [DllImport(@"$DllPath", CallingConvention = CallingConvention.Cdecl)]
    public static extern int sciark_core_invoke([MarshalAs(UnmanagedType.LPUTF8Str)] string request, out IntPtr response);

    [DllImport(@"$DllPath", CallingConvention = CallingConvention.Cdecl)]
    public static extern void sciark_core_free(IntPtr response);

    [DllImport(@"$DllPath", CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr sciark_core_version();
}
"@
}

function Invoke-Core([string]$json) {
    $response = [IntPtr]::Zero
    $status = [SciArkCoreSmoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreSmoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body }
}

$failures = [System.Collections.Generic.List[string]]::new()

function Assert([bool]$condition, [string]$message) {
    if ($condition) { Write-Host "  ok   $message" } else { $failures.Add($message); Write-Host "  FAIL $message" }
}

try {
    $version = [Runtime.InteropServices.Marshal]::PtrToStringUTF8([SciArkCoreSmoke]::sciark_core_version())
    Write-Host "sciark_core.dll: $DllPath"
    Assert ($version -match '^\d+\.\d+\.\d+') "version is semver ($version)"

    $create = Invoke-Core '{"id":"smoke-1","method":"projects.create","params":{"title":"ABI smoke","question":"Does the DLL link?"}}'
    $created = if ($create.Body) { $create.Body | ConvertFrom-Json } else { $null }
    Assert ($create.Status -eq 0) 'create status is 0'
    Assert ($created.ok -eq $true) 'create returns ok:true'
    Assert ($created.result.id -match '^[0-9a-f-]{36}$') 'create returns a uuid'
    Assert ($created.result.stage -eq 'literature') 'create derives stage from question'

    $list = Invoke-Core '{"id":"smoke-2","method":"projects.list","params":{}}'
    $listed = if ($list.Body) { $list.Body | ConvertFrom-Json } else { $null }
    Assert ($list.Status -eq 0 -and $listed.ok -eq $true) 'list returns ok:true'
    Assert (@($listed.result).Count -eq 1) 'list contains the created project'

    $bootstrap = Invoke-Core '{"id":"smoke-3","method":"app.bootstrap","params":{}}'
    $boot = if ($bootstrap.Body) { $bootstrap.Body | ConvertFrom-Json } else { $null }
    Assert ($bootstrap.Status -eq 0 -and $boot.ok -eq $true) 'bootstrap returns ok:true'
    Assert ($boot.result.dataDir -eq (Split-Path -Parent $db)) 'bootstrap reports the data dir'
    Assert ($boot.result.settings.theme -eq 'voyage' -and $boot.result.settings.locale -eq 'zh-CN') 'bootstrap carries default settings'

    $bad = Invoke-Core 'not json'
    $badBody = $bad.Body | ConvertFrom-Json
    Assert ($bad.Status -eq 1) 'malformed request status is 1'
    Assert ($badBody.error.code -eq 'invalid_request') 'malformed request reports invalid_request'
}
finally {
    Remove-Item -LiteralPath $db -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath ($db + '-journal') -Force -ErrorAction SilentlyContinue
}

if ($failures.Count -gt 0) {
    Write-Host "$($failures.Count) check(s) failed" -ForegroundColor Red
    exit 1
}
Write-Host 'all ABI checks passed' -ForegroundColor Green
