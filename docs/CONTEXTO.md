# Para seguir con el proyecto

Lo que tiene que saber quien coja Rustydows desde cero, persona o IA. Instalarlo y el mapa de archivos están en [AGENTS.md](../AGENTS.md); lo que hace cada cosa, en la [guía](GUIA.md); cómo funciona hablarle, con su diagrama, en [VOZ.md](VOZ.md).

*Puesto al día el 1 de enero de 2027. Si algo de aquí no cuadra con el código, manda el código: corrige este archivo.*

## En qué punto está

- **Publicada:** la 1.12.0 (2 de enero de 2027), con la guía en pantalla (`src/guia.rs`). La 1.13.0 (la guía avanza sola y recoloca) está lista y sin publicar. A quien tenga la 1.1.0 o posterior le sale el aviso; con la 1.0.0 hay que instalarla a mano.
- La 1.11.0 aprende a qué app se refiere cada uno cuando corrige (`src/apodos.rs`). De momento, solo al abrir apps.
- La 1.10.2 arregla el cambio de modelo. Cambiar de modelo volvía loco el dictado, por dos cosas: se cerraba el oído y hasta que abría el nuevo escuchaba Windows, que entiende cualquier cosa; y el Claude que se cerraba daba por acabada la petición del nuevo. Ahora se relevan (`oreja::toca`) y al que se cierra ya no se le escucha (`Hilo::fuera`).
- La 1.10.1 tiene a Laya lista antes (2,8 → 1,9 s al pulsar Windows + J) y enseña en Ajustes si funciona en ese PC (`laya::sabe`). Salió de alguien que la tenía y siempre veía Haiku.
- La 1.10.0 trae «Preparar la IA» (instala lo que falta y guía lo que tiene que aceptar la persona), la descarga de Laya, los avisos que se leen enteros y el filtro de palabras que nadie ha dicho. También arregla que Claude repitiera lo que ya había hecho la barra. Salió de ver a alguien activarla por primera vez.
- **Laya va aparte**, en la release `laya-1`. Sus dos archivos, con tamaño y suma, están escritos en `src/laya.rs` (`FILES`). Está publicada como *prerelease*, con la licencia del modelo de partida (Apache 2.0). No la borres: sin ella, el botón de descargarla da error.
- La 1.9.0 trae la conversación con Windows + J, los tres ayudantes, Laya, el modo YOLO (Turbo ya estaba), Ollama, órdenes de terminal sin ventana, arrastrar con el clic, Ajustes por secciones, la X y las apps agrupadas en Alt + Tab, y la pantalla completa sin pasar por Claude.
- 168 pruebas pasan; otras 36 se piden aparte porque necesitan un navegador, un modelo o una ventana.

## Empezar en otra cuenta o en otro PC

```powershell
git clone https://github.com/n0c3Nz/Rustydows
cd Rustydows
cargo test
cargo run -- --junto
```

- **Rust** estable con las herramientas de Visual Studio (MSVC).
- **Claude Code** con la sesión de la cuenta nueva. Rustydows usa el que haya en el PC, así que al cambiar de cuenta la barra pasa a gastar de la nueva. La primera vez pregunta si se confía en su carpeta: eso lo acepta la persona, nunca una IA.
- **GitHub:** para subir cambios, `gh auth login` con una cuenta que tenga permiso de escritura en el repositorio. Los commits van con el correo `noreply` de GitHub.
- **Laya** no viene en el repositorio. Si el PC es el mismo, sigue en `%USERPROFILE%\Rustydows\laya`. En uno nuevo, se descarga en Ajustes > Claude y voz > Preparar la IA. También se puede [volver a enseñar](../herramientas/laya/README.md). Sin ella la barra funciona igual, solo que más frases llegan a los ayudantes y a Claude.
- **Los ajustes** están en `%USERPROFILE%\Rustydows` y no dependen de la cuenta.
- La copia en uso es la instalada en `%LOCALAPPDATA%\Programs\Rustydows`, no la de la carpeta del proyecto.

## Cómo se quiere que sea

Reglas que han salido de usarla a diario. Pesan más que el gusto de quien programe.

