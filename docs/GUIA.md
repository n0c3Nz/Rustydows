# Guía completa de Rustydows

Todo lo que hace la barra, con detalle. Para instalarla, mira el [README](../README.md); para verlo con imágenes, el [manual en PDF](Rustydows-Manual.pdf).

Tus ajustes, tareas y notas están en `%USERPROFILE%\Rustydows`. Borra esa carpeta para empezar de cero.

## Qué hace cada cosa
- **Clic en una isla:** se despliega. **Arrastrar una isla o un icono:** cambia el orden. **Esc:** cierra.
- **Rueda sobre un icono:** volumen de esa app. **Rueda en el resto:** volumen general. Con Spotify, en su icono y en el panel de Música, cambia el volumen del propio Spotify. Las teclas de volumen enseñan el de Rustydows en vez del de Windows.
- **Clic derecho en un icono:** ventanas, abrir otra, anclar, cerrar.
- **Ratón sobre una app abierta:** vista previa de sus ventanas para elegir o cerrar (X o botón central). Si tiene varias, también ponerlas en mosaico.
- **Buscador:** apps, archivos, ajustes, cuentas (`15% de 249`) y web.
- **Calendario:** entiende frases normales y enseña al lado lo que ha entendido antes de guardarlo:
  - *Cuándo:* `en dos semanas canto en el karaoke a las 2`, `dentro de 4 días a las 14:00`, `el martes de la semana que viene`, `el 5 del mes que viene`, `a finales de mes`, `este finde`.
  - *Hora:* `a las cinco menos cuarto`, `a las 9 de la noche`, `mañana por la tarde`, `en hora y media`, `de 5 a 7`, `durante dos horas`. Sin más pistas, de 1 a 7 es por la tarde; con dos cifras (`02:30`) o "de la mañana", no.
  - *Repetir:* `gimnasio todos los lunes y miércoles a las 7`, `alquiler el 1 de cada mes`, `cada dos semanas`, `de lunes a viernes`. La X borra toda la serie.

## Actualizaciones
Una vez al día Rustydows pregunta a GitHub si hay una versión nueva; no manda ningún dato. Si la hay, sale un aviso con «Actualizar» y «Luego» (al día siguiente lo recuerda). Al actualizar descarga el instalador, comprueba que coincide con la suma publicada, guarda una copia de tus ajustes en `%USERPROFILE%\Rustydows\copias`, cambia el programa y lo vuelve a abrir. Para mirarlo en el momento, pulsa «Buscar actualizaciones» abajo en el Centro de control (`Win + A`), o escribe `actualizar` en el buscador del centro. El aviso diario se apaga en Ajustes > Actualizaciones.

## Si se queda parada

Si la barra deja de responder 12 segundos, o se cierra por un fallo, vuelve la de Windows y Rustydows se abre otra vez sola, con tus ajustes. Lo que estaba haciendo queda apuntado en `errores.txt`, en la carpeta `Rustydows` de tu usuario. Si falla antes de llevar un minuto abierta, no insiste: ábrela tú desde Inicio. Si la cierras tú, no vuelve.

## Colocar ventanas
- **Arrastra una ventana hasta la barra:** aparecen todas las plantillas; suéltala en la zona que quieras.
- **Arrástrala con Mayús:** se ven las zonas de la plantilla activa en toda la pantalla. En el panel puedes hacer que salgan siempre.
- **Llévala al borde de arriba:** ocupa todo el hueco hasta la barra, como ventana normal, sin maximizarse. Al arrastrarla fuera recupera su tamaño; `Win + Ctrl + 0` la devuelve a su sitio.
- **Panel de plantillas:** clic derecho en el tercer icono de la barra, `Win + Alt + Z` o Panel del día > Herramientas > Ventanas. Ahí se aplican, crean, editan y borran (hasta 9), y se ajusta la separación.
- **Con varias pantallas** el panel de plantillas tiene arriba «Todas» y una tarjeta por pantalla. Con «Todas», la plantilla que pulses se aplica en todas a la vez; con una pantalla elegida, solo en esa, así que cada una puede llevar la suya. La elección «Todas» también vale para `Win + Ctrl + número` y para el mosaico. Los modos tienen una plantilla para cada pantalla.
- Cada monitor recuerda su plantilla. Al aplicarla, la ventana activa va a la zona más grande.

- **Organizador de Windows:** mientras Rustydows está abierto no salen su acople a los bordes ni su selector de diseños. Se cambia solo en memoria y vuelve al cerrar Rustydows, también si se cierra a la fuerza. Se puede recuperar con un interruptor en el panel de plantillas.

## Ajustes
Clic derecho en un hueco de la barra, o Centro de control > Ajustes. Está dividido en secciones:

| Sección | Qué hay |
|---|---|
| Aspecto | Diseños, colores, material, marcos, efecto en reposo y con la música |
| Fondos de pantalla | Los animados y el de Windows |
| Barra y avisos | Posición, animación, burbuja en los juegos, avisos, varias pantallas y abrir al iniciar Windows |
| Ventanas | Efectos al abrir, minimizar, mover y cerrar, y Alt + Tab |
| Teclado y portapapeles | Tecla Windows, `Win` + letras e historial de lo que copias |
| Claude y voz | `Win + J`, de quién son los modelos (Claude u Ollama), permisos, conversación y modo libre |
| Actualizaciones | Buscar versiones nuevas |

