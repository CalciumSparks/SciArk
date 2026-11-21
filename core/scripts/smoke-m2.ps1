#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M2 surface of the Windows C ABI: literature catalogue, papers.import
dedupe and the structured storage_error.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database next to this script:
literature.sources (catalogue only, no network I/O), projects.create, papers.import
twice (second call must be a duplicate), projects.open, and projects.list against a
corrupt database (must be a typed storage_error carrying dataDir/storage). Exits 0
when every check passes, 1 otherwise.

.EXAMPLE
pwsh core/scripts/smoke-m2.ps1
pwsh core/scripts/smoke-m2.ps1 -DllPath .\build\sciark_core.dll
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
$work = (Resolve-Path -LiteralPath $WorkDir).Path
$db = Join-Path $work ('sciark-m2-' + [guid]::NewGuid().ToString('N') + '.db')
$broken = Join-Path $work ('sciark-m2-broken-' + [guid]::NewGuid().ToString('N') + '.db')
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = Split-Path -Parent $db

if (-not ('SciArkCoreM2Smoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreM2Smoke
{
    [DllImport(@"$DllPath", CallingConvention = CallingConvention.Cdecl)]
    public static extern int sciark_core_invoke([MarshalAs(UnmanagedType.LPUTF8Str)] string request, out IntPtr response);

    [DllImport(@"$DllPath", CallingConvention = CallingConvention.Cdecl)]
    public static extern void sciark_core_free(IntPtr response);
}
"@
}

function Invoke-Core([string]$json) {
    $response = [IntPtr]::Zero
    $status = [SciArkCoreM2Smoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreM2Smoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body; Json = if ($body) { $body | ConvertFrom-Json } else { $null } }
}

$failures = [System.Collections.Generic.List[string]]::new()

function Assert([bool]$condition, [string]$message, $detail = $null) {
    if ($condition) {
        Write-Host "  ok   $message"
    } else {
        $failures.Add($message)
        Write-Host "  FAIL $message : $detail"
    }
}

try {
    $sources = Invoke-Core '{"id":1,"method":"literature.sources"}'
    $enabled = @($sources.Json.result.sources | Where-Object { $_.enabled } | ForEach-Object { $_.id })
    Assert ($sources.Status -eq 0 -and $sources.Json.ok -eq $true) 'literature.sources succeeds' $sources.Body
    Assert (@($sources.Json.result.sources).Count -eq 12) 'catalogue lists all known sources' @($sources.Json.result.sources).Count
    Assert (($enabled -join ',') -eq 'crossref,openalex') 'only crossref and openalex are enabled' ($enabled -join ',')

    $created = Invoke-Core '{"id":2,"method":"projects.create","params":{"title":"M2 smoke","question":"Does import work?"}}'
    $projectId = $created.Json.result.id
    Assert ($created.Status -eq 0 -and $projectId) 'project created' $created.Body

    $record = '{"id":3,"method":"papers.import","params":{"projectId":"' + $projectId + '","records":[{"title":"Vent ecology","authors":["Ada Lovelace"],"year":2024,"venue":"Deep Sea Letters","doi":"10.1000/ABC","url":"https://doi.org/10.1000/abc","source":"crossref"}]}}'
    $first = Invoke-Core $record
    Assert ($first.Status -eq 0 -and $first.Json.result.imported -eq 1 -and $first.Json.result.duplicates -eq 0) 'first import stores one record' $first.Body
    $second = Invoke-Core $record
    Assert ($second.Status -eq 0 -and $second.Json.result.imported -eq 0 -and $second.Json.result.duplicates -eq 1) 'second import is deduped by DOI' $second.Body

    $opened = Invoke-Core ('{"id":4,"method":"projects.open","params":{"id":"' + $projectId + '"}}')
    Assert ($opened.Json.ok -eq $true) 'project still opens' $opened.Body

    Set-Content -LiteralPath $broken -Value 'not a sqlite database' -NoNewline
    $env:SCIARK_DB_PATH = $broken
    $errorResponse = Invoke-Core '{"id":5,"method":"projects.list"}'
    $errorCode = $errorResponse.Json.error.code
    $storage = $errorResponse.Json.error.data.storage
    Assert ($errorCode -eq 'storage_error') 'a corrupt database is a storage_error' $errorResponse.Body
    Assert ($storage.kind -eq 'schema_missing') 'storage.kind describes the failure' $errorResponse.Body
    Assert ($null -ne $errorResponse.Json.error.data.dataDir) 'storage_error carries dataDir' $errorResponse.Body
}
finally {
    foreach ($path in @($db, $broken, "$db-journal", "$broken-journal")) {
        Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    }
}

if ($failures.Count -gt 0) {
    Write-Host "$($failures.Count) check(s) failed" -ForegroundColor Red
    exit 1
}
Write-Host 'all M2 ABI checks passed' -ForegroundColor Green
