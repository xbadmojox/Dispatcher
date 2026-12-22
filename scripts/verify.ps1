param([switch]$Headless)

$ErrorActionPreference = 'Stop'
function Invoke-ProjectCargo {
    & "$PSScriptRoot\cargo.ps1" @args
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
Invoke-ProjectCargo fmt --all '--' --check
Invoke-ProjectCargo clippy --locked --all-targets --all-features '--' -D warnings
if ($Headless) {
    # Hosted runners lack an interactive shell. The EXE resource test still runs.
    Invoke-ProjectCargo test --locked '--' --skip windows::tests::windows_shell_shows_three_ascending_mint_bars
} else {
    Invoke-ProjectCargo test --locked
}
Invoke-ProjectCargo build --locked --release

$root = Split-Path $PSScriptRoot
$manifest = Join-Path $root 'setup\Cargo.toml'
$target = Join-Path $root 'target'
$payload = $env:DISPECHER_PAYLOAD
try {
    $env:DISPECHER_PAYLOAD = (Get-Item -LiteralPath "$target\release\dispecher.exe").FullName
    Invoke-ProjectCargo fmt --manifest-path $manifest '--' --check
    Invoke-ProjectCargo clippy --locked --manifest-path $manifest --target-dir $target --all-targets '--' -D warnings
    Invoke-ProjectCargo test --locked --manifest-path $manifest --target-dir $target
} finally {
    $env:DISPECHER_PAYLOAD = $payload
}
