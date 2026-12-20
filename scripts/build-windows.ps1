param(
    [ValidateSet("debug", "release")]
    [string] $Profile = "release"
)

$ErrorActionPreference = "Stop"
$target = "x86_64-pc-windows-msvc"

rustup target add $target

if ($Profile -eq "release") {
    cargo build --target $target --release
} else {
    cargo build --target $target
}
