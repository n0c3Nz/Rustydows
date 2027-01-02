# Windows + J por dentro

Qué pasa desde que se pulsa la tecla hasta que se hace lo que se ha pedido, quién decide cada cosa y cuánto tarda. Para saber qué se le puede decir, mira la [guía](GUIA.md#conversación-actúa-mientras-hablas).

![Diagrama de flujo de Windows + J](img/win-j.svg)

El dibujo sale de [`herramientas/diagrama.py`](../herramientas/diagrama.py): si cambia el proceso, cámbialo ahí. [Cómo era antes](img/win-j-antes.svg) de tener a Laya y a los ayudantes.

## Quién hace qué

La idea de fondo: **Claude es el último recurso.** Todo lo que se pueda entender en el PC se entiende en el PC, porque una vuelta a un modelo por internet cuesta alrededor de un segundo.

| | Quién | Cuándo actúa | Tarda | Dónde |
|---|---|---|---|---|
| 1 | **La barra** | Entiende la frase con su gramática | ~0,2 s tras la última palabra; 0,6 s con texto libre; 0,7 s para cerrar algo | `directo.rs`, `habla.rs`, `llano.rs`, `gesto.rs` |
| 2 | **Laya**, en la gráfica | Reconoce de qué va la frase al 97 % o más y la barra sabe poner la app o el número | 5 ms por palabra, ~20 ms hasta hacerlo | `laya.rs` |
| 3 | **Tres Haiku** | Dos proponen lo mismo, o la orden ya está dicha entera | 0,23 s de media, a veces antes de acabar la frase | `carril.rs` |
| 4 | **El Claude elegido** | Lo demás, y repasa lo que hayan hecho los otros | 1,2 s con Haiku, 1,4 s con Sonnet, 1,6 s con Opus, y ~1 s más por cada vuelta | `ia.rs`, `manos.rs`, `corre.rs` |

Los tiempos cuentan desde la última palabra. Escuchan todos a la vez; el orden es el de preferencia. Laya, los ayudantes y el propio Claude se apagan por separado en Ajustes > Claude y voz.

## Paso a paso

Antes de nada, la barra cambia los nombres que haya aprendido: si al abrir una app la persona corrigió («no, el otro»), ese nombre pasa a ser el de la otra (`apodos.rs`, `Voc::new`). Vale también para Laya, los Haiku y Claude. No aprende si solo cambia de idea («no, mejor Spotify»).

1. **Se pulsa la tecla.** `hook.rs` la coge, `app.rs` abre la isla, y si hay llamada de Discord conectada se calla su micro. A la vez se le cuenta a Claude qué ventanas y apps hay (con el modo libre, también lo que se ve en la de delante), para ahorrarle una vuelta.
2. **Dictado.** Sin Claude escucha el reconocedor de Windows (`voz.rs`). Con Claude, una sesión interactiva de Claude Code en una consola sin ventana (`oreja.rs`, `consola.rs`): la barra hace de su tecla de dictado y lee lo que va apareciendo en su casilla. Si al pulsar la tecla aún está arrancando, la isla dice «Un momento, ya casi puedo oírte…» y el micro se abre en cuanto puede (`App::espera`). Solo si pasan 7 segundos, o no va a llegar, escucha Windows, y entonces solo las órdenes de la gramática: su dictado libre se inventa demasiado.
   Al cambiar de modelo o de permisos hay que abrir otra sesión. La de antes sigue oyendo mientras tanto y se cambian al callarse (`oreja::toca`, `Toca::Releva`); una petición escrita en ese rato espera a la nueva.
3. **Cada 0,03 s la barra repasa lo oído** (`Vivo::next`). Parte la frase en órdenes y decide si cada una está completa. Lo que no entiende se lo cede a Claude tras 450 ms de silencio, o 1.200 ms si la frase está claramente a medias («pon esto…»).
4. **Laya lee lo mismo** (`App::read`) si la barra no lo entiende. Solo dice una de veinte clases (`CLASES`); el nombre de la app o los minutos los pone la barra (`laya::haz`). Si la frase nombra otra cosa, no actúa (`ajena`), y para cerrar y poner alarmas espera al final (`espera`).
5. **Los tres Haiku** reciben la frase a trozos cada vez más largos. Sus funciones no hacen nada: solo proponen. `elige` decide si fiarse, y solo adelanta lo fácil de deshacer.
6. **Claude va leyendo la frase según crece.** Lo que pide se retiene hasta una pausa (`ia::whole` dice cuánto debe esperar cada función). `ia::sure` decide si hay que pedir permiso.
7. **Se hace y se apunta quién ha sido** (`ia::De`): Barra, Laya, Haiku o Claude. Cualquier cosa nueva que actúe tiene que decir quién es (`Charla::by`, `by_claude`, `mine`).
8. **El micro sigue abierto.** «No», «mejor» o «espera» frenan en el acto (`corrige`); «para» lo cancela (`basta`); «gracias» lo cierra (`adios`), igual que 12 s de silencio.

### Para que no oiga lo que nadie ha dicho

Con un teclado o una canción de fondo, el dictado saca palabras. `voz.rs` abre el micro a la vez que Claude y mide dos cosas, sin guardar el sonido:

- **Si hay una voz** (`Voces`): busca algo que se repita entre 80 y 400 veces por segundo. En las pruebas, teclado, golpes, soplido y ventilador dieron 25 ms de voz como mucho en seis segundos; las frases, más de 100 ms por palabra.
- **Si es la de los altavoces** (`eco`): compara los subes y bajas del micro con los de la salida de sonido. Un vídeo por los altavoces se parece en 0,69 a 0,93; quien habla con auriculares, en menos de 0,3. El corte está en 0,72 (`ECO`).

`voz::fantasma(palabras, ms)` contesta si esas palabras pudieron decirse. Pide solo 30 ms de voz por palabra, a propósito: es peor no oír a alguien que dejar pasar un ruido. Si no pudieron, `oreja.rs` las tira y vacía la casilla (`Ev::Falsa`). Y si Claude dice que no ha oído palabras (`Ev::Mudo`), ya no se le pasa el mismo ruido a Windows.

Está medido con una voz sintética y con ruidos hechos a propósito, no con micros de verdad. Si a alguien le faltan palabras, lo primero es mirar en `oido.txt` si pone «nadie lo ha dicho».

### Para que no se haga dos veces

- `gone` guarda lo ya hecho en la frase; `carril::hecho` y `casi` miran si algo nuevo es lo mismo.
- `App::twice` frena a Claude cuando repite lo que acaba de hacer la barra, salvo que se diga «más», «otra» o un número. Con el micro ya cerrado, lo hace `App::antes`. Las dos usan `carril::repite`.
- La misma app en otra pantalla que nadie ha nombrado también es repetir (`carril::de_mas`).
- Una frase que acaba en «en», «al» o «hacia» no se le manda a nadie hasta que siga o pasen los 1.200 ms (`medias`): lo que falta se lo inventan.
- Si se le mandó media frase a Claude y la barra acaba haciéndola entera, se le corta (`Directo::sobra`). Antes seguía con el micro cerrado: la barra ponía Opera en una pantalla y él, después, en la otra.
- Si una frase con pausas ya se había cedido a Claude y al completarse la entiende la barra, la hace ella (`directo::junta`).

### Los tiempos de espera

| Constante | ms | Para qué |
|---|---|---|
| `YA` | 180 | Orden clara y fácil de deshacer |
| `PASA` | 450 | Dar la frase por acabada |
| `BUSCA` | 600 | Lo que lleva texto libre: buscar, apuntar, recordar |
| `CIERRA` | 700 | Cerrar algo, por si detrás viene un «no» |
| `MEDIAS` | 1.200 | La frase está a medias |

Están en `src/directo.rs`. La gente hace pausas de 300 a 500 ms entre palabras: **no los bajes sin probar con pausas**.

## Lo que Claude tiene a mano

Las funciones están en `ia::tools`, se leen en `ia::read` y se cumplen en `App::ia_do` y `App::call`. Le llegan por MCP a través de una tubería con nombre (`--manos`). Las que más ahorran:

- **`ventana`**: maximizar, restaurar, pantalla completa y demás, por el nombre de la app, sin pedir antes la lista.
- **`ajuste`**: 21 páginas de la Configuración de Windows (`llano::AJUSTES`).
- **`atajo`**: 26 combinaciones con nombre (`llano::ATAJOS`), con texto detrás si hace falta. «Busca precio en esta página» es una sola llamada. `ia::pasos` la reparte en pasos sueltos que pasan por los mismos permisos.
- **`indicar`**: enseñar sin tocar. Señala algo de la ventana (con el modo libre) o pone un cuadro suelto. Lo dibuja `guia.rs`.

Cuando alguien pide que le enseñen («enséñame cómo…», «guíame», «¿dónde se cambia…?»), la barra se lo recuerda a Claude en el mismo mensaje (`guia::recuerda`). Con las instrucciones solas no bastaba: Haiku a veces contestaba de memoria («pulsa Ctrl+S») sin mirar la ventana. Hasta cinco minutos después de señalar algo, «siguiente», «ya está» y parecidas son el paso siguiente (`guia::sigue`) y van a Claude; si no, «siguiente» es la canción y «ya está» cierra el micro.

Mientras hay algo señalado, la barra mira cada 60 ms si se ha pulsado (`App::guia_mira`, `Guia::mira`). Al acertar espera 0,6 s, mira la ventana y se lo manda todo junto a Claude con `[Guía]` (`guia::cuenta`): así se ahorra el «mirar» y el paso siguiente sale en 1,5 s, o en 3,3 s si el micro ya estaba cerrado. Si se pulsa otra cosa del mismo programa, primero comprueba ella sola si lo señalado sigue a la vista; solo si ya no está avisa a Claude. El nombre del botón pulsado no pasa por `manos::said`: no lo ha dicho la persona y no puede valer como permiso.

No hay una función genérica para mandar varios pasos juntos, y es a propósito: varias llamadas en una misma respuesta ya van seguidas, y así la primera empieza antes.

## Añadir una frase que hoy acaba en Claude

1. Apúntala en [`pruebas/frases.txt`](../pruebas/frases.txt) con lo que debería pasar.
2. Enséñasela a la barra: `llano.rs` si es de ventanas, sonido o ajustes; `gesto.rs` si es de lo que hay delante; `habla.rs` si es otra orden. Añade también una frase trampa («no pongas…», «ayer puse…»).
3. Pasa `.\herramientas\cobertura.ps1`. Hoy da **barra 106, Laya 11, Claude 18**. De esas 18, 16 van a Claude a propósito; las otras dos son «no se oye nada, súbelo» y «no oigo a Discord, súbelo».
4. Pruébala con pausas: `.\herramientas\conversa.ps1 "|1600 Pon |380 esto |300 en |60 pantalla |450 completa."`

Si alguien dice que con su voz no va, mira `%USERPROFILE%\Rustydows\oido.txt`: guarda cuándo llegó cada trozo de la última frase y qué entendió Laya. Lleva lo que esa persona ha dicho: no lo copies a ningún sitio público.

## Laya

[Laya](https://huggingface.co/convaiinnovations/laya-multilingual) es un modelo pequeño que clasifica frases. La versión para Mac que dio la idea es [laya-mlx](https://github.com/mizorewww/laya-mlx). Aquí corre con Windows ML en un proceso aparte (`--laya`) que se cierra al minuto y medio de acabar, o en cuanto algo ocupa la pantalla entera. Cómo se enseña y se exporta, en [`herramientas/laya`](../herramientas/laya/README.md).

**Lo que consume**, en una RTX 3080 Ti y dentro de la barra: ~350 MB de gráfica y ~10 MB de memoria mientras se conversa, y nada el resto del tiempo. El consumo en vatios quedó tapado por lo que ya estaba en marcha.

**Lo que mejora.** Repitiendo 69 grabaciones de quince frases, de media (medido antes de enseñarle las frases cortas):

| | Actúa, contando desde la última palabra |
|---|---|
| Sin Laya | 0,23 s después |
| Laya prudente (dos palabras seguidas al 90 %) | 0,04 s después |
| Laya lanzada (una palabra al 97 %), que es como está puesta | 0,40 s antes |

**Lo que falla.** En el examen, la de hoy hace 36 de 37 órdenes con 1 fallo en 79 frases, y acierta 17 de 39 cortas. Con más frases se equivoca menos: de 22 fallos en 489 con 500 frases a 7 con 2.939.

**Lo que no se sabe.** Todo está medido con frases escritas y dictado simulado, no con voz real, ni en un juego que llene la gráfica.

## Lo que se ha probado y no compensa

- **Esperar al final de la frase** para mandársela a Claude una sola vez: es más lento que ir mandándola según crece.
- **Laya como segundo voto** de los ayudantes: casi no adelanta, porque su propuesta es la que llega tarde.
- **Un modelo local grande** (LM Studio): descartado. No se quiere una IA local que se note.
- **Fiarse de una sola propuesta temprana**, o de un nivel de volumen que nadie ha dicho: se equivoca.
