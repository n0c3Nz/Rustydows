# Guía completa de Rustydows

Todo lo que hace la barra, con detalle. Para instalarla, mira el [README](../README.md); para verlo con imágenes, el [manual en PDF](Rustydows-Manual.pdf).

Tus ajustes, tareas y notas están en `%USERPROFILE%\Rustydows`. Borra esa carpeta para empezar de cero.

## Qué hace cada cosa
- **Clic en una isla:** se despliega. **Arrastrar una isla o un icono:** cambia el orden. **Esc:** cierra.
- **Rueda sobre un icono:** volumen de esa app. **Rueda en el resto:** volumen general.
- **Clic derecho en un icono:** ventanas, abrir otra, anclar, cerrar.
- **Ratón sobre una app abierta:** vista previa de sus ventanas para elegir o cerrar (X o botón central). Si tiene varias, también ponerlas en mosaico.
- **Buscador:** apps, archivos, ajustes, cuentas (`15% de 249`) y web.
- **Calendario:** entiende frases normales y enseña al lado lo que ha entendido antes de guardarlo:
  - *Cuándo:* `en dos semanas canto en el karaoke a las 2`, `dentro de 4 días a las 14:00`, `el martes de la semana que viene`, `el 5 del mes que viene`, `a finales de mes`, `este finde`.
  - *Hora:* `a las cinco menos cuarto`, `a las 9 de la noche`, `mañana por la tarde`, `en hora y media`, `de 5 a 7`, `durante dos horas`. Sin más pistas, de 1 a 7 es por la tarde; con dos cifras (`02:30`) o "de la mañana", no.
  - *Repetir:* `gimnasio todos los lunes y miércoles a las 7`, `alquiler el 1 de cada mes`, `cada dos semanas`, `de lunes a viernes`. La X borra toda la serie.

## Actualizaciones
Una vez al día Rustydows pregunta a GitHub si hay una versión nueva; no manda ningún dato. Si la hay, sale un aviso con «Actualizar» y «Luego» (al día siguiente lo recuerda). Al actualizar descarga el instalador, comprueba que coincide con la suma publicada, guarda una copia de tus ajustes en `%USERPROFILE%\Rustydows\copias`, cambia el programa y lo vuelve a abrir. Todo eso está también en Centro de control > Aspecto > Actualizaciones, donde se puede apagar el aviso, y escribiendo `actualizar` en el buscador del centro.

## Colocar ventanas
- **Arrastra una ventana hasta la barra:** aparecen todas las plantillas; suéltala en la zona que quieras.
- **Arrástrala con Mayús:** se ven las zonas de la plantilla activa en toda la pantalla. En el panel puedes hacer que salgan siempre.
- **Llévala al borde de arriba:** ocupa todo el hueco hasta la barra, como ventana normal, sin maximizarse. Al arrastrarla fuera recupera su tamaño; `Win + Ctrl + 0` la devuelve a su sitio.
- **Panel de plantillas:** clic derecho en el tercer icono de la barra, `Win + Alt + Z` o Panel del día > Herramientas > Ventanas. Ahí se aplican, crean, editan y borran (hasta 9), y se ajusta la separación.
- **Con varias pantallas** el panel de plantillas tiene arriba «Todas» y una tarjeta por pantalla. Con «Todas», la plantilla que pulses se aplica en todas a la vez; con una pantalla elegida, solo en esa, así que cada una puede llevar la suya. La elección «Todas» también vale para `Win + Ctrl + número` y para el mosaico. Los modos tienen una plantilla para cada pantalla.
- Cada monitor recuerda su plantilla. Al aplicarla, la ventana activa va a la zona más grande.

- **Organizador de Windows:** mientras Rustydows está abierto no salen su acople a los bordes ni su selector de diseños. Se cambia solo en memoria y vuelve al cerrar Rustydows, también si se cierra a la fuerza. Se puede recuperar con un interruptor en el panel de plantillas.

## Aspecto
Centro de control > Aspecto:
- **Fondo:** ocho colores y uno a medida. **Material:** sólido o cristal (desenfoca lo que hay detrás). **Marco:** neón, arcoíris, aurora, retro o línea.
- **Color de cada marco:** tono, saturación, brillo, opacidad, grosor y velocidad, o que siga al color de acento. El marco de la barra, los efectos de las ventanas y el efecto en reposo tienen cada uno el suyo.
- **Efecto en reposo:** motas, estrellas, constelación, ondas, brillo, respiro o cometa, con cantidad, color, tamaño y velocidad. Apagado de serie.
- **Transición al cambiar de aspecto:** el color, el material o el efecto nuevo nace donde haces clic y se extiende por toda la barra. Suave (de serie), Plasma, Píxeles o Ninguna.
- **Con la música:** ecualizador, ondas (tres cordilleras que suben con graves, medios y agudos), latido (cada golpe recorre la barra desde el centro), chispas (saltan en cada golpe) o luces (paneles que cambian de color), al ritmo de lo que suena y con el color de la carátula o el de acento. Escucha la salida donde suena el reproductor, no graba nada, y para con la música o a pantalla completa. Apagado de serie; también lo pone el modo Música.
- **Efectos de las ventanas** al abrir, minimizar, mover y cerrar, cada uno por separado: Lámpara, Elástica, Televisor, Píxeles, Glitch, Agujero negro, Fundido suave y Plasma. El botón ▶ enseña una muestra.
- Para minimizar y cerrar, Rustydows guarda en memoria la última imagen de la ventana activa y de las dos anteriores. No se escribe en disco ni sale del PC, y no ocurre si esos efectos están en "Las de Windows".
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

