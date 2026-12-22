$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$artifacts = Join-Path $root 'target'
$folder = Join-Path $artifacts "$target\release"
$flags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$root=.", "--remap-path-prefix=$HOME=~") -join [char]31
    & "$PSScriptRoot\cargo.ps1" build --release --locked --target $target --target-dir $artifacts
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags
}

$dist = New-Item -ItemType Directory -Force -Path (Join-Path $artifacts 'dist')
$zip = Join-Path $dist.FullName 'Dispatcher-windows-x64.zip'
Compress-Archive -LiteralPath "$folder\dispecher.exe","$root\localization.json" -DestinationPath $zip -Force
Get-FileHash -LiteralPath $zip -Algorithm SHA256
