$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$artifacts = Join-Path $root 'target'
$folder = Join-Path $artifacts "$target\release"
$flags = $env:CARGO_ENCODED_RUSTFLAGS
$payload = $env:DISPECHER_PAYLOAD
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$root=.", "--remap-path-prefix=$HOME=~") -join [char]31
    & "$PSScriptRoot\cargo.ps1" build --release --locked --target $target --target-dir $artifacts
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $env:DISPECHER_PAYLOAD = Join-Path $folder 'dispecher.exe'
    & "$PSScriptRoot\cargo.ps1" build --manifest-path "$root\setup\Cargo.toml" --release --locked --target $target --target-dir $artifacts
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $appVersion = (Get-Item -LiteralPath $env:DISPECHER_PAYLOAD).VersionInfo.ProductVersion
    if (!$appVersion -or $appVersion -ne (Get-Item -LiteralPath "$folder\dispatcher-setup.exe").VersionInfo.ProductVersion) {
        throw 'Setup and Dispecher versions must match.'
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags
    $env:DISPECHER_PAYLOAD = $payload
}

$dist = New-Item -ItemType Directory -Force -Path (Join-Path $artifacts 'dist')
$zip = Join-Path $dist.FullName 'Dispatcher-windows-x64.zip'
Compress-Archive -LiteralPath "$folder\dispecher.exe","$root\localization.json" -DestinationPath $zip -Force
$installer = Join-Path $dist.FullName 'Dispatcher-Setup.exe'
Copy-Item -LiteralPath "$folder\dispatcher-setup.exe" -Destination $installer -Force
$hashes = Get-FileHash -LiteralPath $zip,$installer -Algorithm SHA256
$hashes | ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)" } |
    Set-Content -LiteralPath (Join-Path $dist.FullName 'SHA256SUMS.txt') -Encoding ascii
$hashes
