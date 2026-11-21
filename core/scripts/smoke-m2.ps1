#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M2/M2.1 surface of the Windows C ABI: literature catalogue,
papers.import dedupe, papers.list and the structured storage_error.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database next to this script:
literature.sources (catalogue only, no network I/O), projects.create, papers.import
twice (second call must be a duplicate), papers.list (mapping, paging, empty project and
invalid paging), projects.open, and projects.list against a corrupt database (must be a
typed storage_error carrying dataDir/storage). Exits 0 when every check passes, 1
otherwise.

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

    $secondRecord = '{"id":6,"method":"papers.import","params":{"projectId":"' + $projectId + '","records":[{"title":"Chemosynthesis in the dark","authors":["Carl Sagan"],"year":1999,"venue":"Ocean Notes","doi":"10.1000/DEF","source":"openalex"}]}}'
    $third = Invoke-Core $secondRecord
    Assert ($third.Status -eq 0 -and $third.Json.result.imported -eq 1) 'a distinct record is imported' $third.Body

    $page = Invoke-Core ('{"id":7,"method":"papers.list","params":{"projectId":"' + $projectId + '","limit":1,"offset":0}}')
    $paper = $page.Json.result.papers[0]
    Assert ($page.Status -eq 0 -and $page.Json.ok -eq $true) 'papers.list succeeds' $page.Body
    Assert ($page.Json.result.total -eq 2) 'papers.list total ignores paging' $page.Body
    Assert (@($page.Json.result.papers).Count -eq 1) 'papers.list honours limit' $page.Body
    Assert ($paper.title -and $paper.venue -and $paper.addedAt) 'paper carries title/venue/addedAt' $page.Body
    Assert ($paper.doi -match '^10\.1000/(abc|def)$') 'DOI is normalized' $page.Body
    Assert ($paper.source -in @('crossref', 'openalex')) 'source is mapped' $page.Body
    Assert ($paper.citationCount -eq 0) 'absent citationCount maps to 0' $page.Body
    Assert (@($paper.tags).Count -eq 0) 'absent tags map to []' $page.Body
    Assert (@($paper.authors).Count -eq 1) 'authors are an array' $page.Body

    $page2 = Invoke-Core ('{"id":8,"method":"papers.list","params":{"projectId":"' + $projectId + '","limit":1,"offset":1}}')
    Assert ($page2.Json.result.total -eq 2) 'offset page keeps the total' $page2.Body
    Assert ($page2.Json.result.papers[0].id -ne $paper.id) 'offset returns the next paper' $page2.Body

    $all = Invoke-Core ('{"id":9,"method":"papers.list","params":{"projectId":"' + $projectId + '"}}')
    Assert (@($all.Json.result.papers).Count -eq 2) 'default limit returns both papers' $all.Body
    $crossrefPaper = @($all.Json.result.papers | Where-Object { $_.doi -eq '10.1000/abc' })[0]
    Assert ($null -ne $crossrefPaper -and $crossrefPaper.source -eq 'crossref') 'imported DOI/source round-trip' $all.Body

    $unknown = Invoke-Core ('{"id":10,"method":"papers.list","params":{"projectId":"missing-project"}}')
    Assert ($unknown.Json.ok -eq $true -and $unknown.Json.result.total -eq 0 -and @($unknown.Json.result.papers).Count -eq 0) 'unknown project is an empty page' $unknown.Body

    $badPage = Invoke-Core ('{"id":11,"method":"papers.list","params":{"projectId":"' + $projectId + '","limit":0}}')
    Assert ($badPage.Json.ok -eq $false -and $badPage.Json.error.code -eq 'invalid_params') 'invalid limit is invalid_params' $badPage.Body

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
Write-Host 'all M2/M2.1 ABI checks passed' -ForegroundColor Green
