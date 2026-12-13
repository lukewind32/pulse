# Downloads the Whisper speech-to-text engine and English model into Pulse's program folder.
# Both are pinned to one version and checked against their published SHA-256 before use.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Pulse\whisper'

function Get-Verified($url, $path, $sha256) {
    Write-Host "Downloading $(Split-Path $path -Leaf)..."
    curl.exe --fail --location --silent --show-error --user-agent pulse-setup --output $path $url
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $url" }
    if ((Get-FileHash $path -Algorithm SHA256).Hash -ne $sha256) {
        Remove-Item $path
        throw "Checksum mismatch, file discarded: $url"
    }
}

if (Test-Path (Join-Path $dir 'ready')) { return }
if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
New-Item -ItemType Directory -Force $dir | Out-Null

$zip = Join-Path $dir 'engine.zip'
Get-Verified 'https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip' $zip `
    'ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b'
Expand-Archive $zip (Join-Path $dir 'engine')
Remove-Item $zip

Get-Verified 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin' (Join-Path $dir 'ggml-small.en.bin') `
    'c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d'
New-Item -ItemType File (Join-Path $dir 'ready') | Out-Null
