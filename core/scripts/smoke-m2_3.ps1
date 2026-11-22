#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M2.3a surface of the Windows C ABI: RIS import, WOS metadata,
dedupe, the 14-key papers.list and the campus source catalogue.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database next to this script:
the reported core version, project creation, a WOS RIS import (CRLF and bare-CR
payloads), metadata and tag assertions, DOI/title dedupe, caller source overrides,
record/size limits, an unknown project, and the 33-entry manual campus catalogue.
Exits 0 when every check passes, 1 otherwise.

.EXAMPLE
pwsh core/scripts/smoke-m2_3.ps1
pwsh core/scripts/smoke-m2_3.ps1 -DllPath .\build\sciark_core.dll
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
$root = (Resolve-Path -LiteralPath $WorkDir).Path
$work = Join-Path $root ('_smoke-m2_3-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work -Force | Out-Null
$db = Join-Path $work 'sciark.db'
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = $work

if (-not ('SciArkCoreM23Smoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreM23Smoke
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
    $status = [SciArkCoreM23Smoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreM23Smoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body; Json = if ($body) { $body | ConvertFrom-Json } else { $null } }
}

function Request([string]$method, $params = @{}) {
    $payload = [ordered]@{ id = 1; method = $method; params = $params }
    return ($payload | ConvertTo-Json -Compress -Depth 20)
}

function Property-Count($object) {
    return @($object.PSObject.Properties).Count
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

$wosRis = "TY  - JOUR`r`nTI  - Hard carbon anodes for sodium-ion batteries`r`nAU  - Zhang, San`r`nAU  - Li, Si and Wang, Wu`r`nPY  - 2021`r`nJO  - Journal of Power Sources`r`nDO  - https://doi.org/10.1016/J.JPOWSOUR.2021.123456.`r`nAB  - Porous hard carbon.`r`nUR  - https://example.org/wos`r`nAN  - WOS:001234567800001`r`nC3  - Qingdao University`r`nC3  - Shandong University`r`nTC  - 37`r`nKW  - hard carbon`r`nER  - `r`n"

try {
    $version = [Runtime.InteropServices.Marshal]::PtrToStringUTF8([SciArkCoreM23Smoke]::sciark_core_version())
    Assert ($version -eq '0.7.0') 'sciark_core_version reports 0.7.0' $version

    $initial = Invoke-Core (Request 'core.version')
    Assert ($initial.Json.ok -eq $true -and $initial.Json.result.version -eq '0.7.0' -and $initial.Json.result.contract -eq 1) 'core.version is 0.7.0/contract 1' $initial.Body

    $created = Invoke-Core (Request 'projects.create' @{ title = 'M2.3a smoke' })
    $projectId = $created.Json.result.id
    Assert ($created.Status -eq 0 -and $projectId) 'project created' $created.Body

    $imported = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = $wosRis })
    Assert ($imported.Json.ok -eq $true -and $imported.Json.result.imported -eq 1 -and $imported.Json.result.duplicates -eq 0) 'WOS RIS import inserts one record' $imported.Body

    $listed = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    $paper = @($listed.Json.result.papers)[0]
    Assert ($listed.Json.result.total -eq 1 -and (Property-Count $paper) -eq 14) 'papers.list emits fourteen keys' $listed.Body
    Assert ($paper.source -eq 'campus-db-1') 'a WOS accession defaults source to campus-db-1' $listed.Body
    Assert ($paper.doi -eq '10.1016/j.jpowsour.2021.123456') 'DOI is normalized' $listed.Body
    Assert ($paper.citationCount -eq 37) 'citationCount comes from TC' $listed.Body
    Assert ((@($paper.tags) -join '|') -eq 'hard carbon|WOS') 'tags carry keywords then WOS' $listed.Body
    Assert ((@($paper.institutions) -join '|') -eq 'Qingdao University|Shandong University') 'institutions come from C3' $listed.Body
    Assert ((@($paper.authors) -join '|') -eq 'Zhang, San|Li, Si|Wang, Wu') 'authors split on ; and the and joiner' $listed.Body

    $duplicate = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = $wosRis })
    Assert ($duplicate.Json.result.imported -eq 0 -and $duplicate.Json.result.duplicates -eq 1) 'a re-import is deduplicated by DOI' $duplicate.Body

    $overrideRis = "TY  - JOUR`nTI  - A caller-sourced record`nDO  - 10.1000/caller`nER  - `n"
    $override = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = $overrideRis; source = 'my-lab'; tags = @('imported') })
    Assert ($override.Json.result.imported -eq 1) 'a plain RIS record imports' $override.Body
    $withOverride = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    $caller = @($withOverride.Json.result.papers | Where-Object { $_.title -eq 'A caller-sourced record' })[0]
    Assert ($caller.source -eq 'my-lab' -and (@($caller.tags) -join '|') -eq 'imported') 'caller source and tags win' $withOverride.Body

    $crRis = $wosRis.Replace("`r`n", "`r").Replace('Hard carbon anodes for sodium-ion batteries', 'Bare CR record').Replace('10.1016/J.JPOWSOUR.2021.123456.', '10.1000/cr.')
    $cr = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = $crRis })
    Assert ($cr.Json.ok -eq $true -and $cr.Json.result.imported -eq 1) 'a bare-CR payload imports' $cr.Body

    $empty = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = "  `n " })
    Assert ($empty.Json.ok -eq $false -and $empty.Json.error.code -eq 'invalid_params') 'an empty payload is invalid_params' $empty.Body

    $many = (0..500 | ForEach-Object { "TY  - JOUR`nTI  - Extra $_`nDO  - 10.1000/x$_`nER  - `n" }) -join ''
    $tooMany = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = $many })
    Assert ($tooMany.Json.ok -eq $false -and $tooMany.Json.error.code -eq 'invalid_params') 'more than 500 records is invalid_params' $tooMany.Body

    $oversized = Invoke-Core (Request 'papers.importRis' @{ projectId = $projectId; ris = "TY  - JOUR`nTI  - $('A' * (10MB))`nER  - `n" })
    Assert ($oversized.Json.ok -eq $false -and $oversized.Json.error.code -eq 'invalid_params') 'an oversized payload is invalid_params' $oversized.Body

    $unknown = Invoke-Core (Request 'papers.importRis' @{ projectId = 'missing-project'; ris = $wosRis })
    Assert ($unknown.Json.ok -eq $false -and $unknown.Json.error.code -eq 'not_found') 'an unknown project is not_found' $unknown.Body

    $campus = Invoke-Core (Request 'literature.campusSources')
    $sources = @($campus.Json.result.sources)
    Assert ($campus.Json.ok -eq $true -and $sources.Count -eq 33) 'campusSources returns 33 sources' $campus.Body
    Assert (@($sources | Where-Object { $_.manual }).Count -eq 13) 'thirteen sources are manual' $campus.Body
    $scienceDirect = @($sources | Where-Object { $_.id -eq 'campus-db-2' })[0]
    Assert ($scienceDirect.searchUrl -eq 'https://www.sciencedirect.com/search?qs={q}' -and $scienceDirect.manual -eq $false) 'ScienceDirect carries a {q} template' $campus.Body
    $wos = @($sources | Where-Object { $_.id -eq 'campus-db-1' })[0]
    Assert ($wos.manual -eq $true -and $wos.group -eq 'foreign') 'Web of Science is a manual foreign source' $campus.Body
}
finally {
    foreach ($path in @($db, "$db-journal", "$db-wal", "$db-shm")) {
        Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failures.Count -gt 0) {
    Write-Host "$($failures.Count) check(s) failed" -ForegroundColor Red
    exit 1
}
Write-Host 'all M2.3a RIS/campus ABI checks passed' -ForegroundColor Green