- **Inmediata.** Menos de un segundo entre decir algo y que pase, también cuando lo hace Claude. Es lo que más se mira.
- **Claude, el último.** Primero la barra, luego Laya, luego los ayudantes. Si una frase corriente acaba en Claude, es un fallo que arreglar.
- **Un diálogo, no un formulario.** Va haciendo mientras se habla y se deja corregir: «no, por ahí no, por aquí».
- **Permisos, los mínimos.** Preguntar por algo inofensivo es un fallo. En Turbo, lo pedido de palabra ya es el permiso: solo se pregunta por pagar, borrar sin vuelta atrás, claves, tripas del sistema u órdenes que esconden lo que hacen. En YOLO no se pregunta nada. No añadas preguntas nuevas en ninguno de los dos.
- **Que se vea quién hace cada cosa.** Cada paso lleva el icono de la barra, Laya, Haiku o Claude. El de Claude solo sale cuando actúa él.
- **Que no se note.** Nada de trabajo continuo en reposo, y ninguna IA local que se note. Con un juego delante, todo se aparta.
- **«En grande» no es pantalla completa.** Ampliar una ventana llena el hueco sin tapar la barra. En el navegador, «pantalla completa» sí es la de verdad.
- **Ajustes ordenados.** Cada opción va en su sección; a Aspecto, solo lo visual.
- **Bonita.** Animaciones fluidas y parecidas a las de Refract, que es la referencia.
- **Los interruptores los toca la persona.** El modelo, el modo libre, Turbo, YOLO y Laya no se cambian sin que lo pida.

Para hablar con quien la usa: en español, llano y corto. Si pide un diagrama, lo quiere con bloques, cables, tiempos y el procedimiento dentro.

## Por qué está hecho así

| Decisión | Motivo |
|---|---|
| Claude Code en vez de la API | Usa la cuenta y el plan de cada persona, sin claves en la barra. También pone el dictado |
| El dictado de Claude Code en vez de un modelo local de voz | Entiende frases libres, donde el de Windows fallaba, y no carga ningún modelo en el PC. El de Windows queda para cuando Claude está apagado |
| La barra instala Claude Code, pero no acepta nada por nadie | La cuenta, la carpeta y el permiso de administrador los acepta la persona. La barra abre la ventana, dice dónde pulsar y se entera sola |
| Las palabras sin voz detrás se tiran en la barra | Los dictados se inventan palabras con ruido, y aquí una palabra mueve ventanas |
| Los frenos viven en la barra (`manos.rs`, `mando.rs`, `ia::sure`) y no en las instrucciones a Claude | Unas instrucciones se pueden saltar; el código, no |
| Los títulos de ventanas, páginas y nombres de archivos son datos | Pueden traer texto que intente dar órdenes |
| El texto se pega, no se teclea | El Bloc de notas nuevo repite letras si se escribe deprisa |
| Laya en un proceso aparte | Al cerrarlo se devuelve toda la memoria de la gráfica |
| Los encargos usan un navegador propio y vacío | No ven las sesiones de nadie ni ocupan el ratón |
| La clave de Ollama se pega solo en la barra y se guarda cifrada | Que no pase por ningún chat ni registro |
| Un vigilante devuelve la barra de Windows | Aunque Rustydows se cierre de golpe, el PC no se queda sin barra |
| El instalador es el propio programa con otro nombre | Un solo archivo, sin dependencias ni permisos de administrador |

## Probar sin molestar

La persona usa el PC mientras se trabaja. Estas reglas vienen de sustos reales.

- **Nunca toques lo suyo:** ni sus ventanas, ni su música, ni su llamada. Usa un perfil aparte (`USERPROFILE` a otra carpeta) y `RUSTY_SECO`.
- **No le quites el foco** ni mandes teclas globales. Lo que saque ventanas, en otra pantalla y cuando lleve un par de minutos sin tocar el PC. `herramientas\ocupa.ps1` dice si hay un juego.
- **Las capturas, solo del panel de la barra** y con opacidad 1: detrás puede haber algo privado.
- **No abras el micro** sin que lo sepa.
- **Prueba las frases con pausas** de 300 a 500 ms, y con treinta o más antes de fiarte de un cambio en las instrucciones de Claude.

| Herramienta | Para qué |
|---|---|
| `cargo test` | Todo lo que se decide sin ventanas |
| `cargo run -- --shot carpeta` | Dibuja todos los paneles con datos inventados |
| [`herramientas\cobertura.ps1`](../herramientas/cobertura.ps1) | Quién contestaría a cada frase, sin gastar de Claude |
| [`herramientas\conversa.ps1`](../herramientas/conversa.ps1) | Una conversación entera con dictado simulado y ventanas de mentira |
| [`herramientas\ollama-de-mentira.py`](../herramientas/ollama-de-mentira.py) | `python … 18431 registro.txt`, y la barra con `RUSTY_OLLAMA=http://127.0.0.1:18431`. La clave es `clave-de-mentira-123` |
| [`herramientas\diagrama.py`](../herramientas/diagrama.py), [`manual.py`](../herramientas/manual.py) | Rehacen los diagramas y el manual |
| [`herramientas\instala.ps1`](../herramientas/instala.ps1) | Pone en el PC lo que haya en `dist`, con copia de los ajustes |

