# Compila la versión final y deja en «dist» lo que se cuelga en la release: instalador, manual y sumas SHA-256.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
# Que no queden dentro del .exe las rutas del PC donde se compila
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$PSScriptRoot=.") -join [char]0x1f
$salida = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
cargo build --release
if ($LASTEXITCODE) { throw 'No compila' }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item "$salida\release\rustydows.exe" dist\Rustydows-Setup.exe -Force
Copy-Item docs\Rustydows-Manual.pdf dist -Force
$sumas = foreach ($f in 'Rustydows-Setup.exe', 'Rustydows-Manual.pdf') { "$((Get-FileHash "dist\$f" -Algorithm SHA256).Hash.ToLower())  $f" }
[IO.File]::WriteAllText("$PSScriptRoot\dist\SHA256SUMS.txt", ($sumas -join "`n") + "`n")
$sumas
