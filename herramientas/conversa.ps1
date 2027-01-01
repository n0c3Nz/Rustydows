# Habla con una barra de prueba sin micro y mira quién hace cada cosa y cuánto tarda.
#
#   cargo build
#   .\herramientas\conversa.ps1 "|1600 Pon |380 esto |300 en |60 pantalla |450 completa."
#
# Cada palabra tarda 280 ms en llegar; «|450» es una pausa de 450 ms antes de la siguiente. Empieza con «|1600»
# y prueba siempre con pausas de 300 a 500 ms entre palabras: así habla la gente. Varias frases se separan con «;».
#
# Es una barra aparte, en la segunda pantalla si la hay, con sus propios ajustes y dos ventanas de mentira
# (Cuaderno y Pizarra). Va en seco: no toca las ventanas, la música ni el volumen de nadie. Usa tu Claude Code,
# así que gasta de tu plan.
param(
    [Parameter(Mandatory)][string]$Frase,
    [int]$Segundos = 14,
    [string]$Modelo = 'claude-haiku-5-5',
    # Carpeta con laya.onnx y laya.bin. Sin ella, la prueba va sin Laya
    [string]$Laya = "$env:USERPROFILE\Rustydows\laya",
    # Una carpeta en la que Claude Code ya confíe. La de la barra vale si ya le has hablado con Claude activado
    [string]$Confia = "$env:USERPROFILE\Rustydows\claude",
    [string]$Barra = "$PSScriptRoot\..\target\debug\rustydows.exe",
    [string]$Trabajo = "$env:TEMP\rustydows-conversa",
    # Guarda fotos de la barra de prueba en $Trabajo\fotos
    [switch]$Fotos,
    # Enseña todo el registro y no solo lo importante
    [switch]$Todo
)
$ErrorActionPreference = 'Stop'
if (!(Test-Path $Barra)) { throw "No está $Barra. Compila antes con cargo build" }
$ajustes = Join-Path $Trabajo 'Rustydows'
New-Item -ItemType Directory -Force $ajustes | Out-Null
$Trabajo = (Resolve-Path $Trabajo).Path

# El simulador se compila con el compilador de C# que trae Windows
$exe = Join-Path $Trabajo 'conversa.exe'
if (!(Test-Path $exe) -or (Get-Item $exe).LastWriteTime -lt (Get-Item "$PSScriptRoot\conversa.cs").LastWriteTime) {
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /utf8output /target:exe /out:$exe /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PSScriptRoot\conversa.cs"
    if ($LASTEXITCODE) { throw 'No compila conversa.cs' }
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /utf8output /target:winexe "/out:$Trabajo\Cuaderno.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PSScriptRoot\conversa.cs"
    Copy-Item "$Trabajo\Cuaderno.exe" "$Trabajo\Pizarra.exe" -Force
}
# Una copia, para poder volver a compilar mientras corre
Copy-Item $Barra "$Trabajo\barra.exe" -Force
$hayLaya = Test-Path "$Laya\laya.onnx"
if ($hayLaya -and !(Test-Path "$ajustes\laya")) { New-Item -ItemType Junction -Path "$ajustes\laya" -Target $Laya | Out-Null }

$json = @{ all_monitors = $true; pins = @(); only_ours = $false; win_key = $false; win_panels = $false; voice = $true; clips = $false; modos = @()
    ia = $true; ia_libre = $true; ia_turbo = $true; ia_yolo = $true; ia_vivo = 2; ia_modelo = $Modelo; ia_laya = $hayLaya } | ConvertTo-Json -Compress
[IO.File]::WriteAllText("$ajustes\ajustes.json", $json)
[IO.File]::WriteAllText("$ajustes\oido.txt", '')
Remove-Item "$ajustes\errores.txt" -ErrorAction SilentlyContinue

[Console]::OutputEncoding = [Text.Encoding]::UTF8
$sola = Join-Path $Confia "prueba-$(Split-Path $Trabajo -Leaf)"
$sale = & $exe "$Trabajo\barra.exe" $Trabajo $Confia $Segundos $Frase $(if ($Fotos) { 'si' } else { 'no' })
if ($Todo) { $sale } else { $sale | Where-Object { $_ -match 'laya|SECO|contesta|foco|hace a|ya hecho|claude pide|VENTANAS|panicked' -and $_ -notmatch 'laya [0-9.]+: (nada|falta)' } }
# Claude Code tarda un momento en soltarla
foreach ($k in 1..10) { if (-not (Test-Path $sola)) { break }; Remove-Item $sola -Recurse -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 }