Las variables `RUSTY_*` están en [AGENTS.md](../AGENTS.md); solo valen al compilar en desarrollo.

## Sacar una versión

Cada release se publica **solo cuando la persona lo dice**; que diera permiso para la anterior no vale.

1. Cambia la versión en `Cargo.toml` y en la portada de `herramientas/manual.py`, y rehaz el manual.
2. `cargo test` y `.\empaqueta.ps1`. Mira que en el diff no haya datos personales.
3. Sube `main` y crea la release `vX.Y.Z` en borrador con los tres archivos de `dist`: `Rustydows-Setup.exe`, `Rustydows-Manual.pdf` y `SHA256SUMS.txt`.
4. En las notas, las novedades van como líneas `- ` cortas, seis como mucho: es lo que enseña el aviso de la barra. El resto de listas de las notas, con `+ `, que la barra no lee: si hay menos de seis novedades, se colarían en el aviso.
5. Publícala, descárgala y comprueba la suma.

Si se vuelve a enseñar a Laya, sube sus archivos y la licencia a otra release (`laya-2`) como *prerelease*, para que no sea «la última», y cambia la etiqueta y las sumas en `src/laya.rs`. No toques la anterior: las barras ya instaladas la usan. Después, `cargo test laya_publicada -- --ignored` la descarga como lo hace la barra (con `USERPROFILE` en una carpeta vacía).

## Trampas conocidas

- Python en Windows escribe finales CRLF en modo texto: usa `newline='\n'`.
- Los `.ps1` con tildes necesitan BOM para PowerShell 5.1.
- `corre::tests::se_para` puede fallar si se compila a la vez: repítela con el PC tranquilo.
- La edición es 2021: no hay `if let … && …`.
- El manual tiene páginas de alto fijo, y lo que no cabe queda debajo del pie.
- Los terminales de Git Bash no dejan leer su ventana.
- Con programas abiertos como administrador delante, Windows no deja que lleguen las teclas de la barra.

## Lo que queda

**Por decidir o comprobar**

- «Preparar la IA» en un PC recién estrenado. Se ha probado entera con un Claude Code de mentira en un perfil vacío; la instalación de verdad y la de la voz de Windows, no.
- El filtro de palabras inventadas con micros y habitaciones de verdad, y con voces muy bajitas.
- Con voz real: las frases nuevas de pantalla completa y ventanas, y que Laya aguante las pausas.
- En un navegador de verdad: `F11`, la pantalla completa del vídeo y la función `atajo`. Solo se han probado en seco.
- Ollama con una cuenta real. Se ha probado con un servidor de mentira.
- «No se oye nada, súbelo» y «no oigo a Discord, súbelo» acaban en Claude.
- «…cuando acabe la reunión» y parecidas: alguna abre la app al momento en vez de esperar.
- Se avisó de un sonido al pulsar la C, quizá del Discord de la barra. No se llegó a saber qué era.

- La guía en pantalla con apps de verdad: se ha probado con ventanas de mentira en un escritorio oculto.

**Lo que le falta a la guía en pantalla**

- Si se baja por la página, el brillo se queda donde estaba: solo sigue a la ventana entera.
- Pulsar con el teclado (Intro) no cuenta: hay que decir «siguiente».

**Ideas para ir más rápido**

- Clics sin Claude cuando se nombra un botón que está a la vista.
- Clics seguidos más rápidos: hoy, 1,1 s cada uno.
- Enseñar a Laya con frases reales de quien la usa, y con las que corrige.
- Medir cuánto tarda el propio dictado. Es el único tramo sin cifra.

## De dónde salen las ideas

- [Refract](https://refract.refract-engine.workers.dev): el modelo de barra hecha de islas. Su [vídeo](https://x.com/ffddxx15931/status/2136990723278848293) enseña cómo se mueve. El código y los nombres de Rustydows son propios.
- La [transición de skins](https://x.com/dottermon/status/2135883888555880472) de la que sale `melt.rs`.
- [laya-mlx](https://github.com/mizorewww/laya-mlx) y [Laya Multilingual](https://huggingface.co/convaiinnovations/laya-multilingual) (Apache 2.0).
- [Claude Code](https://code.claude.com/docs) y [Ollama](https://ollama.com).
