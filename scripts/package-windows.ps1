param(
    [string] $Version,
    [switch] $RequireInstaller
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$target = "x86_64-pc-windows-msvc"

$versionLine = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) {
    throw "Could not determine the package version from Cargo.toml."
}
$manifestVersion = $versionLine.Matches[0].Groups[1].Value
if ([string]::IsNullOrWhiteSpace($Version)) {
    $Version = $manifestVersion
}
if ($Version -cnotmatch '^\d+\.\d+\.\d+$' -or $Version -cne $manifestVersion) {
    throw "Release version $Version does not match the stable package version $manifestVersion."
}

$dist = Join-Path $root "dist"
$zip = Join-Path $dist "Dayframe-$Version-x64-portable.zip"
$setup = Join-Path $dist "Dayframe-$Version-x64-setup.exe"
$checksums = Join-Path $dist "Dayframe-$Version-SHA256SUMS.txt"
$executable = Join-Path $root "target\$target\release\dayframe.exe"

# The Chocolatey installer may not put ISCC on PATH until the next session.
$iscc = (Get-Command iscc.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (-not $iscc) {
    $iscc = foreach ($base in @($env:ProgramFiles, [Environment]::GetFolderPath("ProgramFilesX86"), "$env:LOCALAPPDATA\Programs")) {
        if ($base) {
            foreach ($major in 7, 6) {
                $candidate = Join-Path $base "Inno Setup $major\ISCC.exe"
                if (Test-Path -LiteralPath $candidate -PathType Leaf) { $candidate }
            }
        }
    }
    $iscc = $iscc | Select-Object -First 1
}
if ($RequireInstaller -and -not $iscc) {
    throw "Install Inno Setup to build the required Windows installer."
}

Write-Host "Building Dayframe $Version for $target..."
rustup target add $target
if ($LASTEXITCODE -ne 0) { throw "Failed to enable $target." }
cargo build --manifest-path (Join-Path $root "Cargo.toml") --target $target --release --locked
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $executable -PathType Leaf)) {
    throw "Release build failed. Refusing to package an old executable."
}

# Include only the files listed here, even when dist contains earlier releases.
New-Item -ItemType Directory -Force $dist | Out-Null
$files = [ordered]@{ "Dayframe.exe" = $executable }
foreach ($doc in @("README.md", "DEVELOPMENT.md", "SECURITY.md", "CHANGELOG.md", "docs/widgets.md",
                  "docs/qa-checklist.md", "docs/custom-widgets-plan.md", "docs/release-notes-$Version.md")) {
    $files[$doc] = Join-Path $root $doc
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$temporary = Join-Path $dist ("Dayframe-" + [guid]::NewGuid().ToString("N") + ".tmp")
$archive = [IO.Compression.ZipFile]::Open($temporary, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($entry in $files.GetEnumerator()) {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $entry.Value, $entry.Key)
    }
} finally {
    $archive.Dispose()
}
Move-Item -LiteralPath $temporary -Destination $zip -Force
Write-Host "Portable package created at $zip"

if ($iscc) {
    & $iscc "/DMyAppVersion=$Version" (Join-Path $root "installer\Dayframe.iss")
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $setup -PathType Leaf)) {
        throw "Inno Setup failed with exit code $LASTEXITCODE."
    }
    $lines = foreach ($path in @($setup, $zip)) {
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $([IO.Path]::GetFileName($path))"
    }
    Set-Content -LiteralPath $checksums -Value $lines -Encoding ascii
    Write-Host "Created $setup and $checksums"
} else {
    Write-Warning "Inno Setup was not found. Only the portable package was built."
}
