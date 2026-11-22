#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M3 drafts surface of the Windows C ABI: drafts.list/get/save,
CJK-aware word counts, ordering and validation.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database next to this script:
the reported core version, a side-effect-free empty list, projects.create, a blank draft
save, a CJK draft save with computed section counts, an update that preserves createdAt,
list ordering/counts, get with an omitted draftId, get of an unknown draft (not_found),
and invalid payloads. Exits 0 when every check passes, 1 otherwise.

.EXAMPLE
pwsh core/scripts/smoke-m3.ps1
pwsh core/scripts/smoke-m3.ps1 -DllPath .\build\sciark_core.dll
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
$db = Join-Path $work ('sciark-m3-' + [guid]::NewGuid().ToString('N') + '.db')
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = Split-Path -Parent $db

if (-not ('SciArkCoreM3Smoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreM3Smoke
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
    $status = [SciArkCoreM3Smoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreM3Smoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body; Json = if ($body) { $body | ConvertFrom-Json } else { $null } }
}

function Has-Key($object, [string]$name) {
    return @($object.PSObject.Properties.Name) -contains $name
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
    $version = [Runtime.InteropServices.Marshal]::PtrToStringUTF8([SciArkCoreM3Smoke]::sciark_core_version())
    Assert ($version -eq '0.6.0') 'sciark_core_version reports 0.6.0' $version

    $initial = Invoke-Core '{"id":1,"method":"core.version"}'
    Assert ($initial.Status -eq 0 -and $initial.Json.ok -eq $true) 'core.version succeeds' $initial.Body
    Assert ($initial.Json.result.version -eq '0.6.0' -and $initial.Json.result.contract -eq 1) 'core.version is 0.6.0/contract 1' $initial.Body

    $missing = Invoke-Core '{"id":2,"method":"drafts.list","params":{"projectId":"missing-project"}}'
    Assert ($missing.Json.ok -eq $true -and @($missing.Json.result.drafts).Count -eq 0) 'empty profile lists no drafts' $missing.Body
    Assert (-not (Test-Path -LiteralPath $db)) 'drafts.list did not create the database' $db

    $created = Invoke-Core '{"id":3,"method":"projects.create","params":{"title":"M3 smoke","question":"Do drafts persist?"}}'
    $projectId = $created.Json.result.id
    Assert ($created.Status -eq 0 -and $projectId) 'project created' $created.Body

    $empty = Invoke-Core ('{"id":4,"method":"drafts.list","params":{"projectId":"' + $projectId + '"}}')
    Assert ($empty.Json.ok -eq $true -and @($empty.Json.result.drafts).Count -eq 0) 'a new project has no drafts' $empty.Body

    $blankRequest = '{"id":5,"method":"drafts.save","params":{"projectId":"' + $projectId + '","draft":{"title":"","sections":[],"latexSource":""}}}'
    $blank = Invoke-Core $blankRequest
    $blankId = $blank.Json.result.id
    Assert ($blank.Status -eq 0 -and $blank.Json.ok -eq $true) 'blank draft saves' $blank.Body
    Assert ([bool]$blankId -and $blank.Json.result.title -eq '未命名文稿') 'blank title becomes 未命名文稿' $blank.Body
    Assert (@($blank.Json.result.sections).Count -eq 0 -and $blank.Json.result.latexSource -eq '') 'blank draft has no sections and an empty latexSource' $blank.Body
    Assert (-not (Has-Key $blank.Json.result 'templateId')) 'absent templateId is omitted' $blank.Body
    Assert (-not (Has-Key $blank.Json.result 'wordCount')) 'DraftDocument has no top-level wordCount' $blank.Body

    Start-Sleep -Milliseconds 50
    $draftId = 'm3-draft-1'
    $cjkContent = '数字转型改变了创新生态。'
    $mixedContent = 'Hello, AI 驱动的世界！'
    $saveRequest = '{"id":6,"method":"drafts.save","params":{"projectId":"' + $projectId + '","draft":{"id":"' + $draftId + '","title":"数字转型与创新生态","sections":[{"key":"introduction","title":"引言","content":"' + $cjkContent + '","wordCount":999},{"key":"discussion","title":"讨论","content":"' + $mixedContent + '"}],"latexSource":"\\documentclass{article}","templateId":"paper-template"}}}'
    $saved = Invoke-Core $saveRequest
    $savedDraft = $saved.Json.result
    Assert ($saved.Status -eq 0 -and $saved.Json.ok -eq $true) 'CJK draft saves' $saved.Body
    Assert ($savedDraft.id -eq $draftId -and $savedDraft.projectId -eq $projectId) 'save returns the stored identity' $saved.Body
    Assert (@($savedDraft.sections).Count -eq 2) 'save stores both sections' $saved.Body
    Assert ($savedDraft.sections[0].wordCount -eq 11 -and $savedDraft.sections[1].wordCount -eq 7) 'section word counts are CJK-aware' $saved.Body
    Assert ($savedDraft.sections[0].wordCount -ne 999) 'client wordCount is ignored' $saved.Body
    Assert ($savedDraft.latexSource -eq '\documentclass{article}' -and $savedDraft.templateId -eq 'paper-template') 'latexSource and templateId round-trip' $saved.Body
    $createdAt = $savedDraft.createdAt
    $firstUpdatedAt = $savedDraft.updatedAt
    Assert ($createdAt -and $firstUpdatedAt) 'timestamps are present' $saved.Body

    Start-Sleep -Milliseconds 50
    $updateRequest = '{"id":7,"method":"drafts.save","params":{"projectId":"' + $projectId + '","draft":{"id":"' + $draftId + '","title":"数字转型与创新生态（修订）","sections":[{"key":"introduction","title":"引言","content":"更新后的内容。"}],"latexSource":""}}}'
    $updated = Invoke-Core $updateRequest
    $updatedDraft = $updated.Json.result
    Assert ($updated.Status -eq 0 -and @($updatedDraft.sections).Count -eq 1) 'save updates the draft' $updated.Body
    Assert ($updatedDraft.createdAt -eq $createdAt) 'update preserves createdAt' $updated.Body
    Assert ($updatedDraft.updatedAt -ne $firstUpdatedAt) 'update refreshes updatedAt' $updated.Body
    Assert ($updatedDraft.sections[0].wordCount -eq 6) 'updated section count is recomputed' $updated.Body
    Assert (-not (Has-Key $updatedDraft 'templateId')) 'omitted templateId clears the assignment' $updated.Body

    $list = Invoke-Core ('{"id":8,"method":"drafts.list","params":{"projectId":"' + $projectId + '"}}')
    $summaries = @($list.Json.result.drafts)
    Assert ($list.Status -eq 0 -and $summaries.Count -eq 2) 'list returns both drafts' $list.Body
    Assert ($summaries[0].id -eq $draftId) 'list is newest first' $list.Body
    Assert ($summaries[0].wordCount -eq 6 -and $summaries[0].sectionCount -eq 1) 'summary reports updated counts' $list.Body
    Assert ($summaries[1].id -eq $blankId -and $summaries[1].wordCount -eq 0 -and $summaries[1].sectionCount -eq 0) 'blank draft summary is zeroed' $list.Body
    Assert (-not (Has-Key $summaries[0] 'templateId')) 'list omits an absent templateId' $list.Body

    $latest = Invoke-Core ('{"id":9,"method":"drafts.get","params":{"projectId":"' + $projectId + '"}}')
    Assert ($latest.Json.ok -eq $true -and $latest.Json.result.id -eq $draftId) 'get without draftId returns the newest draft' $latest.Body

    $fetched = Invoke-Core ('{"id":10,"method":"drafts.get","params":{"projectId":"' + $projectId + '","draftId":"' + $draftId + '"}}')
    Assert ($fetched.Json.ok -eq $true -and $fetched.Json.result.title -eq '数字转型与创新生态（修订）') 'get by id returns the updated draft' $fetched.Body

    $unknown = Invoke-Core ('{"id":11,"method":"drafts.get","params":{"projectId":"' + $projectId + '","draftId":"does-not-exist"}}')
    Assert ($unknown.Json.ok -eq $false -and $unknown.Json.error.code -eq 'not_found') 'unknown draft is not_found' $unknown.Body

    $badSections = Invoke-Core ('{"id":12,"method":"drafts.save","params":{"projectId":"' + $projectId + '","draft":{"title":"x","sections":[{"key":"","title":"t","content":"c"}]}}}')
    Assert ($badSections.Json.ok -eq $false -and $badSections.Json.error.code -eq 'invalid_params') 'blank section key is invalid_params' $badSections.Body

    $badProject = Invoke-Core '{"id":13,"method":"drafts.save","params":{"projectId":"missing-project","draft":{"title":"x","sections":[]}}}'
    Assert ($badProject.Json.ok -eq $false -and $badProject.Json.error.code -eq 'not_found') 'unknown project save is not_found' $badProject.Body

    $other = Invoke-Core '{"id":14,"method":"projects.create","params":{"title":"M3 smoke other"}}'
    $otherId = $other.Json.result.id
    $reused = Invoke-Core ('{"id":15,"method":"drafts.save","params":{"projectId":"' + $otherId + '","draft":{"id":"' + $draftId + '","title":"x","sections":[]}}}')
    Assert ($reused.Json.ok -eq $false -and $reused.Json.error.code -eq 'invalid_params') 'reusing an id in another project is invalid_params' $reused.Body
}
finally {
    foreach ($path in @($db, "$db-journal", "$db-wal", "$db-shm")) {
        Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    }
}

if ($failures.Count -gt 0) {
    Write-Host "$($failures.Count) check(s) failed" -ForegroundColor Red
    exit 1
}
Write-Host 'all M3 drafts ABI checks passed' -ForegroundColor Green
