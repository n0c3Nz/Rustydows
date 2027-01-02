# Rustydows: guía para agentes de IA

Rustydows es una barra de tareas para Windows 11 escrita en Rust. Sustituye a la de Windows mientras está abierta. Este archivo explica cómo instalarla para una persona y cómo trabajar en el código. **Si vas a seguir con el proyecto, lee antes [docs/CONTEXTO.md](docs/CONTEXTO.md)**: en qué punto está, qué se ha decidido y qué queda. Cómo funciona Windows + J, con su diagrama, está en [docs/VOZ.md](docs/VOZ.md).

*English: this file tells an AI agent how to install Rustydows on Windows 11 (x64) and how to work on the code. The app's interface is in Spanish.*

## Instalarla para alguien

### Antes de empezar

- Comprueba que es Windows 11 x64: `[Environment]::OSVersion.Version.Build` debe ser 22000 o más, y `$env:PROCESSOR_ARCHITECTURE` debe ser `AMD64`.
- Pide permiso a la persona para descargar y ejecutar el instalador. Cuéntale que ocultará la barra de Windows mientras esté abierta y que el programa no está firmado.
- Pregúntale si quiere que se abra al iniciar Windows.
- No desactives SmartScreen, el antivirus ni ninguna otra protección. Si bloquean el archivo, párate y cuéntaselo.
- No hacen falta permisos de administrador. No los pidas.

### Descargar y comprobar

```powershell
$d = Join-Path $env:USERPROFILE 'Downloads'
$u = 'https://github.com/n0c3Nz/Rustydows/releases/latest/download'
Invoke-WebRequest "$u/Rustydows-Setup.exe" -OutFile "$d\Rustydows-Setup.exe" -UseBasicParsing
Invoke-WebRequest "$u/SHA256SUMS.txt" -OutFile "$d\SHA256SUMS.txt" -UseBasicParsing
$real = (Get-FileHash "$d\Rustydows-Setup.exe" -Algorithm SHA256).Hash
$bien = ((Get-Content "$d\SHA256SUMS.txt") -match 'Rustydows-Setup\.exe$') -split '\s+' | Select-Object -First 1
if ($real -ne $bien) { throw 'La suma no coincide: no lo ejecutes' }
```

### Instalar

```powershell
# Añade '--sin-inicio' si no quiere que se abra al iniciar Windows
$p = Start-Process "$d\Rustydows-Setup.exe" -ArgumentList '--instalar', '--silencio' -PassThru
$null = $p.Handle
$p.WaitForExit()
$p.ExitCode   # 0: bien. 1: mira %USERPROFILE%\Rustydows\errores.txt
```

No uses `Start-Process -Wait`: puede quedarse esperando a que se cierre la barra. Si la persona prefiere verlo, abre el instalador sin argumentos y que pulse «Instalar».

### Comprobar que ha ido bien

```powershell
Test-Path "$env:LOCALAPPDATA\Programs\Rustydows\rustydows.exe"
Get-Process rustydows   # lo normal son 2 procesos, o 3 con un fondo animado
```

Si tu terminal corre dentro de una app de la Tienda, puede que no vea esa carpeta o ese registro aunque estén bien. En ese caso basta con el código de salida 0 y el proceso abierto.

Al terminar, dile que pulse **Windows + H** para ver los atajos y dónde está el [manual](docs/Rustydows-Manual.pdf).

### Órdenes

| Orden | Qué hace |
|---|---|
| `Rustydows-Setup.exe` | Abre la ventana de instalar o actualizar |
| `--instalar --silencio` | Instala o actualiza sin ventana y abre la barra |
| `--sin-inicio` | Al instalar: que no se abra al iniciar Windows |
| `--sin-abrir` | Al instalar: que no abra la barra al terminar |
| `rustydows.exe --desinstalar --silencio` | La quita. Conserva los ajustes |
| `rustydows.exe --cerrar` | La cierra y vuelve la barra de Windows |
| `rustydows.exe --restaurar` | Devuelve la barra de Windows si se quedó oculta |
| `rustydows.exe --junto` | La abre sin ocultar la barra de Windows |

Al actualizar se respeta si se abría o no al iniciar Windows. Desde la 1.1.0 la barra avisa sola de las versiones nuevas (Ajustes > Actualizaciones) y, antes de instalarlas, deja una copia de los ajustes en `%USERPROFILE%\Rustydows\copias`.

### Dónde deja cosas

