<p align="center"><img src="assets/icono.png" width="148" alt="Icono de Rustydows"></p>
<h1 align="center">Rustydows</h1>
<p align="center">Una barra de tareas para Windows 11 hecha de islas que se abren. Escrita en Rust.</p>
<p align="center">
  <a href="https://github.com/n0c3Nz/Rustydows/releases/latest/download/Rustydows-Setup.exe"><b>Descargar para Windows 11</b></a>
  &nbsp;·&nbsp; <a href="docs/Rustydows-Manual.pdf">Manual en PDF</a>
  &nbsp;·&nbsp; <a href="docs/GUIA.md">Guía completa</a>
</p>

![La barra de Rustydows](docs/img/barra.jpg)

Rustydows ocupa el sitio de la barra de Windows mientras está abierta. Cada isla se despliega en un panel: música, tareas, calendario, avisos, volumen, buscador. Al cerrarla vuelve la barra de siempre.

| Panel del día | Buscador (Win + Q) |
|---|---|
| ![Panel del día](docs/img/dia.jpg) | ![Buscador](docs/img/buscar.jpg) |

## Instalar

1. Descarga [`Rustydows-Setup.exe`](https://github.com/n0c3Nz/Rustydows/releases/latest/download/Rustydows-Setup.exe).
2. Ábrelo y pulsa **Instalar**. No pide permisos de administrador.
3. Pulsa **Windows + H** para ver todos los atajos.

**Si sale «Windows protegió su PC»:** el programa no lleva firma de pago, así que Windows no conoce al autor. Pulsa «Más información» y «Ejecutar de todas formas» solo si lo has descargado de esta página. Puedes comprobar el archivo con `Get-FileHash .\Rustydows-Setup.exe` y compararlo con `SHA256SUMS.txt` de la misma release.

**Necesitas** Windows 11 de 64 bits (x64). La interfaz está en español.

**¿Prefieres que lo instale tu IA?** Pásale este repositorio: [`AGENTS.md`](AGENTS.md) le explica cómo.

## Qué trae

- **Buscador** de apps, ventanas, archivos y web, con historial del portapapeles, cuentas y órdenes como `apagar en 30 min`.
- **Plantillas de ventanas**, iguales en todas las pantallas o una distinta en cada una, y mosaicos por aplicación.
- **Modos**: un clic abre tus apps en su sitio, con sus páginas, su plantilla y su fondo.
- **Calendario** que entiende frases: `en dos semanas canto en el karaoke a las 2`.
- **Avisos, notas, tareas, temporizador y calculadora** sin salir de la barra.
- **Aspecto** a tu gusto: colores, cristal, marcos animados, efectos al ritmo de la música y ocho efectos de ventana.
- **Nueve fondos animados** que se paran cuando no se ven.
- **Routing del GoXLR**, si tienes uno.

## Salir, actualizar y desinstalar

- **Salir:** Centro de control > Aspecto > «Cerrar Rustydows y volver a la barra de Windows».
- **Actualizar:** cuando salga una versión nueva te avisa en la barra; pulsa «Actualizar» y se descarga, se comprueba, se instala y se vuelve a abrir con tus ajustes. También en Aspecto > Actualizaciones. La 1.0.0 no avisa: para pasar de ella, abre una vez el instalador nuevo.
- **Desinstalar:** Ajustes de Windows > Aplicaciones > Aplicaciones instaladas > Rustydows. Tus ajustes, notas y tareas se quedan en `%USERPROFILE%\Rustydows`; borra esa carpeta si no los quieres.
- **Si algo falla:** un vigilante devuelve la barra de Windows aunque Rustydows se cierre de golpe. Para forzarlo, ejecuta `rustydows.exe --restaurar`.

## Privacidad

Rustydows no tiene cuentas, anuncios ni telemetría, y no manda ningún dato tuyo. Por su cuenta solo pregunta a GitHub una vez al día si hay versión nueva, y se puede apagar en Aspecto > Actualizaciones. Lo que buscas en la web se abre en tu navegador cuando pulsas Intro. El historial del portapapeles se guarda cifrado con tu cuenta de Windows y se puede apagar en Aspecto. Para sus atajos, como Win + Q, escucha las teclas del sistema, pero no registra lo que tecleas. Para ordenar los resultados del buscador recuerda en tu PC qué abres más.

## Compilar

Hace falta [Rust](https://rustup.rs) estable con las herramientas de Visual Studio (MSVC).

```powershell
cargo test
cargo run --release -- --junto
```

`--junto` la abre sin ocultar la barra de Windows. `.\empaqueta.ps1` deja en `dist` el instalador, el manual y las sumas SHA-256. El instalador es el propio programa con otro nombre.

## Licencia

[MIT](LICENSE). Letra Inter (OFL) e iconos Lucide (ISC); los textos están en [LICENCIAS.md](LICENCIAS.md).

La idea de una barra hecha de islas está inspirada en [Refract](https://refract.refract-engine.workers.dev). Rustydows es un proyecto independiente con código propio, sin relación con Refract, con Microsoft ni con la Rust Foundation. Windows es una marca de Microsoft.
