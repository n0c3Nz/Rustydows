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
- **Alt + Tab propio**, con las ventanas en vivo: carrusel, cinta o lista (con las ventanas de cada app juntas), y una X para cerrarlas ahí mismo. También puedes dejar el de Windows.
- **Plantillas de ventanas**, iguales en todas las pantallas o una distinta en cada una, y mosaicos por aplicación.
- **Modos y rutinas**: un clic abre tus apps en su sitio, con sus páginas, su lista de Spotify y su fondo. Di «recuerda esto como directo» y lo aprende; puede ponerse solo a una hora, al abrir una app o al entrar en una llamada.
- **Háblale**: mantén `Win + J` y di `abre Discord y Spotify en mosaico en la pantalla dos`. Sin internet.
- **Pídeselo a Claude**, si quieres: con tu propio [Claude Code](https://code.claude.com/docs) entiende frases libres, como `prepárame la pantalla pequeña para estudiar`, y ves cada paso en la barra. Viene apagado.
- **Encargos**: Claude investiga en segundo plano con su propio navegador y te lo deja en una nota. Varios a la vez, cada uno con su burbuja.
- **Con otros modelos**, si los prefieres: pon tu clave de [Ollama](https://ollama.com) y el nombre del modelo, y la barra te dice cuánto tarda en contestar.
- **Te enseña en la pantalla**: di «enséñame cómo…» y hace brillar el botón que toca, con un cuadro que dice qué pulsar y para qué. Lo pulsas y pasa sola al siguiente; si te desvías, te recoloca. También deja avisos donde le digas.
- **Modo libre**, si también lo enciendes: Claude maneja el navegador y tus apps a la vista, y pregunta antes de enviar, comprar o borrar. Con el **modo turbo** solo pregunta lo importante, con el **modo YOLO** no pregunta nada, y puedes elegir el modelo.
- **Conversación:** va haciendo las cosas mientras hablas y el micro sigue abierto, así que le corriges sobre la marcha: «no, por ahí no, mejor a la derecha». Muchas órdenes las hace antes de que acabes la frase.
- **Spotify por su nombre**: `pon mi lista de correr`, `pon algo de Estopa`. Sin conectar nada.
- **Llamadas de Discord** en su isla: silenciarte, volumen y, si la conectas, quién habla, los canales de voz del servidor, el chat de la llamada y colgar.
- **Calendario** que entiende frases: `en dos semanas canto en el karaoke a las 2`.
- **Avisos, notas, tareas, temporizador y calculadora** sin salir de la barra.
- **Aspecto** a tu gusto: seis diseños que se eligen panel a panel, colores, cristal, marcos animados, efectos al ritmo de la música y ocho efectos de ventana.
- **Nueve fondos animados** que se paran cuando no se ven.
- **Routing del GoXLR**, si tienes uno.

## Salir, actualizar y desinstalar

- **Salir:** clic derecho en la barra > «Cerrar Rustydows y volver a la barra de Windows».
- **Actualizar:** cuando salga una versión nueva te avisa en la barra; pulsa «Actualizar» y se descarga, se comprueba, se instala y se vuelve a abrir con tus ajustes. Para no esperar al aviso, pulsa «Buscar actualizaciones» en el Centro de control (Win + A). La 1.0.0 no avisa: para pasar de ella, abre una vez el instalador nuevo.
- **Desinstalar:** Ajustes de Windows > Aplicaciones > Aplicaciones instaladas > Rustydows. Tus ajustes, notas y tareas se quedan en `%USERPROFILE%\Rustydows`; borra esa carpeta si no los quieres.
- **Si algo falla:** un vigilante devuelve la barra de Windows aunque Rustydows se cierre de golpe. Para forzarlo, ejecuta `rustydows.exe --restaurar`.

## Privacidad

Rustydows no tiene cuentas, anuncios ni telemetría, y no manda ningún dato tuyo. Por su cuenta solo pregunta a GitHub una vez al día si hay versión nueva, y se puede apagar en Ajustes > Actualizaciones. Si le pides que prepare la IA, descarga Claude Code de Anthropic y Laya de este repositorio. Lo que buscas en la web se abre en tu navegador cuando pulsas Intro. El micrófono solo se abre mientras mantienes Win + J (o tras un toque, unos segundos; con Claude, hasta que acaba la conversación); la voz la entiende Windows en tu PC y no se guarda. Mientras escucha mide también lo fuerte que suenan tus altavoces, para no tomarlo por ti; no graba lo que suena. Solo si activas Claude en Ajustes, lo que pidas y no sea una orden de las de siempre se manda a Anthropic a través de tu Claude Code, con tu cuenta. Al hablarle con Claude activado, el sonido lo graba tu Claude Code mientras el micro está abierto y lo transcriben los servidores de Anthropic. Va también lo necesario para hacerlo: tus pantallas, las apps que tienes y las abiertas, modos, plantillas, lo que suena y si estás en una llamada; y, si hacen falta, los títulos de las ventanas, tu agenda o nombres de archivos, nunca su contenido. Si además enciendes el modo libre, va también lo que se ve en la ventana que Claude esté usando, como texto o como foto. Si eliges Ollama como fuente de modelos, todo eso va a ollama.com con tu clave, que se guarda cifrada, y a Anthropic solo tu voz. Lo que pides a Spotify se lo busca la propia app de Spotify, con tu sesión. Si conectas Discord, Rustydows habla con el Discord de tu PC y pide el permiso a `discord.com` y las fotos de quien está en la llamada a `cdn.discordapp.com`; sus claves se guardan cifradas. El historial del portapapeles se guarda cifrado con tu cuenta de Windows y se puede apagar en Ajustes. Para sus atajos, como Win + Q, escucha las teclas del sistema, pero no registra lo que tecleas. Para ordenar los resultados del buscador recuerda en tu PC qué abres más.

## Compilar

Hace falta [Rust](https://rustup.rs) estable con las herramientas de Visual Studio (MSVC).

```powershell
cargo test
cargo run --release -- --junto
```

`--junto` la abre sin ocultar la barra de Windows. `.\empaqueta.ps1` deja en `dist` el instalador, el manual y las sumas SHA-256. El instalador es el propio programa con otro nombre.

**Para seguir con el proyecto**, empieza por [docs/CONTEXTO.md](docs/CONTEXTO.md). [Cómo funciona Windows + J](docs/VOZ.md) lleva su diagrama de flujo.

## Licencia

[MIT](LICENSE). Letra Inter (OFL) e iconos Lucide (ISC); los textos están en [LICENCIAS.md](LICENCIAS.md).

La idea de una barra hecha de islas está inspirada en [Refract](https://refract.refract-engine.workers.dev). Rustydows es un proyecto independiente con código propio, sin relación con Refract, con Microsoft ni con la Rust Foundation. Windows es una marca de Microsoft.