Abajo del todo está «Cerrar Rustydows y volver a la barra de Windows».

## Aspecto
Ajustes > Aspecto:
- **Diseño de cada panel:** arriba se elige el panel y debajo se pasa por los seis diseños (Bloque, Destello, Tinta, Cantos, Grafito y Cartel), con el panel de verdad en pequeño. Un clic en él lo abre. «Usar en todos» lo pone en todos a la vez. Clic derecho en un hueco de cualquier panel lleva a elegir el suyo.
- **Fondo:** ocho colores y uno a medida. **Material:** sólido o cristal (desenfoca lo que hay detrás). **Marco:** neón, arcoíris, aurora, retro o línea.
- **Color de cada marco:** tono, saturación, brillo, opacidad, grosor y velocidad, o que siga al color de acento. El marco de la barra, los efectos de las ventanas y el efecto en reposo tienen cada uno el suyo.
- **Efecto en reposo:** motas, estrellas, constelación, ondas, brillo, respiro o cometa, con cantidad, color, tamaño y velocidad. Apagado de serie.
- **Transición al cambiar de aspecto:** el color, el material o el efecto nuevo nace donde haces clic y se extiende por toda la barra. Suave (de serie), Plasma, Píxeles o Ninguna.
- **Con la música:** ecualizador, ondas (tres cordilleras que suben con graves, medios y agudos), latido (cada golpe recorre la barra desde el centro), chispas (saltan en cada golpe) o luces (paneles que cambian de color), al ritmo de lo que suena y con el color de la carátula o el de acento. Escucha la salida donde suena el reproductor, no graba nada, y para con la música o a pantalla completa. Apagado de serie; también lo pone el modo Música.
- **Efectos de las ventanas** (en Ajustes > Ventanas) al abrir, minimizar, mover y cerrar, cada uno por separado: Lámpara, Elástica, Televisor, Píxeles, Glitch, Agujero negro, Fundido suave y Plasma. El botón ▶ enseña una muestra.
- Para minimizar y cerrar, Rustydows guarda en memoria la última imagen de la ventana activa y de las dos anteriores. No se escribe en disco ni sale del PC, y no ocurre si esos efectos están en "Las de Windows".
- **Con un juego o un vídeo a pantalla completa** (también en ventana sin bordes) la barra de esa pantalla se esconde del todo. Los avisos y el volumen salen en una burbuja pequeña en una esquina: un clic la abre y el botón derecho la quita. La esquina se elige en Ajustes > Barra y avisos > «Burbuja de avisos en los juegos», y con «No» no sale ninguna.
- Rustydows reserva su franja en cada pantalla: las ventanas maximizadas y las plantillas acaban donde empieza la barra.
- Con algún efecto puesto se apagan las animaciones de ventana de Windows; vuelven al cerrar Rustydows.

## Fondos de pantalla
Centro de control > Fondos:
- **Nueve fondos animados:** Montañas, Lago, Dunas, Aurora, Seda, Relieve, Constelación, Hilos y Bosque. Cada uno recuerda su paleta, sus cinco colores, velocidad, cantidad y brillo.
- **El de Windows** quita el animado: tu fondo de siempre sigue debajo, sin tocar. **Elegir una imagen** sí cambia el fondo de Windows.
- Se dibujan en un proceso aparte, detrás de los iconos, y se paran en cada pantalla cuando una ventana la tapa entera, con la sesión bloqueada o con el ahorro de batería. Se van al cerrar Rustydows.
- **Fluidez** (30 o 60 por segundo) y **Nitidez** (completa o ahorro) ajustan lo que gastan.

## Atajos
| Tecla | Acción |
|---|---|
| Win | Buscador |
| Win + N | Avisos y semana, en vez de los de Windows |
| Win + A | Centro de control |
| Win + S | Buscador |
| Win + Q | Buscador en el centro de la pantalla: apps, ventanas, archivos y web |
| Win + J | Hablarle a la barra mientras se mantiene |
| Win + H | Chuleta con todos los atajos (sustituye al dictado por voz de Windows) |
| Win + B | Iconos en segundo plano |
| Win + W | Panel del día |
| Win + Alt + T | Panel del día (música, temporizador, tareas) |
| Win + Alt + O | Modos |
| Win + Alt + N | Notas |
| Win + Alt + C | Calculadora |
| Win + Alt + D | Calendario |
| Win + Alt + M | Notificaciones |
| Win + Alt + X | Routing del GoXLR |
| Win + Alt + 1 a 9 | Abrir ese espacio guardado |
| Win + Alt + 0 | Recuperar las ventanas de la sesión anterior |
| Win + Ctrl + 1 a 9 | Aplicar esa plantilla en el monitor de la ventana activa, o en todos si en el panel está elegido «Todas» |
| Win + Ctrl + 0 | Dejar las ventanas como estaban |
| Win + flechas | Lo mismo que Win + Alt + izquierda o derecha; arriba maximiza y abajo restaura o minimiza |
| Win + Alt + flechas | Llevar la ventana a la zona vecina, también a otro monitor |
| Win + Z, Win + Alt + Z | Panel de plantillas |
| Ctrl + Alt + G | Ventanas en mosaico |
| Alt + Tab | Cambiar de ventana (se puede devolver a Windows en Ajustes > Ventanas) |

Win + N, A, S, Q, H, B y W se pueden devolver a Windows en Ajustes > Teclado y portapapeles > "Win + N, A, S, Q, H, B y W abren Rustydows".