| Qué | Dónde |
|---|---|
| Programa | `%LOCALAPPDATA%\Programs\Rustydows` |
| Ajustes, notas y tareas | `%USERPROFILE%\Rustydows` |
| Menú Inicio | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Rustydows.lnk` |
| Abrir al iniciar | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valor `Rustydows` |
| Aplicaciones instaladas | `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Rustydows` |

La carpeta de ajustes es de la persona: no la borres sin preguntar.

## Trabajar en el código

- Rust estable con MSVC. `cargo test` pasa las pruebas, `cargo run -- --junto` la abre al lado de la de Windows, `.\empaqueta.ps1` prepara la release en `dist`.
- Para probar sin tocar los ajustes de nadie, cambia `USERPROFILE` a una carpeta vacía antes de abrirla.
- `cargo run -- --shot carpeta` dibuja todos los paneles con datos inventados, sin abrir ventanas. Úsalo para revisar cambios de aspecto.
- El aviso de versión nueva lee la última release: su etiqueta tiene que ser `vX.Y.Z` y llevar `Rustydows-Setup.exe` y `SHA256SUMS.txt`. Las líneas del texto que empiezan por `- ` salen como novedades (caben seis, cortas). Para probarlo sin publicar, una compilación de desarrollo mira en la dirección de `RUSTY_ACTUALIZA`.
- No la abras sin `--junto` ni ejecutes el instalador en el PC de alguien sin avisar: le cambia la barra.

| Archivo | Qué hay |
|---|---|
| `src/main.rs` | Arranque, órdenes y procesos de ventana |
| `src/app.rs` | La aplicación: ratón, teclado, acciones |
| `src/ui.rs`, `src/panels.rs`, `src/centro.rs`, `src/menu.rs` | Dibujo de la barra, los paneles, el buscador y los menús |
| `src/gfx.rs` | Direct2D, DirectWrite y DirectComposition |
| `src/state.rs` | Ajustes y estado |
| `src/shell.rs`, `src/taskbar.rs`, `src/tray.rs`, `src/hook.rs` | Ventanas, barra de Windows, iconos en segundo plano y teclas |
| `src/zones.rs`, `src/modos.rs`, `src/frases.rs`, `src/busca.rs`, `src/ordenes.rs` | Plantillas, modos, fechas en español, archivos y órdenes |
| `src/walls.rs`, `src/fondos.hlsl` | Fondos animados, en un proceso aparte |
| `src/instala.rs` | Instalar y desinstalar |
| `src/llano.rs` | Lo mismo dicho de forma natural (ventanas, ajustes de Windows, sonido) y los atajos preparados para Claude. Para ver quién contesta a cada frase de `pruebas/frases.txt`: `RUSTY_LAYA=<carpeta de laya> cargo test cobertura -- --ignored --nocapture` |
| `src/apodos.rs` | Aprender al corregir: «no, el otro» hace que la próxima vez ese nombre sea la otra app. Solo frases; se prueba sin ventanas |
| `src/habla.rs`, `src/voz.rs` | Frases y su gramática, y el reconocedor de voz de Windows (SAPI). En `voz.rs` está también lo que distingue una voz de un ruido o de los altavoces (`fantasma`). Con sonidos propios: `RUSTY_VOZ=a.wav;b.wav cargo test cuanta_voz -- --ignored --nocapture` |
| `src/ia.rs` | Claude: el proceso de Claude Code, la lista cerrada de funciones que puede pedir (MCP por una tubería con nombre, `--manos`), qué necesita permiso y la isla con los pasos |
| `src/rutinas.rs` | Aprender un modo de lo que hay a la vista y ponerlo solo (`due` decide, sin efectos) |
| `src/encargos.rs`, `src/navega.rs` | Encargos: un Claude aparte por cada uno, con un navegador sin ventana y sin sesiones manejado por una tubería (CDP). Solo páginas públicas (`public`) |
| `src/burbuja.rs` | Los avisos en una esquina mientras un juego tapa la barra |
| `src/manos.rs` | El modo libre: ver una ventana (UI Automation, texto o foto) y pulsar, escribir, desplazar y arrastrar. Los frenos (`deal`, botones delicados, contraseñas) viven aquí, no en las instrucciones a Claude |
| `src/guia.rs` | Enseñar en la pantalla: lo que brilla, los cuadros, dónde caben, si se ha pulsado lo señalado y cuándo «siguiente» es el paso de la guía. No recibe clics: los ve pasar |
| `src/mando.rs` | Si una orden de terminal es inofensiva, corriente o seria |
| `src/corre.rs` | Las órdenes sin ventana: en qué se ejecutan, el tiempo máximo y lo que sacan |
| `src/vida.rs` | Lo que se mueve en la isla: la onda, las palabras según llegan y el visto que se traza |
| `src/spoti.rs` | Spotify, con el `spotify_cli.exe` que trae su app de la tienda |
| `src/alterna.rs` | Alt + Tab propio: miniaturas de Windows sobre una ventana que no toma el foco; las teclas las toma `src/hook.rs` |
| `src/ollama.rs` | Ollama como fuente de modelos: Claude Code apuntando a ollama.com, la clave cifrada, la prueba que mide lo que tarda y la búsqueda web de los encargos. En desarrollo, `RUSTY_OLLAMA` cambia la dirección |
| `src/prepara.rs` | «Preparar la IA»: qué falta (Claude Code, cuenta, carpeta, Laya, voz de Windows, micro), ponerlo y guiar lo que tiene que aceptar la persona. `Prep::toca` decide el orden, sin efectos |
| `src/ajustes.rs` | El menú de Ajustes y sus secciones; Aspecto está en `src/panels.rs` |
| `src/oreja.rs`, `src/consola.rs` | El dictado de Claude Code: una sesión interactiva en una consola sin ventana (ConPTY); lo dicho y el final llegan por hooks `mcp_tool` |
| `src/carril.rs` | Los que se adelantan en conversación: tres Claude Code que solo proponen (sus funciones no hacen nada) y cuándo fiarse de ellos (`elige`). Lo que se decide se prueba con frases, sin Claude |
| `src/laya.rs` | Laya, opcional: clasifica lo dicho en la gráfica con Windows ML, en un proceso aparte (`--laya`) que se cierra entero, y pasa la clase a una orden (`haz`). Necesita `laya/laya.onnx` y `laya/laya.bin` junto a los ajustes; no van en el repositorio: se descargan de la release `laya-1`. Con esos ficheros y `prueba.json` en una carpeta, `RUSTY_LAYA=<carpeta> cargo test de_verdad -- --ignored --nocapture` la compara con el modelo original |
| `src/directo.rs` | La conversación: actuar mientras se habla y dejarse corregir. Parte lo oído en órdenes, decide cuáles ya están claras y qué va a Claude. Sin ventanas ni hilos: se prueba con frases |
| `src/gesto.rs` | Lo que se dice sobre la ventana de delante y la barra hace sin Claude: vídeo, página, pestañas y buscar. Solo frases y teclas; las manda `src/manos.rs` |
| `src/llamada.rs`, `src/discord.rs` | La isla de la llamada y la conexión con Discord |
| `src/actualiza.rs` | Buscar, descargar y comprobar versiones nuevas |

Para probar Claude sin tocar el PC, en compilación de desarrollo: `RUSTY_PIDE` (frases separadas por `;`), `RUSTY_SECO` (lo delicado solo se apunta; con `RUSTY_MANOS` sí mira y pulsa, solo en las ventanas de `RUSTY_APPS`), `RUSTY_DICHO` (frases que se teclean en vez de abrir el micro), `RUSTY_FANTASMA` (las palabras de `RUSTY_DICHO` que empiecen por `~` no las ha dicho nadie), `RUSTY_CIERRA` (cierra el micro esos ms después de la última palabra, como si pulsara la tecla), `RUSTY_MODELO` (`3:1;5:2`: a los 3 segundos elige el segundo modelo y a los 5 el tercero; `:9` es como cambiar los permisos), `RUSTY_CLIC` (un archivo con `x,y`: un clic de mentira para la guía; `herramientas/conversa` lo escribe con `RUSTY_PULSA=13:Ajustes;20:Sonido`), `RUSTY_TARDA` (el dictado no está listo hasta esos ms, como en un PC lento), `RUSTY_PREPARA` (abre «Preparar la IA» y lo pone en marcha; con `laya`, solo prueba a Laya, y `RUSTY_LENTA` cambia a partir de cuántos ms se da por lenta; `RUSTY_CLAUDE` y `RUSTY_LAYA_URL` cambian de dónde descarga), `RUSTY_JUEGO` (mientras exista ese archivo, como si hubiera algo a pantalla completa), `RUSTY_AVISO` (al crear ese archivo sale un aviso de prueba), `RUSTY_CARPETA` (una carpeta en la que ya confíe Claude Code) y `RUSTY_APPS` (`Nombre|ruta`). Una función nueva va en `tools`, `read` y, si no tiene vuelta atrás, en `sure`. Los títulos de ventanas y nombres de archivos son datos ajenos: ninguna función debe ejecutar comandos, y solo las del modo libre pueden leer contenidos. Con `RUSTY_APPS`, el modo libre solo ve las ventanas de esos programas. `cargo test -- --ignored navegador` lo prueba con un navegador en un escritorio oculto (`RUSTY_NAV`, `RUSTY_PAG`, `RUSTY_TMP`).

Costumbres del proyecto: textos y comentarios en español, sin dependencias nuevas si `windows` ya lo resuelve, y nada de trabajo continuo en reposo: la barra solo dibuja cuando algo cambia.

El manual se escribe en `herramientas/manual.py`, que deja `docs/manual.html` y el PDF. Los diagramas de Windows + J, en `herramientas/diagrama.py`. No cambies a mano lo que generan. Al tocar algo que cuente `docs/CONTEXTO.md` o `docs/VOZ.md`, ponlos al día en el mismo commit.
