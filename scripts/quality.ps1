param(
    [string] $Target = "x86_64-pc-windows-msvc",
    [string] $Toolchain
)

$ErrorActionPreference = "Stop"

function Invoke-CargoChecked {
    param(
        [string[]] $Arguments
    )

    $commandArguments = @()
    if (-not [string]::IsNullOrWhiteSpace($Toolchain)) {
        $commandArguments += "+$Toolchain"
    }
    $commandArguments += $Arguments
    & cargo @commandArguments
    if ($LASTEXITCODE -ne 0) {
        throw "cargo command failed with exit code $LASTEXITCODE"
    }
}

Write-Host "Checking Rust formatting..."
Invoke-CargoChecked @("fmt", "--all", "--", "--check")

Write-Host "Running unit and integration tests..."
Invoke-CargoChecked @("test", "--locked", "--target", $Target, "--all-targets", "--all-features")

Write-Host "Running Clippy..."
Invoke-CargoChecked @("clippy", "--locked", "--target", $Target, "--all-targets", "--all-features", "--", "-D", "warnings")

Write-Host "Quality checks passed."