### Alt + Tab

Mantén `Alt` y pulsa `Tab`: sale un carrusel con tus ventanas en vivo, de la última usada a la más antigua. Suelta `Alt` para ir a la del centro. Con `Mayús` va hacia atrás, también con las flechas, `Esc` lo deja y también se puede hacer clic en una. La X de cada ventana la cierra ahí mismo, sin salir; si pregunta si quieres guardar, queda elegida para que llegues a ella al soltar. Un toque rápido cambia a la ventana anterior sin enseñar nada, aunque sea de la misma app. En la **lista**, las ventanas de una misma app van juntas en una fila, con la última que usaste. Si hay más de una sale cuántas y una flechita: púlsala, o usa la flecha derecha del teclado, para verlas todas y elegir. Con la flecha izquierda o pulsando el nombre de arriba se vuelve. `Arriba`, `Abajo` y `Tab` se mueven por las filas. En Ajustes > Ventanas se elige entre carrusel, cinta, lista o el de Windows. Si delante hay un programa abierto como administrador, sale el de Windows: no deja que otros vean sus teclas.

### Cambiar de sitio las apps

Mantén pulsada una app de la barra 3 segundos: un aro marca la espera y después se levanta y sigue al ratón. Las ancladas se mueven entre las ancladas y ese orden se guarda; las abiertas sin anclar se mueven entre ellas, solo mientras sigan abiertas. Si arrastras antes de los 3 segundos se mueve la isla entera.

### Routing del GoXLR

Panel del día > Herramientas > Routing del GoXLR, o `Win + Alt + X`. Las entradas van arriba y las salidas a la izquierda; cada casilla une o separa las dos. Hace falta que GoXLR Utility esté en marcha, pero su ventana puede estar cerrada. Los cambios se oyen al momento; "Guardar en el perfil" sobrescribe el perfil cargado para que se conserven al apagar. Rustydows habla con el servicio de GoXLR Utility dentro del propio PC.

### Modos

El botón de arriba del Panel del día enseña el modo actual o, si no hay ninguno, el último que usaste: un clic lo pone y otro lo quita. La flecha de al lado despliega todos para cambiar. Un modo pone de golpe su perfil del GoXLR, sus apps ya colocadas, su plantilla, su fondo, los efectos de la barra y si salen los avisos de Rustydows. El lápiz abre la lista para crearlos y editarlos; lo que está en «No tocar» se queda como esté. Pulsar otra vez el que está puesto lo quita y devuelve cada cosa a como estaba, salvo lo que hayas cambiado tú a mano entre medias. Las apps que abre no se cierran. Los avisos propios de Windows no los calla.

**Páginas del navegador:** si entre las ventanas guardadas hay alguna de Opera, Chrome, Edge, Brave, Vivaldi o Firefox, el modo tiene la fila «Páginas del navegador». Cada ventana lleva las suyas (hasta 12): una dirección, una palabra suelta (`twitch` abre `twitch.com`) o una búsqueda. Al poner el modo se abren en una ventana nueva, en el sitio guardado; si la que abrió Rustydows sigue ahí, se usa esa aunque hayas navegado a otra parte. Un navegador sin páginas usa la ventana que haya, como antes.

**Rutinas:** deja las ventanas como te gusten y escribe en `Win + Q` o di «recuerda esto como directo». Guarda las ventanas que se ven y su sitio, la página de cada navegador, el perfil del GoXLR y la lista de Spotify que suena. Si ya había un modo con ese nombre, lo pone al día. No usa IA.

**Se pone solo:** en la ficha del modo eliges si salta al entrar en una llamada, al abrir una app o a una hora y unos días. Al cerrar esa app o colgar, se quita y todo vuelve a su sitio; el que salta por hora se queda puesto. Si el PC dormía a esa hora, vale hasta diez minutos después.

### Hablarle a la barra (Win + J)

Mantén `Win + J`, di lo que quieras y suelta. Con un toque corto escucha hasta entenderte (8 segundos como mucho); otro toque es «ya está» y, si es nada más empezar, la calla. Se apaga en Ajustes > Claude y voz > «Hablarle con Win + J».

Una onda sube y baja con tu voz: azul mientras escucha, violeta mientras piensa y verde mientras hace algo. A su lado van saliendo tus palabras, y se iluminan las que ya reconoce (apps, modos, verbos, lados).

- **Modos y plantillas:** «ponme el modo directo», «quita el modo», «pon la plantilla mitades en la pantalla dos», «plantilla tres columnas en todas las pantallas», «pon mosaico en la otra pantalla».
- **Apps:** «abre Discord y Spotify en mosaico», «abre Opera, Steam y Claude con la plantilla cuadrícula en la pantalla izquierda», «cierra Steam». Si ya están abiertas, las trae y las coloca.
- **Sonido:** «sube el volumen», «volumen al treinta», «baja Spotify un poco», «silencia Discord», «siguiente canción», «pausa la música».
- **Spotify:** «pon la canción Bohemian Rhapsody de Queen», «pon Thunderstruck en Spotify», «pon algo de Estopa», «pon el disco Thriller», «pon mi lista de correr en aleatorio», «pon mis canciones favoritas», «añade Thunderstruck a la cola». Usa la app de Spotify de la tienda de Microsoft con tu sesión, y si está cerrada la abre minimizada. Suena en este PC. No hay que conectar nada.
- **Llamada:** «silénciame», «activa el micro», «ensordéceme», «cuelga».
- **Lo demás:** «avísame en veinte minutos», «apaga el PC en treinta minutos», «pon fondo aurora», «abre el calendario», «minimiza todo», «deshaz», «modo ahorro», «bloquea el PC».
- **Varias a la vez,** unidas con «y»: «modo directo y baja Discord un poco y avísame en veinte minutos». Si no entiende una parte, no hace ninguna.
- **Pantallas:** por su número en Windows, «principal», «izquierda», «derecha», «la otra» o «todas».
- **Escrito** en `Win + Q` funciona igual.

