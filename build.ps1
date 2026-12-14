$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe" }
if (-not (Test-Path $cargo)) {
    Write-Host "No se encontró cargo. Instala Rust desde https://rustup.rs y abre una terminal nueva." -ForegroundColor Red
    exit 1
}
& $cargo build --release --manifest-path "$PSScriptRoot\Cargo.toml"
if ($LASTEXITCODE -eq 0) {
    Copy-Item "$PSScriptRoot\target\release\IslaMusica.exe" "$PSScriptRoot\IslaMusica.exe" -Force
    Write-Host "Listo: $PSScriptRoot\IslaMusica.exe"
}
