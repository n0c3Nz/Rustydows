# Pone en este PC lo que haya dejado empaqueta.ps1 en dist. Cierra la barra que esté en uso, la cambia y la vuelve a abrir.
# Antes guarda una copia de los ajustes. Solo con el permiso de quien use el PC, y nunca con un juego o una llamada en marcha.
$ErrorActionPreference = 'Stop'
$nuevo = Resolve-Path "$PSScriptRoot\..\dist\Rustydows-Setup.exe"
$puesto = "$env:LOCALAPPDATA\Programs\Rustydows\rustydows.exe"
$casa = "$env:USERPROFILE\Rustydows"
if (Test-Path $casa) {
    $copia = New-Item -ItemType Directory -Force "$casa\copias\antes-de-instalar-$(Get-Date -Format yyyyMMdd-HHmmss)"
    Get-ChildItem $casa -File | Copy-Item -Destination $copia
}
$p = Start-Process $nuevo '--instalar', '--silencio' -PassThru; $null = $p.Handle
if (!$p.WaitForExit(45000)) { throw 'El instalador sigue abierto' }
if ($p.ExitCode) { throw "El instalador ha salido con $($p.ExitCode): mira $casa\errores.txt" }
"Igual que el paquete: $((Get-FileHash $puesto).Hash -eq (Get-FileHash $nuevo).Hash). Versión $((Get-Item $puesto).VersionInfo.FileVersion)"
