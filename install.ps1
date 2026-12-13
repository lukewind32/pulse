# Installs Pulse for the current user (no administrator rights needed).
#   .\install.ps1             build, install, start with Windows, and run
#   .\install.ps1 -Uninstall  stop and remove it
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'

$programs = Join-Path $env:LOCALAPPDATA 'Programs'
$dir      = Join-Path $programs 'Pulse'
$exe      = Join-Path $dir 'Pulse.exe'
$menu     = [Environment]::GetFolderPath('Programs')
$shortcut = Join-Path $menu 'Pulse.lnk'
$run      = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$autostart = { param($name) $null -ne (Get-ItemProperty $run -Name $name -ErrorAction SilentlyContinue) }

Get-Process Pulse -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 800

if ($Uninstall) {
    Remove-ItemProperty $run -Name Pulse -ErrorAction SilentlyContinue
    if (Test-Path $shortcut) { Remove-Item $shortcut }
    if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
    Write-Host 'Pulse removed. Your settings remain in %APPDATA%\Pulse.'
    return
}

cargo build --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }

$firstInstall = -not (Test-Path $exe)

New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'target\release\pulse.exe') $exe -Force
& (Join-Path $PSScriptRoot 'get-whisper.ps1')
# The natural voice is optional: without it Pulse uses the Windows voice.
try { & (Join-Path $PSScriptRoot 'get-voice.ps1') } catch { Write-Warning "Natural voice not installed: $_" }

$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.Arguments = '--settings'
$link.Save()

# On an update, leave "Start with Windows" however you last set it.
if ($firstInstall) { Set-ItemProperty $run -Name Pulse -Value "`"$exe`"" }

Start-Process $exe
Write-Host "Installed to $dir. Look for the Pulse icon near the taskbar clock."
