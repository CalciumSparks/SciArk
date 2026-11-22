#requires -Version 7.0
<#
.SYNOPSIS
Smoke-tests the M2.2 PDF surface of the Windows C ABI: import, duplicate attach,
read-back and the extended papers.list.

.DESCRIPTION
Loads the cross-built DLL and runs, against a throwaway database and attachment directory
next to this script: the reported core version, project creation, an empty list, a real
PDF import with metadata, the 13-key list, papers.pdf, duplicate attach by DOI and by
normalized title, a blank-title fallback, invalid sources, an unknown project, and the
missing-on-disk read path. Exits 0 when every check passes, 1 otherwise.

.EXAMPLE
pwsh core/scripts/smoke-m2_2.ps1
pwsh core/scripts/smoke-m2_2.ps1 -DllPath .\build\sciark_core.dll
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
$work = Join-Path $root ('_smoke-m2_2-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work -Force | Out-Null
$db = Join-Path $work 'sciark.db'
$env:SCIARK_DB_PATH = $db
$env:SCIARK_DATA_DIR = $work

if (-not ('SciArkCoreM22Smoke' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class SciArkCoreM22Smoke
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
    $status = [SciArkCoreM22Smoke]::sciark_core_invoke($json, [ref]$response)
    $body = if ($response -eq [IntPtr]::Zero) { $null } else { [Runtime.InteropServices.Marshal]::PtrToStringUTF8($response) }
    if ($response -ne [IntPtr]::Zero) { [SciArkCoreM22Smoke]::sciark_core_free($response) }
    [pscustomobject]@{ Status = $status; Body = $body; Json = if ($body) { $body | ConvertFrom-Json } else { $null } }
}

function Request([string]$method, $params = @{}) {
    $payload = [ordered]@{ id = 1; method = $method; params = $params }
    return ($payload | ConvertTo-Json -Compress -Depth 12)
}

function Property-Count($object) {
    return @($object.PSObject.Properties).Count
}

function New-Pdf([string]$name, [string]$marker) {
    $path = Join-Path $work $name
    $bytes = [Text.Encoding]::ASCII.GetBytes("%PDF-1.4`n% $marker`n1 0 obj`n<<>>`nendobj`ntrailer`n<<>>`n%%EOF`n")
    [IO.File]::WriteAllBytes($path, $bytes)
    return [pscustomobject]@{ Path = $path; Size = $bytes.Length }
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
    $version = [Runtime.InteropServices.Marshal]::PtrToStringUTF8([SciArkCoreM22Smoke]::sciark_core_version())
    Assert ($version -eq '0.6.0') 'sciark_core_version reports 0.6.0' $version

    $initial = Invoke-Core (Request 'core.version')
    Assert ($initial.Status -eq 0 -and $initial.Json.ok -eq $true) 'core.version succeeds' $initial.Body
    Assert ($initial.Json.result.version -eq '0.6.0' -and $initial.Json.result.contract -eq 1) 'core.version is 0.6.0/contract 1' $initial.Body

    $created = Invoke-Core (Request 'projects.create' @{ title = 'M2.2 smoke'; question = 'Do PDFs attach?' })
    $projectId = $created.Json.result.id
    Assert ($created.Status -eq 0 -and $projectId) 'project created' $created.Body

    $empty = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    Assert ($empty.Json.ok -eq $true -and $empty.Json.result.total -eq 0 -and @($empty.Json.result.papers).Count -eq 0) 'a new project has an empty paper list' $empty.Body

    $first = New-Pdf 'attention.pdf' 'first'
    $importBody = @{
        projectId  = $projectId
        sourcePath = $first.Path
        title      = 'Attention Is All You Need'
        authors    = @('Ada Lovelace', 'Grace Hopper')
        year       = 2017
        doi        = '10.5555/attention'
    }
    $imported = Invoke-Core (Request 'papers.importPdf' $importBody)
    $paperId = $imported.Json.result.paperId
    Assert ($imported.Status -eq 0 -and $imported.Json.ok -eq $true) 'papers.importPdf succeeds' $imported.Body
    Assert ((Property-Count $imported.Json.result) -eq 5) 'import result has five keys' $imported.Body
    Assert ($paperId -and $imported.Json.result.title -eq 'Attention Is All You Need') 'import returns the paper id and title' $imported.Body
    Assert ($imported.Json.result.hasPdf -eq $true -and $imported.Json.result.pdfSize -eq $first.Size) 'import reports its stored byte size' $imported.Body
    Assert ($imported.Json.result.duplicate -eq $false) 'first import is not a duplicate' $imported.Body
    Assert (Test-Path -LiteralPath $first.Path) 'the source PDF is left in place' $first.Path
    $attachments = @(Get-ChildItem -LiteralPath (Join-Path $work 'attachments') -Filter '*.pdf' -File)
    Assert ($attachments.Count -eq 1) 'one attachment was copied into dataDir/attachments' ($attachments.FullName -join ',')

    $listed = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    $paper = @($listed.Json.result.papers)[0]
    Assert ($listed.Json.ok -eq $true -and $listed.Json.result.total -eq 1) 'papers.list sees the imported paper' $listed.Body
    Assert ((Property-Count $paper) -eq 13) 'paper.list emits thirteen keys' $listed.Body
    Assert ($paper.hasPdf -eq $true -and $paper.pdfSize -eq $first.Size) 'list carries hasPdf/pdfSize' $listed.Body
    Assert ($paper.source -eq 'pdf' -and $paper.doi -eq '10.5555/attention') 'list maps PDF metadata' $listed.Body

    $pdf = Invoke-Core (Request 'papers.pdf' @{ projectId = $projectId; paperId = $paperId })
    Assert ($pdf.Json.ok -eq $true) 'papers.pdf succeeds' $pdf.Body
    Assert ((Property-Count $pdf.Json.result) -eq 3) 'papers.pdf returns three keys' $pdf.Body
    Assert ([IO.Path]::IsPathRooted($pdf.Json.result.path)) 'papers.pdf returns an absolute path' $pdf.Body
    Assert ((Test-Path -LiteralPath $pdf.Json.result.path) -and $pdf.Json.result.size -eq $first.Size) 'the returned path exists with the expected size' $pdf.Body
    Assert ($pdf.Json.result.fileName -eq [IO.Path]::GetFileName($pdf.Json.result.path)) 'fileName matches the stored basename' $pdf.Body

    $second = New-Pdf 'attention-copy.pdf' 'second-copy'
    $duplicate = Invoke-Core (Request 'papers.importPdf' @{
            projectId  = $projectId
            sourcePath = $second.Path
            title      = 'Ignored replacement title'
            authors    = @('Different Author')
            doi        = '10.5555/attention'
        })
    Assert ($duplicate.Json.ok -eq $true -and $duplicate.Json.result.duplicate -eq $true) 'a matching DOI is a duplicate' $duplicate.Body
    Assert ($duplicate.Json.result.paperId -eq $paperId -and $duplicate.Json.result.title -eq 'Attention Is All You Need') 'duplicate keeps the existing id and title' $duplicate.Body
    Assert ($duplicate.Json.result.pdfSize -eq $second.Size) 'duplicate replaces the attachment metadata' $duplicate.Body
    $afterDuplicate = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    Assert ($afterDuplicate.Json.result.total -eq 1 -and @($afterDuplicate.Json.result.papers)[0].pdfSize -eq $second.Size) 'duplicate does not add a row or keep the old size' $afterDuplicate.Body

    $third = New-Pdf 'title-copy.pdf' 'title-copy'
    $titleDuplicate = Invoke-Core (Request 'papers.importPdf' @{
            projectId  = $projectId
            sourcePath = $third.Path
            title      = 'Attention Is All You Need!'
        })
    Assert ($titleDuplicate.Json.ok -eq $true -and $titleDuplicate.Json.result.duplicate -eq $true) 'a normalized title match is a duplicate' $titleDuplicate.Body
    Assert ($titleDuplicate.Json.result.paperId -eq $paperId) 'title duplicate reuses the same paper' $titleDuplicate.Body

    $fallback = New-Pdf 'Fallback Paper.pdf' 'fallback'
    $blank = Invoke-Core (Request 'papers.importPdf' @{
            projectId  = $projectId
            sourcePath = $fallback.Path
        })
    Assert ($blank.Json.ok -eq $true -and $blank.Json.result.duplicate -eq $false) 'a distinct PDF creates a new paper' $blank.Body
    Assert ($blank.Json.result.title -eq 'Fallback Paper') 'a blank title falls back to the source stem' $blank.Body
    $listBoth = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    Assert ($listBoth.Json.result.total -eq 2) 'the second paper is listed' $listBoth.Body

    $textFile = Join-Path $work 'notes.txt'
    Set-Content -LiteralPath $textFile -Value 'not a pdf' -NoNewline
    $wrongType = Invoke-Core (Request 'papers.importPdf' @{ projectId = $projectId; sourcePath = $textFile })
    Assert ($wrongType.Json.ok -eq $false -and $wrongType.Json.error.code -eq 'invalid_params') 'a non-PDF source is invalid_params' $wrongType.Body

    $emptyFile = Join-Path $work 'empty.pdf'
    Set-Content -LiteralPath $emptyFile -Value '' -NoNewline
    $emptyPdf = Invoke-Core (Request 'papers.importPdf' @{ projectId = $projectId; sourcePath = $emptyFile })
    Assert ($emptyPdf.Json.ok -eq $false -and $emptyPdf.Json.error.code -eq 'invalid_params') 'an empty PDF is invalid_params' $emptyPdf.Body

    $attachmentsBefore = @(Get-ChildItem -LiteralPath (Join-Path $work 'attachments') -Filter '*.pdf' -File).Count
    $unknownProject = Invoke-Core (Request 'papers.importPdf' @{ projectId = 'missing-project'; sourcePath = $first.Path })
    Assert ($unknownProject.Json.ok -eq $false -and $unknownProject.Json.error.code -eq 'not_found') 'an unknown project is not_found' $unknownProject.Body
    $attachmentsAfter = @(Get-ChildItem -LiteralPath (Join-Path $work 'attachments') -Filter '*.pdf' -File).Count
    Assert ($attachmentsBefore -eq $attachmentsAfter) 'an unknown project stores no attachment' "$attachmentsBefore -> $attachmentsAfter"

    $unknownPaper = Invoke-Core (Request 'papers.pdf' @{ projectId = $projectId; paperId = 'missing-paper' })
    Assert ($unknownPaper.Json.ok -eq $false -and $unknownPaper.Json.error.code -eq 'not_found') 'an unknown paper is not_found' $unknownPaper.Body
    $blankId = Invoke-Core (Request 'papers.pdf' @{ projectId = $projectId; paperId = '' })
    Assert ($blankId.Json.ok -eq $false -and $blankId.Json.error.code -eq 'invalid_params') 'a blank paper id is invalid_params' $blankId.Body

    $currentPdf = Invoke-Core (Request 'papers.pdf' @{ projectId = $projectId; paperId = $paperId })
    $storedPath = $currentPdf.Json.result.path
    Remove-Item -LiteralPath $storedPath -Force
    $missingFile = Invoke-Core (Request 'papers.pdf' @{ projectId = $projectId; paperId = $paperId })
    Assert ($missingFile.Json.ok -eq $false -and $missingFile.Json.error.code -eq 'not_found') 'a missing attachment file is not_found' $missingFile.Body
    $stillListed = Invoke-Core (Request 'papers.list' @{ projectId = $projectId })
    Assert (@($stillListed.Json.result.papers | Where-Object { $_.id -eq $paperId })[0].hasPdf -eq $true) 'list reports stored metadata without probing the file' $stillListed.Body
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
Write-Host 'all M2.2 PDF ABI checks passed' -ForegroundColor Green