Usa el reconocedor de voz en español que trae Windows (si falta, se instala en Ajustes > Claude y voz > Preparar la IA) y el micrófono predeterminado. No necesita internet y no guarda el sonido (con Claude activado, mira el apartado siguiente). Los nombres en inglés se le enseñan tal y como suenan en español; si alguno no lo coge, cuéntalo en el repositorio.

Si dice «Tienes… silenciado en Windows», actívalo en Configuración > Sistema > Sonido. Si dice «No me llega sonido de…», ese es el micrófono predeterminado de Windows: mira que no esté silenciado (en un GoXLR, su botón) o elige otro en Configuración > Sistema > Sonido.

### Pedírselo a Claude

Con Claude activado, lo que la barra no entiende sola se lo pasa a él, y entonces el aviso lleva su icono a la derecha: «prepárame la pantalla pequeña para estudiar y pon algo tranquilo», «pon el Word a la izquierda y el navegador al lado», «abre el último PDF que me he bajado». Las órdenes de arriba siguen saliendo al momento y sin internet.

Para activarlo, Ajustes > Claude y voz > «Lo que no entienda, pedírselo a la IA». Si falta algo, se abre **Preparar la IA**, que mira qué tienes y pone lo demás. Con «Prepararlo todo» va paso a paso sola:

| Paso | Qué hace | Qué haces tú |
|---|---|---|
| Claude Code | Lo descarga de Anthropic (unos 330 MB), comprueba que ha llegado bien y lo instala. También lo actualiza si es viejo | Nada |
| Tu cuenta | Abre el navegador y se entera sola cuando entras | Entrar con tu cuenta de claude.ai. Hace falta un plan de pago |
| Permiso de su carpeta | Abre Claude Code en `%USERPROFILE%\Rustydows\claude` y cierra la ventana al acabar | Aceptar: viene marcado «No», así que flecha abajo hasta «Yes, I trust this folder» e Intro |
| Laya (opcional) | La descarga (411 MB) y dice si funciona en tu gráfica y cuánto tarda. Con «Probar» lo vuelve a mirar | Nada |
| Voz en español de Windows (opcional) | La instala si falta | Decir que sí a la ventana de Windows |
| Tu micrófono | Dice cuál se usa y, al pulsar «Probar», si te oye | Hablar un momento |

Cuando está lo imprescindible, se enciende. Habla con `Win + J`, o escríbelo en `Win + Q` y elige «Pedírselo a Claude». Puedes parar cuando quieras y volver después: lo que ya está no se repite.

