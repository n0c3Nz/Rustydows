# Pasa las pruebas y dice quién contestaría a cada frase: la barra, Laya o Claude. No habla con Claude ni toca nada.
#
#   .\herramientas\cobertura.ps1            las de pruebas\frases.txt
#   .\herramientas\cobertura.ps1 -Todas     también las 834 en las que no hay que hacer nada y las 598 órdenes sencillas (varios minutos)
#
# Los resultados quedan en target\cobertura. Las frases que acaban en Claude sin motivo se arreglan en src\llano.rs.
param([string]$Laya = "$env:USERPROFILE\Rustydows\laya", [switch]$Todas)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
cargo test
if ($LASTEXITCODE) { throw 'Fallan las pruebas' }
$salida = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe = (Get-ChildItem "$salida\debug\deps\rustydows-*.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
$fuera = New-Item -ItemType Directory -Force "$salida\cobertura"
if (Test-Path "$Laya\laya.onnx") { $env:RUSTY_LAYA = $Laya } else { Remove-Item Env:RUSTY_LAYA -ErrorAction SilentlyContinue; 'Sin el modelo de Laya: solo se mide la barra' }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
foreach ($f in @('frases') + $(if ($Todas) { 'frases-nada', 'frases-orden' })) {
    $env:RUSTY_FRASES = (Resolve-Path "pruebas\$f.txt").Path
    # Cada nombre de app sale con toda su ficha: se deja solo el nombre
    $r = & $exe cobertura --ignored --nocapture | Where-Object { $_ -match '^#|→|^de |panicked' } | ForEach-Object { $_ -replace 'Quien \{ name: ("[^"]*")[^}]*\}', '$1' }
    [IO.File]::WriteAllLines("$fuera\$f.txt", [string[]]$r)
    if ($f -eq 'frases') { $r }
    "$f`: $($r | Select-Object -Last 1)"
}
Remove-Item Env:RUSTY_FRASES
