# Capture USB traffic of the keyboard while you do ONE action in the vendor app.
# Run in PowerShell as Administrator (USBPcap needs it):
#   & "E:\Workspace\Noir keyboard\tools\capture.ps1" static-red
# Read-only: USBPcap only listens. Do not type while capturing (key presses are recorded too).
param(
    [Parameter(Mandatory)][string]$Name,
    [string]$Hub = '\\.\USBPcap1',  # hub with the keyboard (USBPcapCMD --extcap-interface ... --extcap-config)
    [string]$Device = '1'           # "[1] USB Composite Device" = IF98 Pro on 2026-12-03; changes after replug
)
$ErrorActionPreference = 'Stop'
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw 'Run this in PowerShell opened as Administrator.' }

$dir = Join-Path $PSScriptRoot '..\captures'
New-Item -ItemType Directory -Force $dir | Out-Null
$out = Join-Path $dir ("{0}-{1}.pcap" -f (Get-Date -Format 'yyyyMMdd-HHmmss'), $Name)

$p = Start-Process -FilePath 'C:\Program Files\USBPcap\USBPcapCMD.exe' -PassThru -WindowStyle Hidden `
    -ArgumentList '-d', $Hub, '--devices', $Device, '--inject-descriptors', '-o', "`"$out`""
Start-Sleep -Milliseconds 800
if ($p.HasExited) { throw "USBPcapCMD exited early (code $($p.ExitCode))." }
Write-Host "Capturing to $out"
Write-Host "Do the action '$Name' in the vendor app now, wait 2 s, then press Enter here."
Read-Host | Out-Null
Stop-Process -Id $p.Id
Start-Sleep -Milliseconds 300
Write-Host ("Saved {0} ({1} bytes)" -f $out, (Get-Item $out).Length)
