#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M3.2 writing surface of the Windows C ABI: templates, draft
history (snapshot/versions/restore) and BibTeX export.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database next to this script:
the reported core version, the static template catalogue, a draft save, a snapshot
with the default label, version listing, a draft update, a restore that preserves
createdAt and legacy desktop-only columns, error cases, papers.import and papers.bibtex.
Exits 0 when every check passes, 1 otherwise.

.EXAMPLE
pwsh core/scripts/smoke-m3_2.ps1
pwsh core/scripts/smoke-m3_2.ps1 -DllPath .\build\sciark_core.dll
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
$db = Join-Path $work ('sciark-m3_2-' + [guid]::NewGuid().ToString('N') + '.db')
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = Split-Path -Parent $db

if (-not ('SciArkCoreM32Smoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreM32Smoke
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
    $status = [SciArkCoreM32Smoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreM32Smoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body; Json = if ($body) { $body | ConvertFrom-Json } else { $null } }
}

function Has-Key($object, [string]$name) {
    return @($object.PSObject.Properties.Name) -contains $name
}

function Request([string]$method, $params = @{}) {
    $payload = [ordered]@{ id = 1; method = $method; params = $params }
    return ($payload | ConvertTo-Json -Compress -Depth 12)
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
    $version = [Runtime.InteropServices.Marshal]::PtrToStringUTF8([SciArkCoreM32Smoke]::sciark_core_version())
    Assert ($version -eq '0.6.0') 'sciark_core_version reports 0.6.0' $version

    $initial = Invoke-Core (Request 'core.version')
    Assert ($initial.Status -eq 0 -and $initial.Json.ok -eq $true) 'core.version succeeds' $initial.Body
    Assert ($initial.Json.result.version -eq '0.6.0' -and $initial.Json.result.contract -eq 1) 'core.version is 0.6.0/contract 1' $initial.Body

    $catalogue = Invoke-Core (Request 'drafts.templates')
    $templates = @($catalogue.Json.result.templates)
    Assert ($catalogue.Status -eq 0 -and $catalogue.Json.ok -eq $true) 'drafts.templates succeeds' $catalogue.Body
    Assert ($templates.Count -eq 4) 'the catalogue has four templates' $catalogue.Body
    Assert ((@($templates | ForEach-Object { $_.id }) -join ',') -eq 'article-en,ctexart-zh,report,ieee') 'template ids and order are stable' $catalogue.Body
    Assert (@($templates | Where-Object { $_.language -notin @('en', 'zh') }).Count -eq 0) 'template languages are en/zh' $catalogue.Body
    Assert (@($templates | Where-Object { $_.latexSource -notmatch '\\documentclass' -or $_.latexSource -notmatch '\\end\{document\}' }).Count -eq 0) 'every template is a complete document' $catalogue.Body
    Assert (@($templates | Where-Object { @($_.sectionTitles).Count -eq 0 }).Count -eq 0) 'every template has section outlines' $catalogue.Body
    Assert (-not (Test-Path -LiteralPath $db)) 'drafts.templates did not create the database' $db

    $missingVersions = Invoke-Core (Request 'drafts.versions' @{ projectId = 'missing-project'; draftId = 'missing-draft' })
    Assert ($missingVersions.Json.ok -eq $false -and $missingVersions.Json.error.code -eq 'not_found') 'versions without a draft is not_found' $missingVersions.Body

    $created = Invoke-Core (Request 'projects.create' @{ title = 'M3.2 smoke'; question = 'Do snapshots persist?' })
    $projectId = $created.Json.result.id
    Assert ($created.Status -eq 0 -and $projectId) 'project created' $created.Body

    $draftId = 'm3_2-draft'
    $sections = @(
        @{ key = 'introduction'; title = '引言'; content = '数字转型改变了创新生态。' },
        @{ key = 'discussion'; title = 'Discussion'; content = 'Hello, AI 驱动的世界！' }
    )
    $latex = '\documentclass{article}\begin{document}old\end{document}'
    $saved = Invoke-Core (Request 'drafts.save' @{
            projectId = $projectId
            draft     = @{ id = $draftId; title = '版本快照测试'; sections = $sections; latexSource = $latex; templateId = 'article-en' }
        })
    $savedDraft = $saved.Json.result
    Assert ($saved.Status -eq 0 -and $saved.Json.ok -eq $true) 'draft saves' $saved.Body
    Assert ($savedDraft.sections[0].wordCount -eq 11 -and $savedDraft.sections[1].wordCount -eq 7) 'draft word counts are CJK-aware' $saved.Body
    $createdAt = $savedDraft.createdAt

    $emptyVersions = Invoke-Core (Request 'drafts.versions' @{ projectId = $projectId; draftId = $draftId })
    Assert ($emptyVersions.Json.ok -eq $true -and @($emptyVersions.Json.result.versions).Count -eq 0) 'a new draft has no versions' $emptyVersions.Body

    $snapshot = Invoke-Core (Request 'drafts.snapshot' @{ projectId = $projectId; draftId = $draftId; label = '   ' })
    $version = $snapshot.Json.result.version
    $versionId = $version.id
    Assert ($snapshot.Status -eq 0 -and $snapshot.Json.ok -eq $true) 'snapshot succeeds' $snapshot.Body
    Assert ($version.label -eq '未命名快照') 'blank label becomes 未命名快照' $snapshot.Body
    Assert ($version.draftId -eq $draftId -and $version.title -eq '版本快照测试') 'snapshot records draft identity and title' $snapshot.Body
    Assert ($version.wordCount -eq 18 -and $version.createdAt) 'snapshot records word count and createdAt' $snapshot.Body
    Assert (-not (Has-Key $version 'sections')) 'version summary does not embed sections' $snapshot.Body

    $listed = Invoke-Core (Request 'drafts.versions' @{ projectId = $projectId; draftId = $draftId })
    $versions = @($listed.Json.result.versions)
    Assert ($listed.Json.ok -eq $true -and $versions.Count -eq 1 -and $versions[0].id -eq $versionId) 'versions lists the snapshot' $listed.Body
    Assert ($versions[0].wordCount -eq 18 -and $versions[0].title -eq '版本快照测试') 'version summary keeps the snapshot counts' $listed.Body

    Start-Sleep -Milliseconds 30
    $updated = Invoke-Core (Request 'drafts.save' @{
            projectId = $projectId
            draft     = @{ id = $draftId; title = '版本快照测试（修订）'; sections = @(@{ key = 'body'; title = 'Body'; content = '更新后的内容。' }); latexSource = '' }
        })
    Assert ($updated.Json.ok -eq $true -and @($updated.Json.result.sections).Count -eq 1) 'draft updates after snapshot' $updated.Body
    Assert (-not (Has-Key $updated.Json.result 'templateId')) 'omitted templateId clears the draft assignment' $updated.Body
    Assert ($updated.Json.result.createdAt -eq $createdAt) 'draft update preserves createdAt' $updated.Body

    $afterUpdate = Invoke-Core (Request 'drafts.versions' @{ projectId = $projectId; draftId = $draftId })
    Assert (@($afterUpdate.Json.result.versions).Count -eq 1 -and $afterUpdate.Json.result.versions[0].wordCount -eq 18) 'existing snapshot is unchanged by draft updates' $afterUpdate.Body

    $restored = Invoke-Core (Request 'drafts.restore' @{ projectId = $projectId; draftId = $draftId; versionId = $versionId })
    $restoredDraft = $restored.Json.result.draft
    Assert ($restored.Status -eq 0 -and $restored.Json.ok -eq $true) 'restore succeeds' $restored.Body
    Assert ($restoredDraft.title -eq '版本快照测试' -and @($restoredDraft.sections).Count -eq 2) 'restore brings back title and sections' $restored.Body
    Assert ($restoredDraft.sections[0].wordCount -eq 11 -and $restoredDraft.sections[1].wordCount -eq 7) 'restore recomputes section counts' $restored.Body
    Assert ($restoredDraft.latexSource -eq $latex -and $restoredDraft.templateId -eq 'article-en') 'restore brings back LaTeX and templateId' $restored.Body
    Assert ($restoredDraft.createdAt -eq $createdAt) 'restore preserves draft createdAt' $restored.Body

    $unknownVersion = Invoke-Core (Request 'drafts.restore' @{ projectId = $projectId; draftId = $draftId; versionId = 'does-not-exist' })
    Assert ($unknownVersion.Json.ok -eq $false -and $unknownVersion.Json.error.code -eq 'not_found') 'unknown version restore is not_found' $unknownVersion.Body

    $longLabel = 'x' * 121
    $badLabel = Invoke-Core (Request 'drafts.snapshot' @{ projectId = $projectId; draftId = $draftId; label = $longLabel })
    Assert ($badLabel.Json.ok -eq $false -and $badLabel.Json.error.code -eq 'invalid_params') 'overlong snapshot label is invalid_params' $badLabel.Body

    $badDraft = Invoke-Core (Request 'drafts.snapshot' @{ projectId = $projectId; draftId = 'missing-draft' })
    Assert ($badDraft.Json.ok -eq $false -and $badDraft.Json.error.code -eq 'not_found') 'snapshot of an unknown draft is not_found' $badDraft.Body

    $records = @(
        @{ title = 'Notes on the Analytical Engine'; authors = @('Ada Lovelace'); year = 2024; venue = 'Scientific Memoirs'; doi = '10.5555/engine'; abstract = 'A note.' },
        @{ title = 'Compilers for Business'; authors = @('Grace Hopper'); year = 2023; venue = 'Proceedings of the Symposium on Compilers'; doi = '10.5555/compilers' }
    )
    $imported = Invoke-Core (Request 'papers.import' @{ projectId = $projectId; records = $records })
    Assert ($imported.Json.ok -eq $true -and $imported.Json.result.imported -eq 2) 'papers.import stores two records' $imported.Body

    $papers = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    $paperList = @($papers.Json.result.papers)
    $paperIds = @($paperList | ForEach-Object { $_.id })
    Assert ($papers.Json.ok -eq $true -and $paperList.Count -eq 2) 'papers.list returns the imported records' $papers.Body

    $bib = Invoke-Core (Request 'papers.bibtex' @{ projectId = $projectId; ids = $paperIds })
    $entries = @($bib.Json.result.entries)
    Assert ($bib.Status -eq 0 -and $bib.Json.ok -eq $true) 'papers.bibtex succeeds' $bib.Body
    Assert ($entries.Count -eq 2) 'bibtex returns one entry per requested paper' $bib.Body
    Assert ((@($entries | ForEach-Object { $_.paperId }) -join ',') -eq ($paperIds -join ',')) 'bibtex preserves request order' $bib.Body
    $keys = @($entries | ForEach-Object { $_.key })
    Assert ($keys -contains 'lovelace2024notes' -and $keys -contains 'hopper2023compilers') 'citation keys are deterministic' $bib.Body
    Assert (@($entries | Where-Object { $_.bibtex -notmatch '^@(article|inproceedings)\{' }).Count -eq 0) 'bibtex entries have a document type' $bib.Body
    Assert (@($entries | Where-Object { $_.bibtex -notmatch 'title = \{' }).Count -eq 0) 'bibtex entries include titles' $bib.Body
    $thebibliography = $bib.Json.result.thebibliography
    Assert ($thebibliography -match '\\begin\{thebibliography\}' -and $thebibliography -match '\\end\{thebibliography\}') 'thebibliography is self-contained' $bib.Body
    Assert (($thebibliography -match '\\bibitem\{lovelace2024notes\}') -and ($thebibliography -match '\\bibitem\{hopper2023compilers\}')) 'thebibliography contains both keys' $bib.Body

    $emptyBib = Invoke-Core (Request 'papers.bibtex' @{ projectId = $projectId; ids = @() })
    Assert ($emptyBib.Json.ok -eq $true -and @($emptyBib.Json.result.entries).Count -eq 0 -and $emptyBib.Json.result.thebibliography -eq '') 'empty ids return an empty bibliography' $emptyBib.Body

    $unknownPaper = Invoke-Core (Request 'papers.bibtex' @{ projectId = $projectId; ids = @('missing-paper') })
    Assert ($unknownPaper.Json.ok -eq $false -and $unknownPaper.Json.error.code -eq 'not_found') 'unknown paper id is not_found' $unknownPaper.Body

    $missingIds = Invoke-Core (Request 'papers.bibtex' @{ projectId = $projectId })
    Assert ($missingIds.Json.ok -eq $false -and $missingIds.Json.error.code -eq 'invalid_params') 'missing bibtex ids is invalid_params' $missingIds.Body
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
Write-Host 'all M3.2 writing ABI checks passed' -ForegroundColor Green
