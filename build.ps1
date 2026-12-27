$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo test --locked
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Build failed' }
    $out = 'dist/DesktopFullOfStars'
    New-Item -ItemType Directory -Force "$out/wallpapers" | Out-Null
    Copy-Item 'target/release/desktop-full-of-stars.exe' "$out/DesktopFullOfStars.exe"
    Copy-Item 'wallpapers/*.png' "$out/wallpapers"
    Copy-Item README.md,Desktop-integration.md $out
    Compress-Archive -Path $out -DestinationPath 'dist/DesktopFullOfStars-win64.zip' -Force
} finally {
    Pop-Location
}
