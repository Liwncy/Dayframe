$ErrorActionPreference = "Stop"

try {
    $env:UPDATE_BASELINE = "1"
    cargo test --target x86_64-pc-windows-msvc --test render_baseline -- --nocapture
    Write-Host "Render baselines updated."
}
finally {
    Remove-Item Env:UPDATE_BASELINE -ErrorAction SilentlyContinue
}