Win + N, A, S, Q, H, B y W se pueden devolver a Windows en Aspecto > "Win + N, A, S, Q, H, B y W abren Rustydows".

### Cambiar de sitio las apps

Mantén pulsada una app de la barra 3 segundos: un aro marca la espera y después se levanta y sigue al ratón. Las ancladas se mueven entre las ancladas y ese orden se guarda; las abiertas sin anclar se mueven entre ellas, solo mientras sigan abiertas. Si arrastras antes de los 3 segundos se mueve la isla entera.

### Routing del GoXLR

Panel del día > Herramientas > Routing del GoXLR, o `Win + Alt + X`. Las entradas van arriba y las salidas a la izquierda; cada casilla une o separa las dos. Hace falta que GoXLR Utility esté en marcha, pero su ventana puede estar cerrada. Los cambios se oyen al momento; "Guardar en el perfil" sobrescribe el perfil cargado para que se conserven al apagar. Rustydows habla con el servicio de GoXLR Utility dentro del propio PC.

### Modos

El botón de arriba del Panel del día enseña el modo actual o, si no hay ninguno, el último que usaste: un clic lo pone y otro lo quita. La flecha de al lado despliega todos para cambiar. Un modo pone de golpe su perfil del GoXLR, sus apps ya colocadas, su plantilla, su fondo, los efectos de la barra y si salen los avisos de Rustydows. El lápiz abre la lista para crearlos y editarlos; lo que está en «No tocar» se queda como esté. Pulsar otra vez el que está puesto lo quita y devuelve cada cosa a como estaba, salvo lo que hayas cambiado tú a mano entre medias. Las apps que abre no se cierran. Los avisos propios de Windows no los calla.

**Páginas del navegador:** si entre las ventanas guardadas hay alguna de Opera, Chrome, Edge, Brave, Vivaldi o Firefox, el modo tiene la fila «Páginas del navegador». Cada ventana lleva las suyas (hasta 12): una dirección, una palabra suelta (`twitch` abre `twitch.com`) o una búsqueda. Al poner el modo se abren en una ventana nueva, en el sitio guardado; si la que abrió Rustydows sigue ahí, se usa esa aunque hayas navegado a otra parte. Un navegador sin páginas usa la ventana que haya, como antes.

### Buscador del centro (Win + Q)

- **Secciones:** Todo, Apps, Ventanas, Archivos, Web y Portapapeles. Se cambia con Tab o con un clic; Mayús + Tab va directo a Portapapeles.
- **Aprende:** lo que más abres sube en la lista, y lo último que elegiste con unas letras sale primero la próxima vez. Se guarda en `uso.json`.
- **Órdenes:** `apagar en 30 min`, `apagar a las 23:30`, `reiniciar`, `cancelar`, `suspender`, `bloquear`, `temporizador 10`, `modo ahorro`, `modo equilibrado`, `modo rendimiento`, `modo jugar` (o el tuyo), `quitar modo`, `volumen 30`, `silencio`, `tarea comprar pan` y `recuérdame llamar a Ana mañana a las 10`. Apagar o reiniciar en el momento pide un segundo Intro. Un apagado programado avisa un minuto antes, y no fuerza el cierre de programas con algo sin guardar.
- **Portapapeles:** los últimos 150 textos y 30 imágenes. Intro lo pega donde estabas, Mayús + Intro solo lo copia, Ctrl + D lo fija para que no caduque y Mayús + Supr lo borra. Se guarda cifrado con tu cuenta de Windows en la carpeta `portapapeles`. No guarda lo que los programas marcan como privado ni lo que sale de gestores de contraseñas conocidos; lo que copie una extensión del navegador no se distingue de un texto normal. Se apaga en Aspecto.
- **Moverse:** flechas, Re Pág y Av Pág, o Ctrl + N y Ctrl + P. Intro abre; Esc borra lo escrito y, si no hay nada, cierra.
- **Clic derecho** sobre un resultado, aquí y en el lanzador de la barra (también con la tecla de menú): abrir, ejecutar como administrador, fijar o quitar de la barra, abrir ubicación, copiar la ruta o el enlace, desinstalar (abre Ajustes) y cerrar una ventana. Solo salen las opciones que valen para cada cosa; las apps de la Tienda no tienen ubicación.
- **Archivos:** busca por nombre en todos los discos internos, no por contenido. Se salta lo oculto, `AppData`, las carpetas de Windows y de programas, y las de dependencias como `node_modules`. De cada carpeta de primer nivel de un disco, salvo tu perfil, entran unos 150.000 nombres como mucho. Mayús + Intro lo enseña en su carpeta. La lista de nombres vive en memoria y se rehace al abrir el buscador si tiene más de 10 minutos.
- **Web:** Ctrl + Intro busca en Google lo escrito. Una dirección como `wikipedia.org` se abre tal cual. Delante de la búsqueda valen `g`, `yt`, `wiki`, `maps`, `gh`, `img` y `tr`: `yt gatos` busca en YouTube. Nada de lo que escribes sale del PC hasta que lo abres.