Desde entonces quien te escucha es Claude Code, con su [dictado](https://code.claude.com/docs/en/voice-dictation), que entiende mucho mejor que la voz de Windows. Espera en una consola sin ventana (unos 180 MB de memoria y casi nada de procesador) y solo abre el micro cuando pulsas `Win + J`. Tu voz se transcribe en los servidores de Anthropic; transcribir no gasta de tu plan. Hace falta entrar con una cuenta de claude.ai. Si no puede, por ejemplo sin internet, lo intenta la voz de Windows con lo mismo que has dicho.

**Si entiende cosas que no has dicho.** Los dictados a veces sacan palabras de un ruido. Mientras te escucha, la barra mide si hay una voz (el tono, no lo que dices) y tira las palabras que nadie ha podido decir: teclado, ventilador, golpes o lo que suena por tus altavoces. Si avisa de que oye tus altavoces, baja el volumen o usa auriculares. Si aun así pasa, prueba el micro en «Preparar la IA».

La isla enseña lo que ha entendido, cada paso y la respuesta según se escribe, y se enciende un marco en las ventanas que toca.

- **Pararlo:** `Esc`, la X de la isla u otra vez `Win + J`. Lo que ya estaba hecho se queda.
- **Pregunta antes de** apagar, reiniciar o suspender el PC, colgar, cerrar varias apps de golpe o ejecutar un programa que haya encontrado entre tus archivos. Se contesta con el botón o de viva voz («sí», «no»). Sin respuesta en 45 segundos, no lo hace.
- **Solo puede** usar lo que ya hace la barra, abrir páginas y buscar archivos por su nombre. No usa el ratón ni el teclado, no lee páginas ni archivos (salvo tus notas de la barra, si se lo pides), no envía mensajes, no compra y no ejecuta comandos. Para que maneje otras apps está el modo libre.
- **Gasta de tu plan** de Claude o de tu clave, igual que usar Claude Code. El modelo se elige debajo de ese mismo ajuste:

| Modelo | Cómo es |
|---|---|
| Haiku 5.5 | El más rápido. Para cosas sencillas |
| Sonnet 5.6 | Rápido y listo: un buen término medio |
| Opus 5.6 | El más listo |
| Opus 4.8 | El que viene de serie. Listo, pero va más despacio |

  Puedes cambiarlo cuando quieras: te sigue oyendo el de antes hasta que el nuevo está listo. Tu cuenta tiene que poder usarlo. Para poner otro, escribe su nombre en `ajustes.json`, en `ia_modelo`.

- **Lleva tus notas:** «apunta cinco cosas para la compra en las notas», «añade pan a la nota de la compra», «léeme la nota del viaje». Son las de la barra; el Bloc de notas de Windows es una app aparte y necesita el modo libre. Si al cambiar una se pierde bastante de lo que tenía, pregunta. Solo se manda a Anthropic la nota que haga falta leer.
- **Te enseña a hacerlo.** «Enséñame cómo comparto pantalla en Discord», «¿dónde se cambia el micro?» o «guíame»: hace brillar lo que tienes que pulsar y pone al lado qué hacer y para qué. No lo pulsa por ti. En cuanto lo pulsas pasa sola al siguiente paso, aunque el micro ya se haya cerrado, y si pulsas otra cosa y te desvías, te dice cómo volver. Si hay que escribir algo, di «siguiente» al acabar. Con Escape se quita. Cada paso es una petición más a Claude, y se para a los diez minutos sin tocar nada. Para señalar botones necesita el modo libre, porque tiene que ver la ventana; sin él, pone los pasos en cuadros sueltos.
- **Deja avisos en la pantalla:** «ponme arriba a la derecha que saque la pizza, diez minutos». Sin decir cuánto, 15 segundos. Los clics pasan a través.
- **Aprende cuando le corriges.** Si «abre Discord» abre el que no era, di «no, el otro» o «no, Discord Canary»: la próxima vez acierta. También con motes: «abre el navegador»… «no, Opera». Si solo cambias de idea («no, mejor Spotify»), no aprende nada. Se ve, se apaga y se olvida en Ajustes > Claude y voz. Se guarda en tu PC; a Claude solo le llega como parte de lo que pides.
- **Se acuerda de lo anterior** durante cinco minutos: «y ahora ponlo a la derecha».

### Usar modelos de Ollama

En vez de los de Claude, puede pensar un modelo de la nube de [Ollama](https://ollama.com), con tu cuenta y tu clave. En Ajustes > Claude y voz, pulsa **Ollama** y:

1. Escribe el nombre exacto del modelo o elige uno de los cuatro sugeridos, que son ligeros y saben usar funciones.
2. Pega tu clave API. «Crear una en ollama.com» abre la página donde se hace.
3. Pulsa **Guardar y probar**. Hace la misma petición que hará de verdad, tres veces, y dice cuánto tarda la más rápida, o por qué no va.

- **La clave** se guarda cifrada con tu cuenta de Windows en `%USERPROFILE%\Rustydows\ollama.clave`, solo se manda a ollama.com y se borra con la papelera. Si la pegaste desde el historial de la barra, se quita de ahí.
- **Sigue haciendo falta Claude Code** con tu cuenta: es quien pasa tu voz a texto. Lo que pides, y lo que se ve en la ventana que esté usando, va a Ollama y no a Claude.
- **Gasta de tu cuenta de Ollama.** En conversación se manda la frase varias veces mientras hablas, así que gasta bastante más que con «Conversación: No».
- **Los encargos** también usan ese modelo y buscan con la búsqueda web de Ollama, con la misma clave.
- Si falta el modelo o la clave, sigue contestando Claude. Con «Claude» vuelves cuando quieras, sin perder lo de Ollama.

### Encargos

«Encárgate de comparar estos tres monitores», «busca un hotel tranquilo en Lisboa y déjamelo en una nota». Otro Claude lo investiga por su cuenta mientras sigues con lo tuyo, y te avisa al acabar. En `Win + Q` también vale empezar por `encárgate de` o acabar en `en segundo plano`.

- **En la barra** sale una burbuja por encargo. Al pulsarlas ves por dónde va cada uno, y puedes pararlo o abrir su nota. Caben tres a la vez.
- **Usa su propio navegador,** que no se ve: vacío, sin tus sesiones y sin tocar tu ratón. Se borra al acabar. Necesita Chrome, Edge o Brave; sin ellos solo lee páginas sencillas.
- **No ve nada tuyo:** ni la pantalla, ni tus notas, ni tu agenda. Solo recibe el encargo. Tampoco se registra, compra ni rellena formularios.
- **La nota** trae la conclusión arriba y las fuentes al final. Puede equivocarse: comprueba lo importante. Cada encargo gasta de tu plan de Claude y tiene un máximo de 12 minutos.

### Modo libre

Deja que Claude vea y maneje el navegador y las demás apps: «busca en YouTube cómo hacer pan y pon el primer vídeo», «en la tienda marca solo ofertas y ordena por precio», «escribe esto en el Bloc de notas». Viene apagado. Se enciende en Ajustes > Claude y voz > «Modo libre: que maneje el PC por ti», debajo del ajuste de Claude, y antes te explica lo que supone.

Una flecha de color va a cada sitio que toca y lo enmarca, y la isla apunta cada paso. Siempre que puede pulsa sin mover tu ratón. Si escribes o tocas el teclado, espera o se para. `Esc` lo detiene todo.

- **Pregunta antes de** pulsar botones como comprar, enviar, publicar, borrar, aceptar, permitir, instalar o descargar, de enviar un texto con Intro si no es una búsqueda, y de tocar editores de código o el Registro.
- **Ejecuta órdenes sin abrir ventanas:** «haz un whoami», «qué programas gastan más memoria», «un hola mundo en bash». Corren por dentro, desde tu carpeta personal, y la isla enseña las últimas líneas de lo que sacan. Usa PowerShell, cmd, Git Bash o tu Linux de WSL. Se cortan a los 25 segundos o al pulsar `Esc`; para algo largo o interactivo, pídele que abra una terminal. Lo que escriben también va a Anthropic.
- **Que pregunte o no** depende de la orden, con ventana o sin ella. Las que solo miran (`whoami`, `dir`, `git status`…) no se preguntan. Las corrientes, como crear un script y ejecutarlo, se preguntan una vez: «Sí a todo» vale hasta que acabe el encargo. Las que borran, instalan, usan internet, tocan el sistema, los permisos o las claves se preguntan siempre, y te dice por qué. También pregunta si la terminal es de administrador, está conectada a otro equipo o tiene otro programa abierto.
- **No toca nunca** contraseñas, gestores de contraseñas, los permisos de administrador ni la Seguridad de Windows.
- **Lo que ve sale de tu PC:** el texto o una foto de la ventana que está usando va a Anthropic con tu cuenta, igual que lo que le pides. No mira las demás ventanas. Si lo que pides es sobre lo que tienes delante («pulsa», «escribe», «resume», «este vídeo», «esta página», «aquí»…), esa ventana se manda ya con la petición, para ir más rápido. En una conversación la barra la mira en cuanto empiezas a hablar, pero solo la manda en ese caso.
- **Vigílalo.** Reconoce los botones delicados por su nombre, así que uno con un nombre raro se le puede pasar. Y una página puede llevar texto pensado para engañarle. Úsalo delante del PC y no con el banco.
- **Escribe solo donde toca:** en una ventana que haya abierto o mirado para esa petición. Los textos los pega de una vez y deja el portapapeles como estaba.
- **Arrastra con el clic:** mover archivos o tarjetas, deslizadores, seleccionar un trozo de texto, dibujar o recortar. Para esto sí usa tu ratón un par de segundos; si lo mueves, suelta y se para. Soltar algo en la papelera cuenta como borrar.
- **Encadena los pasos** y los va haciendo mientras piensa los siguientes. Si uno falla o le dices que no, cancela los que iban detrás y vuelve a mirar.
- **Gasta más de tu plan** que una orden normal.

### Conversación: actúa mientras hablas

Con Claude activado viene encendida; se cambia en Ajustes > Claude y voz > «Conversación: actúa mientras hablas». Pulsa `Win + J` una vez y habla con naturalidad: va haciendo las cosas según las dices y el micro sigue abierto para que le corrijas o le pidas más.

- «Abre Spotify y ponlo a la izquierda… no, a la derecha, y baja el volumen al veinte».
- «Busca vuelos a Roma… no, por ahí no, mejor en tren».
- «Haz un ping a la impresora… y abre las notas… para».

**Se adelanta.** Mientras hablas, tres Claude rápidos (Haiku) leen la frase a trozos y proponen qué harías. No tocan nada: la barra lo hace cuando dos proponen lo mismo, o cuando ya has dicho la orden y vas por el motivo. Con «baja un poquito el volumen, que me duele la cabeza» lo baja antes de que acabes. El Claude de la conversación lo repasa después.

- Solo se adelanta lo que se arregla con decirlo: abrir y colocar apps, volumen, música, modos, plantillas, fondos y temporizadores. Cerrar, buscar, escribir, apuntar o apagar esperan al final, como siempre.
- Si lo que decide va al final («…en la mitad izquierda»), no hay nada que adelantar y tarda alrededor de un segundo.
- Gasta más de tu plan y ocupa unos 480 MB mientras hablas; se cierran solos al minuto y medio de acabar. Se apaga en Ajustes > Claude y voz > «Adelantarse mientras hablas».
- Con Ollama, los tres usan tu modelo de Ollama.

**Laya, en pruebas.** Es un modelo pequeño que corre en tu gráfica y decide lo más sencillo nada más oír la palabra que lo aclara: volumen, música, temporizadores, abrir o cerrar una app, y poner a un lado, maximizar o pasar a la otra pantalla la ventana que nombres o la que tengas delante. En una RTX 3080 Ti tarda 5 ms por palabra.

- Se descarga aparte (411 MB) en Ajustes > Claude y voz > Preparar la IA, y queda en la carpeta `laya`, junto a tus ajustes. Lo ejecuta el motor que ya trae Windows 11, sin internet. Si tu gráfica va lenta para ella, no se usa.
- Ocupa unos 350 MB de la memoria de la gráfica mientras conversas. Se cierra al minuto y medio de acabar, y en cuanto algo ocupa la pantalla entera.
- **Para saber si va:** debajo de su interruptor, en Ajustes > Claude y voz, dice si funciona y lo que tarda, o por qué no se usa. En «Preparar la IA» se prueba en el momento. Hablando, di «ponme esto más flojito»: al final del paso tiene que poner «Laya».
- Arranca al pulsar `Win + J` y tarda un par de segundos en estar lista. Si dices algo muy corto nada más pulsar, puede que lo haga antes Haiku; el resultado es el mismo. Con algo a pantalla completa no se abre.
- Se apaga en Ajustes > Claude y voz > «Laya: decidir lo sencillo en tu gráfica». Los tres ayudantes siguen igual con ella o sin ella.

**Quién hace cada cosa.** Cada paso lleva al final el icono y el nombre de quien lo ha hecho: Barra (lo ha entendido ella sola), Laya, Haiku (uno de los que se adelantan) o Claude (el de la conversación). Con Ollama salen «Ayudante» y «Ollama». La respuesta escrita lleva delante el icono de quien contesta.

**Lo que Claude tiene preparado.** Cuando sí le toca, va directo a lo corriente sin mirar antes la ventana: la de una app por su nombre, páginas de la Configuración de Windows y, con el modo libre, pestañas, buscar en la página, zoom y vídeo. «Busca precio en esta página» es un solo paso suyo. Pasan por los mismos permisos que lo demás.

**Corregirle.** Al oír «no», «mejor», «espera» y parecidos, se frena en el acto; al acabar tu frase sigue por donde le digas, sin empezar de cero. «Para» lo deja del todo. Lo que ya estaba hecho se queda. Si solo añades algo, no se frena: lo hace a continuación.

**Terminar.** Di «gracias» o «ya está», pulsa `Esc` u otra vez `Win + J`, o no digas nada: a los 12 segundos de acabar (6 en una llamada) el micro se cierra solo. Una línea en la isla va marcando lo que queda. Si cierras el micro mientras trabaja, acaba lo que estaba haciendo; con `Win + J` vuelves a hablarle sin pararlo.

Mientras el micro está abierto se transcribe todo lo que oiga, también a quien tengas al lado. Claude ignora lo que no parece ir con él, pero ya le ha llegado.

Lo claro lo hace la barra sola, en unas dos décimas (lo que lleva texto libre, algo más de medio segundo): abrir, colocar, volumen, música, modos, plantillas, recordatorios, tareas y temporizadores. También las ventanas, nombrando la app o diciendo «esto»: «pon Discord en pantalla completa», «maximiza Spotify», «tráeme el Discord», «pon Opera delante», «minimiza Discord», «ponme esto a la derecha». «Pantalla completa» llena la pantalla sin tapar la barra; en el navegador es la de verdad (`F11`, o la del vídeo). Y «abre los ajustes de bluetooth», «haz una captura» o «bloquea el PC». Puedes dar el motivo («…que no lo veo»): no lo toma por otro encargo.

Con el modo libre, también esto en la ventana que tengas delante:

| Di | Hace |
|---|---|
| «pantalla completa», «quita la pantalla completa», «adelanta 30 segundos», «siguiente vídeo», «pausa el vídeo», «pon los subtítulos» | El vídeo, en YouTube y otras páginas conocidas |
| «baja un poco la página», «ve al final de la página», «vuelve atrás», «recarga la página» | La página |
| «abre una pestaña nueva», «cierra la pestaña», «siguiente pestaña», «reabre la pestaña cerrada» | Las pestañas |
| «minimiza esta ventana», «maximiza la ventana», «cierra esta ventana» | La ventana |
| «busca recetas de pan en YouTube» | Busca en Google, YouTube, Wikipedia o Maps |

Si algo de eso no le sale, se lo pasa a Claude. Lo demás lo hace Claude, que va por delante: recibe la frase según la dices y la barra retiene lo que pida hasta que haces una pausa. Lo que no tiene vuelta atrás (apagar el PC, colgar, escribir en una app) espera a que acabes la frase.

- **Rápida** usa Haiku 5.5, que suele empezar algo más de un segundo después de tu última palabra. Es también la que más se puede equivocar en lo ambiguo.
- **Con tu modelo** usa el que hayas elegido. En nuestras pruebas, Sonnet 5.6 tarda alrededor de 1,4 segundos en empezar y Opus 5.6, 1,6.

Cada frase son varias peticiones a Claude, así que gasta más de tu plan. Deja además otro Claude Code preparado, que ocupa unos 150 MB de memoria.

### Modo turbo

Para que vaya más rápido y casi no pregunte. Viene apagado; se enciende en Ajustes > Claude y voz > «Permisos» > «Turbo», y sale un rayo junto al icono de Claude mientras trabaja. Vale con y sin el modo libre.

La regla es sencilla: lo que pides con tus palabras ya tiene tu permiso.

| Lo hace sin preguntar | Lo sigue preguntando |
|---|---|
| Enviar mensajes y formularios, aceptar y confirmar | Comprar, pagar, reservar o suscribirse |
| Descargar, cerrar apps, colgar o suspender el PC | Borrar o vaciar, si no se puede recuperar |
| Órdenes corrientes, también las que usan internet o `sudo` | Órdenes que borran, tocan claves o el sistema, o esconden lo que hacen |
| Instalar, publicar, matar programas o apagar el PC (con 30 segundos para cancelarlo), **si se lo has pedido** | Eso mismo, si se le ocurre a Claude |

Si en la misma conversación ha leído una página o un chat, vuelve a preguntar algunas cosas que no le hayas pedido tú, por si ese texto llevaba una trampa. La barra juzga cada orden por sus palabras, y a un script no le mira las tripas: no es una garantía.

Lo que nunca toca, como las contraseñas, sigue sin tocarlo. Piensa que un mensaje enviado no se puede recoger: si no quieres que salga nada sin verlo, déjalo apagado.

### Modo YOLO

El tercer escalón de Ajustes > Claude y voz > «Permisos»: no pregunta nada. Ni comprar, ni borrar sin vuelta atrás, ni órdenes que cambian el sistema. Al encenderlo te lo avisa una vez, y mientras trabaja se ve «YOLO» junto al icono de Claude.

- Si Claude acaba preguntando «¿quieres que…?», la barra le contesta que decida él y siga.
- Tiene instrucciones de no comprar, borrar ni enviar nada que no hayas pedido, pero es una instrucción, no un candado: si te oye mal o una página le engaña, nadie lo frena antes.
- Decir «no» o pulsar Escape lo para al momento. Apagar o reiniciar el PC deja siempre 30 segundos para cancelarlo.
- Las contraseñas, los gestores de contraseñas y las ventanas de seguridad de Windows sigue sin tocarlas.

En Normal y Turbo, si Claude acaba con una pregunta de sí o no, salen los botones; también puedes contestarle de viva voz. Los textos largos se bajan con la rueda del ratón y los botones quedan siempre a la vista.

### Llamadas de Discord

Al entrar en una llamada aparece una isla con el tiempo y tu micro. Al pulsarla se ven los niveles, su volumen y los botones de silenciarte, no oír e ir a Discord.

- **Sin conectar nada,** el silencio lo pone Windows y calla el micro para todos los programas, también para hablarle a la barra. Discord no enseña el icono de micro cerrado. Se quita solo al acabar la llamada o al cerrar Rustydows.
- **Conectada con Discord,** además se ve quién está y quién habla, con su foto, se cambia el volumen de cada persona, se silencia de verdad y se cuelga. Silenciar a alguien solo te afecta a ti. Y mientras le hablas a la barra con `Win + J`, tu micro de Discord se calla solo.
- **En un servidor** salen sus canales de voz con quién hay en cada uno. Pulsa en otro para cambiarte. El candado es que está lleno.
- **En una llamada directa o de grupo** sale su chat de texto. Leerlo pide un permiso más: pulsa «Dar permiso» y acéptalo en Discord, una sola vez.
- **Escribir en ese chat:** Discord no deja que otros programas manden mensajes. Al pulsar Intro, la barra trae un momento la ventana de Discord, lo escribe ahí y vuelve. Si tenías algo a medias en Discord, lo deja como estaba, y también lo que tuvieras copiado. Si cambias de ventana en ese instante, no lo envía y te lo dice.

Discord solo deja hacer eso a una aplicación tuya. Se crea una vez y es gratis: en la isla, «Conectar con Discord»; abre el [portal de Discord](https://discord.com/developers/applications), pulsa New Application, añade `http://localhost` en OAuth2 > Redirects, y copia el Client ID y el Client Secret en la barra. Se guardan cifrados con tu cuenta de Windows en `discord.bin`. Si los publicas por error, cámbialos en el portal con Reset Secret.

### Buscador del centro (Win + Q)

- **Secciones:** Todo, Apps, Ventanas, Archivos, Web y Portapapeles. Se cambia con Tab o con un clic; Mayús + Tab va directo a Portapapeles.
- **Aprende:** lo que más abres sube en la lista, y lo último que elegiste con unas letras sale primero la próxima vez. Se guarda en `uso.json`.
- **Órdenes:** `apagar en 30 min`, `apagar a las 23:30`, `reiniciar`, `cancelar`, `suspender`, `bloquear`, `temporizador 10`, `modo ahorro`, `modo equilibrado`, `modo rendimiento`, `modo jugar` (o el tuyo), `quitar modo`, `volumen 30`, `silencio`, `tarea comprar pan` y `recuérdame llamar a Ana mañana a las 10`. Apagar o reiniciar en el momento pide un segundo Intro. Un apagado programado avisa un minuto antes, y no fuerza el cierre de programas con algo sin guardar.
- **Portapapeles:** los últimos 150 textos y 30 imágenes. Intro lo pega donde estabas, Mayús + Intro solo lo copia, Ctrl + D lo fija para que no caduque y Mayús + Supr lo borra. Se guarda cifrado con tu cuenta de Windows en la carpeta `portapapeles`. No guarda lo que los programas marcan como privado ni lo que sale de gestores de contraseñas conocidos; lo que copie una extensión del navegador no se distingue de un texto normal. Se apaga en Ajustes > Teclado y portapapeles.
- **Moverse:** flechas, Re Pág y Av Pág, o Ctrl + N y Ctrl + P. Intro abre; Esc borra lo escrito y, si no hay nada, cierra.
- **Clic derecho** sobre un resultado, aquí y en el lanzador de la barra (también con la tecla de menú): abrir, ejecutar como administrador, fijar o quitar de la barra, abrir ubicación, copiar la ruta o el enlace, desinstalar (abre Ajustes) y cerrar una ventana. Solo salen las opciones que valen para cada cosa; las apps de la Tienda no tienen ubicación.
- **Archivos:** busca por nombre en todos los discos internos, no por contenido. Se salta lo oculto, `AppData`, las carpetas de Windows y de programas, y las de dependencias como `node_modules`. De cada carpeta de primer nivel de un disco, salvo tu perfil, entran unos 150.000 nombres como mucho. Mayús + Intro lo enseña en su carpeta. La lista de nombres vive en memoria y se rehace al abrir el buscador si tiene más de 10 minutos.
- **Web:** Ctrl + Intro busca en Google lo escrito. Una dirección como `wikipedia.org` se abre tal cual. Delante de la búsqueda valen `g`, `yt`, `wiki`, `maps`, `gh`, `img` y `tr`: `yt gatos` busca en YouTube. Nada de lo que escribes sale del PC hasta que lo abres.
