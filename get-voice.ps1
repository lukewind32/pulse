# Downloads the Kokoro natural voice and the sherpa-onnx engine that runs it into Pulse's program folder.
# Both are pinned to one version and checked against their published SHA-256 before use.
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Pulse\kokoro'

if (Test-Path (Join-Path $dir 'ready')) { return }
if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
New-Item -ItemType Directory -Force $dir | Out-Null

function Get-Unpacked($url, $sha256, $into) {
    $archive = Join-Path $dir 'download.tar.bz2'
    Write-Host "Downloading $(Split-Path $url -Leaf)..."
    curl.exe --fail --location --silent --show-error --user-agent pulse-setup --output $archive $url
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $url" }
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $sha256) {
        Remove-Item $archive
        throw "Checksum mismatch, file discarded: $url"
    }
    New-Item -ItemType Directory -Force $into | Out-Null
    & "$env:SystemRoot\System32\tar.exe" -xf $archive -C $into --strip-components 1
    if ($LASTEXITCODE -ne 0) { throw "Could not unpack $url" }
    Remove-Item $archive
}

$releases = 'https://github.com/k2-fsa/sherpa-onnx/releases/download'
Get-Unpacked "$releases/v1.13.8/sherpa-onnx-v1.13.8-win-x64-shared-MD-Release.tar.bz2" `
    '3e971a04b2e0ba4dfa53d381a006367ce8c9f5f09b4ae00043e9845c2baded22' (Join-Path $dir 'engine')
Get-Unpacked "$releases/tts-models/kokoro-en-v0_19.tar.bz2" `
    '912804855a04745fa77a30be545b3f9a5d15c4d66db00b88cbcd4921df605ac7' (Join-Path $dir 'model')
New-Item -ItemType File (Join-Path $dir 'ready') | Out-Null
