param(
    [string] $Version
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = "x86_64-pc-windows-msvc"

if ([string]::IsNullOrWhiteSpace($Version)) {
    $versionLine = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $versionLine) {
        throw "Could not determine the package version from Cargo.toml."
    }
    $Version = $versionLine.Matches[0].Groups[1].Value
}

$dist = Join-Path $root "dist"
$stage = Join-Path $dist "Dayframe-$Version-x64"
$zip = Join-Path $dist "Dayframe-$Version-x64-portable.zip"
$executable = Join-Path $root "target\$target\release\dayframe.exe"

Write-Host "Building Dayframe $Version for $target..."
rustup target add $target
cargo build --target $target --release

if (-not (Test-Path $executable)) {
    throw "Release executable was not produced at $executable."
}

New-Item -ItemType Directory -Force $dist | Out-Null
if (Test-Path $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item -LiteralPath $executable -Destination (Join-Path $stage "Dayframe.exe")
foreach ($document in @("README.md", "DEVELOPMENT.md", "SECURITY.md", "CHANGELOG.md")) {
    $source = Join-Path $root $document
    if (Test-Path $source) {
        Copy-Item -LiteralPath $source -Destination $stage
    }
}
$qaChecklist = Join-Path $root "docs\qa-checklist.md"
if (Test-Path $qaChecklist) {
    Copy-Item -LiteralPath $qaChecklist -Destination $stage
}

if (Test-Path $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
Write-Host "Portable package created at $zip"

$iscc = Get-Command iscc -ErrorAction SilentlyContinue
if ($iscc) {
    $installer = Join-Path $root "installer\Dayframe.iss"
    & $iscc.Source "/DMyAppVersion=$Version" $installer
    if ($LASTEXITCODE -ne 0) {
        throw "Inno Setup failed with exit code $LASTEXITCODE."
    }
    Write-Host "Installer created in $dist"
}
else {
    Write-Warning "Inno Setup (iscc.exe) was not found. The portable package is still available."
}
