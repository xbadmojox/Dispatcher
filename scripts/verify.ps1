$ErrorActionPreference = 'Stop'
function Invoke-ProjectCargo {
    & "$PSScriptRoot\cargo.ps1" @args
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
Invoke-ProjectCargo fmt --all '--' --check
Invoke-ProjectCargo clippy --locked --all-targets --all-features '--' -D warnings
Invoke-ProjectCargo test --locked
Invoke-ProjectCargo build --locked --release
