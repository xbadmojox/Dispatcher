# Run after scripts/package.ps1 on Windows with PowerShell 7.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root 'target\dist'
$client = Join-Path $root 'target\x86_64-pc-windows-msvc\release\dispecher.exe'
$installer = Join-Path $dist 'Dispatcher-Setup.exe'
$zip = Join-Path $dist 'Dispatcher-windows-x64.zip'
$version = (Get-Item -LiteralPath $client).VersionInfo.ProductVersion
foreach ($file in $client,$installer) {
    $metadata = (Get-Item -LiteralPath $file).VersionInfo
    if ($metadata.ProductName -cne 'Dispatcher' -or $metadata.ProductVersion -cne $version) {
        throw "Unexpected SignPath metadata for $file"
    }
}

if ((Get-Item -LiteralPath $client).VersionInfo.FileDescription -cne 'Dispatcher') {
    throw 'Unexpected application name in Windows file properties'
}
$help = & $installer | Out-String
if ($help -cnotmatch '(?m)^Dispatcher-Setup\.exe +install +.*\bDispatcher\b' -or $help -cmatch '\bDispecher\b') {
    throw 'Unexpected name in setup instructions'
}

$lines = Get-Content -LiteralPath "$dist\SHA256SUMS.txt"
if ($lines.Count -ne 2) { throw 'Expected two checksums' }
foreach ($file in $installer,$zip) {
    $line = (Get-FileHash -LiteralPath $file).Hash.ToLowerInvariant() + '  ' + (Split-Path $file -Leaf)
    if ($line -cnotin $lines) { throw "Invalid checksum for $file" }
}

$work = Join-Path $root "target\check-release-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $work
try {
    Expand-Archive -LiteralPath $zip -DestinationPath $work
    $app = Join-Path $work 'dispecher.exe'
    if ((Get-FileHash $app).Hash -ne (Get-FileHash $client).Hash -or
        (Get-FileHash "$work\localization.json").Hash -ne (Get-FileHash "$root\localization.json").Hash) {
        throw 'Portable package differs from the release build'
    }
    . "$root\scripts\release-checks.ps1"
    Assert-EmbeddedClient -Installer $installer -Client $app
    function Expect-Rejection([scriptblock]$Test, [string]$Reason) {
        try { & $Test } catch {
            if ($_.Exception.Message.Contains($Reason)) { return }
            throw
        }
        throw "Expected a rejection for $Reason"
    }
    foreach ($file in $app,$installer) {
        Expect-Rejection { Assert-SignedFile -Path $file -Version $version } 'signature'
    }
    Expect-Rejection { Assert-SignedFile -Path $app -Version "$version.999" } 'version'
    $bytes = [IO.File]::ReadAllBytes($app)
    $bytes[0] = $bytes[0] -bxor 1
    [IO.File]::WriteAllBytes($app,$bytes)
    Expect-Rejection { Assert-EmbeddedClient -Installer $installer -Client $app } 'embedded'
    'Package and signing checks passed.'
} finally {
    foreach ($name in 'dispecher.exe','localization.json') {
        $path = Join-Path $work $name
        if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
    }
    [IO.Directory]::Delete($work)
}
