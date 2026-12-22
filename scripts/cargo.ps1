$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$localCargo = Join-Path $root '.tools\cargo'
$original = @($env:CARGO_HOME, $env:RUSTUP_HOME, $env:PATH)
Push-Location $root
try {
    if (Test-Path "$localCargo\bin\cargo.exe") {
        $env:CARGO_HOME = $localCargo
        $env:RUSTUP_HOME = Join-Path $root '.tools\rustup'
        $env:PATH = "$localCargo\bin;$env:PATH"
    }
    & cargo.exe @args
    $code = $LASTEXITCODE
} finally {
    $env:CARGO_HOME, $env:RUSTUP_HOME, $env:PATH = $original
    Pop-Location
}
exit $code
