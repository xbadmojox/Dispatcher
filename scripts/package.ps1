[CmdletBinding()]
param(
    [ValidateSet('Local','Client','Installer','Bundle')]
    [string]$Stage = 'Local',
    [string]$Version
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\release-checks.ps1"
$root = Split-Path $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$artifacts = Join-Path $root 'target'
$folder = Join-Path $artifacts "$target\release"
$client = Join-Path $folder 'dispecher.exe'
$installer = Join-Path $folder 'dispatcher-setup.exe'
$signing = Join-Path $artifacts 'signpath'

if ($Stage -ne 'Local' -and $Version -notmatch '^\d+\.\d+\.\d+$') {
    throw 'Expected a release version in X.Y.Z format.'
}
if ($Stage -in 'Installer','Bundle') {
    # Never substitute the unsigned Cargo output for an approved artifact.
    $client = Join-Path $signing 'app\dispecher.exe'
    Assert-SignedFile -Path $client -Version $Version
}
if ($Stage -eq 'Bundle') {
    $installer = Join-Path $signing 'setup\Dispatcher-Setup.exe'
    Assert-SignedFile -Path $installer -Version $Version
}

$flags = $env:CARGO_ENCODED_RUSTFLAGS
$payload = $env:DISPECHER_PAYLOAD
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$root=.", "--remap-path-prefix=$HOME=~") -join [char]31
    if ($Stage -in 'Local','Client') {
        & "$PSScriptRoot\cargo.ps1" build --release --locked --target $target --target-dir $artifacts
        if ($LASTEXITCODE -ne 0) { throw 'Application build failed.' }
    }
    $appVersion = (Get-Item -LiteralPath $client).VersionInfo.ProductVersion
    if (!$appVersion -or ($Version -and $appVersion -cne $Version)) {
        throw 'Application version differs from the tag.'
    }
    if ($Stage -eq 'Client') { return }
    if ($Stage -ne 'Bundle') {
        $env:DISPECHER_PAYLOAD = $client
        & "$PSScriptRoot\cargo.ps1" build --manifest-path "$root\setup\Cargo.toml" --release --locked --target $target --target-dir $artifacts
        if ($LASTEXITCODE -ne 0) { throw 'Installer build failed.' }
    }
    if ($appVersion -cne (Get-Item -LiteralPath $installer).VersionInfo.ProductVersion) {
        throw 'Setup and Dispatcher versions must match.'
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags
    $env:DISPECHER_PAYLOAD = $payload
}

if ($Stage -ne 'Local') {
    Assert-EmbeddedClient -Installer $installer -Client $client
    if ($Stage -eq 'Installer') {
        $null = New-Item -ItemType Directory -Force -Path $signing
        Copy-Item -LiteralPath $installer -Destination "$signing\Dispatcher-Setup.exe" -Force
        return
    }
}
$dist = if ($Stage -eq 'Local') { Join-Path $artifacts 'dist' } else { Join-Path $signing 'dist' }
$null = New-Item -ItemType Directory -Force -Path $dist
$zip = Join-Path $dist 'Dispatcher-windows-x64.zip'
Compress-Archive -LiteralPath $client,"$root\localization.json" -DestinationPath $zip -Force
$output = Join-Path $dist 'Dispatcher-Setup.exe'
Copy-Item -LiteralPath $installer -Destination $output -Force
$hashes = Get-FileHash -LiteralPath $zip,$output -Algorithm SHA256
$hashes | ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)" } |
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
$hashes
