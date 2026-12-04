# M6 evidence screenshot: the read-only "连接器与轨迹" workspace module.
#
# Seed the demo data directory first (creates the M6 demo project plus connector and run rows):
#   $env:SCIARK_PROBE_LIBRARY='1'; $env:SCIARK_PROBE_DEMO='1'
#   $env:SCIARK_DATA_DIR='.research\probe-data-m6'
#   platforms\windows\SciArk.NativeCore.Probe\bin\Debug\net9.0\SciArk.NativeCore.Probe.exe
#
# Then:
#   pwsh -File platforms\windows\artifacts\capture-m6.ps1

param(
    [string]$DataDir,
    [string]$OutDir
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class M6Shot
{
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

[M6Shot]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null

$repo = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $PSScriptRoot))
$exe = Join-Path $repo 'platforms\windows\SciArk.WinUI\bin\x64\Debug\net9.0-windows10.0.19041.0\win-x64\SciArk.WinUI.exe'
if (-not $DataDir) { $DataDir = Join-Path $repo '.research\probe-data-m6' }
if (-not $OutDir) { $OutDir = Join-Path $repo 'docs\screenshots\native' }
$project = 'M6 连接器与轨迹演示'
$preference = Join-Path $env:LOCALAPPDATA 'SciArk\native-data-dir.txt'

if (-not (Test-Path (Join-Path $DataDir 'projects'))) {
    throw "data dir has no projects: $DataDir (run the Probe in demo mode first)"
}

$previous = $null
if (Test-Path $preference) { $previous = Get-Content $preference -Raw }
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $preference) | Out-Null
[System.IO.File]::WriteAllText($preference, $DataDir)

$startInfo = [System.Diagnostics.ProcessStartInfo]::new($exe)
$startInfo.UseShellExecute = $false
$startInfo.WorkingDirectory = Split-Path -Parent $exe
$startInfo.RedirectStandardOutput = $true
$startInfo.RedirectStandardError = $true
$startInfo.EnvironmentVariables['SCIARK_DATA_DIR'] = $DataDir

$process = [System.Diagnostics.Process]::Start($startInfo)
$script:Window = $null

function Wait-Window([int]$TimeoutMs = 25000) {
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    while ((Get-Date) -lt $deadline) {
        $process.Refresh()
        if ($process.HasExited) {
            throw "app exited code=$($process.ExitCode) stderr=$($process.StandardError.ReadToEnd())"
        }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            try {
                $script:Window = [System.Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
                if ($null -ne $script:Window) { return }
            }
            catch { }
        }
        Start-Sleep -Milliseconds 300
    }
    throw 'no app window'
}

function Get-All {
    $script:Window.FindAll(
        [System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.Condition]::TrueCondition)
}

function Click-Name([string]$Text, [int]$TimeoutMs = 20000) {
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    do {
        $elements = Get-All
        $matches = @()
        for ($i = 0; $i -lt $elements.Count; $i++) {
            $name = $elements.Item($i).Current.Name
            if ($name -and $name -like "*$Text*") { $matches += $elements.Item($i) }
        }

        foreach ($match in ($matches | Sort-Object { $_.Current.Name.Length })) {
            $clickable = $match
            for ($depth = 0; $depth -lt 6 -and $null -ne $clickable; $depth++) {
                $invoke = $null
                try { $invoke = $clickable.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern) } catch { $invoke = $null }
                if ($null -ne $invoke) {
                    $invoke.Invoke()
                    Write-Output "CLICKED '$($match.Current.Name)'"
                    Start-Sleep -Milliseconds 1200
                    return
                }

                $select = $null
                try { $select = $clickable.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern) } catch { $select = $null }
                if ($null -ne $select) {
                    $select.Select()
                    Write-Output "SELECTED '$($match.Current.Name)'"
                    Start-Sleep -Milliseconds 1200
                    return
                }

                $clickable = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($clickable)
            }
        }

        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)

    throw "no element '$Text'"
}

function Save-Shot([string]$Path) {
    $process.Refresh()
    $hwnd = $process.MainWindowHandle
    $rect = New-Object M6Shot+RECT
    [M6Shot]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap $w, $h
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $hdc = $graphics.GetHdc()
    [M6Shot]::PrintWindow($hwnd, $hdc, 2) | Out-Null
    $graphics.ReleaseHdc($hdc)
    $graphics.Dispose()
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Path) | Out-Null
    $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Output "SAVED=$Path ${w}x${h}"
}

try {
    Wait-Window | Out-Null
    [M6Shot]::SetWindowPos($process.MainWindowHandle, [IntPtr]::Zero, 40, 30, 2400, 2050, 0x0040) | Out-Null
    Start-Sleep -Milliseconds 3500

    Click-Name $project
    Start-Sleep -Milliseconds 4000

    Click-Name '连接器与轨迹'
    Start-Sleep -Milliseconds 4000

    Save-Shot (Join-Path $OutDir 'winui-trace-m6.png')
}
finally {
    if ($null -eq $previous) {
        Remove-Item $preference -Force -ErrorAction SilentlyContinue
    }
    else {
        [System.IO.File]::WriteAllText($preference, $previous)
    }
    if (-not $process.HasExited) {
        $process.Kill()
        Start-Sleep -Milliseconds 500
    }
}
