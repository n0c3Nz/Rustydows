# Escribe docs/manual.html y lo imprime a PDF con Edge: python herramientas/manual.py (desde la raíz del repositorio).
# Los textos se cambian aquí, no en el HTML. Al sacar versión, cambia también el número de la portada.
# Cada página tiene un alto fijo y lo que no cabe se corta sin avisar: mira el PDF después.
import os, pathlib, subprocess, tempfile
import re
def k(s): return ''.join(f'<kbd>{x.strip()}</kbd>' for x in s.split('+'))
def filas(v): return '<table>'+''.join(f'<tr><td class="t">{a}</td><td>{b}</td></tr>' for a,b in v)+'</table>'
def fig(n,cap='',c=''): return f'<figure class="{c}"><img src="img/{n}.jpg" alt="{cap}">'+(f'<figcaption>{cap}</figcaption>' if cap else '')+'</figure>'
def card(t,b,c=''): return f'<div class="card {c}"><h3>{t}</h3>{b}</div>'
P=[]
def pag(t,lead,body): P.append((t,lead,body))

pag('Instalar','Un archivo, un botón y listo. No pide permisos de administrador.',f'''
<div class="g2 a"><div class="col">
<div class="card paso"><b>1</b><div><h3>Descarga</h3><p>Entra en <a href="https://github.com/n0c3Nz/Rustydows/releases/latest">github.com/n0c3Nz/Rustydows</a>, abre la última versión y baja <code>Rustydows-Setup.exe</code>.</p></div></div>
<div class="card paso"><b>2</b><div><h3>Instala</h3><p>Ábrelo, elige si quieres que arranque con Windows y pulsa «Instalar».</p></div></div>
<div class="card paso"><b>3</b><div><h3>Pulsa {k('Win+H')}</h3><p>Sale la chuleta con todos los atajos.</p></div></div>
</div>{fig('instalar')}</div>
<div class="card aviso"><h3>Si sale «Windows protegió su PC»</h3><p>El programa no lleva firma de pago y Windows no conoce al autor. Si lo has bajado de la página de arriba, pulsa «Más información» y «Ejecutar de todas formas». Para comprobar el archivo, compara su suma SHA-256 con la de <code>SHA256SUMS.txt</code>, en la misma página:</p><p><code>Get-FileHash .\\Rustydows-Setup.exe</code></p></div>
<div class="g2">{card('Qué necesitas','<p>Windows 11 de 64 bits (x64). Funciona con una pantalla o con varias, cada una con su barra.</p>')}{card('¿Lo instala tu IA?','<p>Pásale el enlace del repositorio. El archivo <code>AGENTS.md</code> le explica cómo descargarlo, comprobarlo e instalarlo.</p>')}</div>''')

pag('La barra','Cada isla es un botón. Al pulsarla se abre su panel, y con Esc se cierra.',f'''
{fig('barra','Lanzador, búsqueda y plantillas con tus apps · lo que suena · red y volumen · hora y avisos','ancha')}
<div class="g2 a">{card('Con el ratón',filas([('Clic en una isla','Abre su panel'),('Arrastrar una isla','Cambia el orden'),('Rueda sobre una app','Volumen de esa app; en Spotify, el del propio Spotify'),('Rueda en el resto','Volumen general'),('Clic derecho en una app','Ventanas, abrir otra, anclar y cerrar'),('Clic central en una app','Abre otra ventana'),('Mantener 3 segundos','Levanta la app para cambiarla de sitio')]))}
<div class="col">{fig('miniaturas','Deja el ratón sobre una app abierta: elige una ventana, ciérrala o ponlas en mosaico')}</div></div>
{card('Vuelve cuando quieras','<p>La barra de Windows solo se oculta mientras Rustydows está abierto. Para salir: clic derecho en la barra &gt; «Cerrar Rustydows y volver a la barra de Windows».</p>')}''')

pag('El día de un vistazo','Música, temporizador, tareas y ajustes rápidos, a una tecla.',f'''
<div class="g2 dia">{fig('dia','Panel del día · '+k('Win+W'),'alta')}{fig('control','Centro de control · '+k('Win+A'),'alta')}</div>
<div class="g3">{card('Tareas','<p>Se añaden y se tachan en el Panel del día. También desde el buscador: <code>tarea comprar pan</code>.</p>')}{card('Notas','<p>'+k('Win+Alt+N')+' Se guardan solas, como archivos de texto en tu carpeta de Rustydows.</p>')}{card('Calculadora','<p>'+k('Win+Alt+C')+' También puedes escribir la cuenta en el buscador: <code>15% de 249</code>.</p>')}</div>''')

pag('Buscar','Apps, ventanas, archivos, web y lo que has copiado, desde el centro de la pantalla.',f'''
<div class="g2">{fig('buscar',k('Win+Q')+' Con el aspecto de cristal')}{fig('clic-derecho','Clic derecho: administrador, fijar, ubicación…')}</div>
<div class="g2 a">{card('Escribe una orden',filas([('<code>apagar en 30 min</code>','Avisa un minuto antes; <code>cancelar</code> lo para'),('<code>temporizador 10</code>','Cuenta atrás en la barra'),('<code>modo jugar</code>','Pone ese modo'),('<code>volumen 30</code>','También <code>silencio</code>'),('<code>recuérdame llamar a Ana mañana a las 10</code>','Lo apunta en el calendario')]))}
{card('Muévete rápido',filas([(k('Tab'),'Cambia de sección'),(k('Ctrl+Intro'),'Busca en Google'),(k('Mayús+Intro'),'Enseña el archivo en su carpeta'),('<code>yt</code> <code>wiki</code> <code>maps</code> <code>gh</code>','Delante, eligen dónde buscar: <code>yt gatos</code>'),('Clic derecho','Más opciones de cada resultado')]))}</div>
{card('Portapapeles','<p>'+k('Mayús+Tab')+' dentro del buscador enseña los últimos 150 textos y 30 imágenes. Intro pega donde estabas y '+k('Ctrl+D')+' fija uno para que no caduque. Se guarda cifrado en tu PC, no recoge lo que los programas marcan como privado y se puede apagar en Ajustes.</p>')}''')

pag('Colocar ventanas','Plantillas para repartir la pantalla, iguales en todas o una distinta en cada una.',f'''
<div class="g2 p"><div class="col">{card('Arrastrando',filas([('Hasta la barra','Salen todas las plantillas; suéltala en una zona'),('Con '+k('Mayús'),'Se ven las zonas en la pantalla'),('Al borde de arriba','Ocupa todo el hueco, sin tapar la barra')]))}
{card('Con el teclado',filas([(k('Win+Ctrl+1…9'),'Aplica esa plantilla'),(k('Win+Ctrl+0'),'Deja las ventanas como estaban'),(k('Win+Alt')+k('← ↑ ↓ →'),'Lleva la ventana a la zona vecina'),(k('Ctrl+Alt+G'),'Mosaico'),(k('Alt+Tab'),'Cambiar de ventana; la X la cierra')]))}
{card('Con varias pantallas','<p>Arriba del panel eliges «Todas» o una pantalla. Con «Todas», la plantilla se aplica en todas a la vez, también con el atajo y el mosaico. Con una elegida, solo en esa.</p>')}</div>{fig('plantillas','Panel de plantillas · '+k('Win+Z'),'alta')}</div>
{fig('soltar','Lleva una ventana a la barra y elige dónde cae','ancha')}''')

pag('Calendario y avisos','Escribe como hablas. Antes de guardar te enseña lo que ha entendido.',f'''
<div class="g2 a"><div>{fig('calendario','Calendario · '+k('Win+Alt+D'))}</div><div>{fig('avisos','Avisos y semana · '+k('Win+N'))}</div></div>
<div class="g2 a">{card('Frases que entiende','<ul><li>en dos semanas canto en el karaoke a las 2</li><li>dentro de 4 días a las 14:00</li><li>el martes de la semana que viene</li><li>a las cinco menos cuarto</li><li>de 5 a 7, durante dos horas</li><li>gimnasio todos los lunes y miércoles a las 7</li><li>alquiler el 1 de cada mes</li></ul>')}
{card('Un detalle con las horas','<p>Sin más pistas, de 1 a 7 es por la tarde. Si quieres la madrugada, escribe la hora con dos cifras (<code>02:30</code>) o añade «de la mañana».</p><p>Al borrar algo que se repite se borra toda la serie.</p>')}</div>''')

pag('Modos','Un clic y el PC se pone como lo quieres para jugar, emitir, estudiar o escuchar música.',f'''
<div class="g2 p">{fig('modo-editar','El lápiz abre el editor de cada modo','alta')}<div class="col">
{card('Qué puede cambiar','<ul><li>Abre tus apps y las pone en su sitio</li><li>Abre las páginas que elijas en cada ventana del navegador</li><li>Una plantilla para cada pantalla</li><li>El fondo y los efectos de la barra</li><li>Si salen los avisos de Rustydows</li><li>El perfil del GoXLR y una lista de Spotify</li></ul>')}
{card('Cómo se crea','<p>Coloca las ventanas a tu gusto, abre el editor y pulsa «Usar lo de ahora». Lo que dejes en «No tocar» se queda como esté.</p>')}
{card('Cómo se cambia','<p>En el Panel del día, la flecha junto al modo los enseña todos.</p>')}
{card('Cómo se quita','<p>Pulsa otra vez el modo que está puesto. Todo vuelve a como estaba; las apps que abrió siguen abiertas.</p>')}
{card('Routing del GoXLR','<p>'+k('Win+Alt+X')+' Une entradas y salidas de sonido desde la barra. GoXLR Utility tiene que estar en marcha, aunque su ventana esté cerrada.</p>')}</div></div>''')

pag('Rutinas y encargos','Lo que haces siempre se aprende una vez. Lo que lleva tiempo se deja encargado.',f'''
<div class="g2 a"><div class="col">{fig('modo-solo','Cuándo se pone solo cada modo')}
{card('Recuerda esto','<p>Deja las ventanas como te gusten y di o escribe en '+k('Win+Q')+' <code>recuerda esto como directo</code>. Guarda las ventanas a la vista, sus páginas, el GoXLR y la lista de Spotify que suena.</p>')}
{card('Que salte solo','<p>En la ficha del modo: al entrar en una llamada, al abrir una app o a una hora. Al colgar o cerrar la app, se quita.</p>')}</div>
<div class="col">{fig('encargos','Cada encargo, con lo que está haciendo')}
{card('Encárgaselo a Claude','<p>«Encárgate de comparar estos tres monitores». Trabaja en su propio navegador, sin tu ratón ni tus sesiones, y te deja una nota con las fuentes. Hasta tres a la vez. Necesita Claude activado (página «Pídeselo a Claude»).</p>')}
{card('Con un juego delante','<p>La barra se esconde del todo y los avisos salen en una burbuja en una esquina. Se elige en Ajustes &gt; Barra y avisos.</p>')}</div></div>''')

fondos=[('montanas','Montañas'),('lago','Lago'),('dunas','Dunas'),('aurora','Aurora'),('seda','Seda'),('relieve','Relieve'),('constelacion','Constelación'),('hilos','Hilos'),('bosque','Bosque')]
pag('A tu gusto','Cada panel puede tener uno de los seis diseños. Todo está en Ajustes: clic derecho en la barra.',f'''
<div class="g3 f">{''.join(fig('fondo-'+a,b) for a,b in fondos)}</div>
<div class="g2 a"><div class="col">{card('Fondos animados','<p>Cambia sus colores, velocidad, cantidad y brillo. Se paran cuando una ventana los tapa y con el ahorro de batería. Tu fondo de Windows sigue debajo, sin tocar.</p>')}
{card('La barra','<p>Ocho colores y uno a medida, sólida o de cristal, con marco de neón, arcoíris, aurora, retro o línea. En reposo puede tener motas, estrellas, ondas y otros efectos suaves.</p>')}</div>
<div class="col">{card('Al ritmo de la música','<p>Ecualizador, ondas, latido, chispas o luces, con el color de la carátula. Escucha lo que suena en el PC; no graba nada.</p>'+fig('ritmo-1','','ancha mini'))}
{card('Efectos de las ventanas','<p>Lámpara, Elástica, Televisor, Píxeles, Glitch, Agujero negro, Fundido suave y Plasma. Se eligen por separado para abrir, minimizar, mover y cerrar.</p>')}</div></div>''')

pag('Háblale a la barra','Mantén Win + J, pide lo que quieras y suelta.',f'''
{fig('hablar')}
<div class="g2 a"><div class="col">{card('Qué le puedes decir','<ul><li>«Abre Discord y Spotify en mosaico en la pantalla dos»</li><li>«Pon la plantilla mitades en todas las pantallas»</li><li>«Pon Discord en pantalla completa», «cierra Steam»</li><li>«Ponme esto a la derecha», «sube Spotify un poco»</li><li>«Pon mi lista de correr», «pon algo de Estopa»</li><li>«Siguiente canción», «silénciame»</li><li>«Avísame en veinte minutos», «pon fondo aurora»</li></ul>')}
{card('Varias de una vez','<p>Únelas con «y»: «modo directo y baja Discord un poco y avísame en veinte minutos». Escritas en Win + Q también valen.</p>')}
{card('Tu voz no sale del PC','<p>Salvo que actives Claude (página siguiente). La entiende el reconocedor de Windows, sin internet. El micrófono solo se abre mientras mantienes la tecla; con un toque corto escucha hasta entenderte. Si has conectado Discord, tu micro de la llamada se calla mientras tanto.</p>')}</div>
<div class="col">{fig('llamada-sala')}{card('En una llamada de Discord','<p>Sale una isla con el tiempo y tu micro. Al abrirla tienes su volumen y botones para silenciarte o dejar de oír. Si la conectas una vez en «Conectar con Discord», ves quién habla, te cambias de canal de voz con un clic y, en las llamadas directas, lees y escribes en su chat.</p>')}</div></div>''')

pag('Pídeselo a Claude','Opcional. Lo que la barra no entiende sola lo resuelve Claude, y ves cada paso.',f'''
{fig('claude')}
<div class="g2 a"><div class="col">{card('Para activarlo','<ul><li>Activa Ajustes &gt; Claude y voz &gt; «Lo que no entienda, pedírselo a la IA»</li><li>«Prepararlo todo» pone lo que falta. Hace falta un plan de pago</li><li>Pide con '+k('Win+J')+' o en '+k('Win+Q')+'</li></ul>')}
{card('Pídeselo a tu manera','<ul><li>«Prepárame la pantalla pequeña para estudiar y pon algo tranquilo»</li><li>«Enséñame cómo cambio el micro»: te señala dónde pulsar</li><li>«Abre el último PDF que me he bajado»</li><li>«¿Qué tengo esta semana?»</li><li>Y corrígele sobre la marcha: «no, mejor a la derecha»</li></ul>')}{card('Actuar mientras hablas','<p>Con Claude activado viene encendido. Hace cada cosa en cuanto la entiende, y puedes corregirte: «abre Spotify y ponlo a la izquierda… no, a la derecha». Cada paso dice quién lo ha hecho. Se cambia en Ajustes &gt; Claude y voz.</p>')}</div>
<div class="col">{card('Tú mandas','<p>'+k('Esc')+' o la X lo paran. Pregunta antes de apagar el PC, colgar o ejecutar un programa. Contesta con el botón o hablando.</p>')}
{card('Modo libre','<p>Otro interruptor, apagado de serie. Con él, Claude ve y maneja el navegador y tus apps: «busca en YouTube cómo hacer pan y pon el primer vídeo». También ejecuta órdenes de terminal. Pregunta antes de enviar, comprar o borrar y no toca contraseñas. Con el <b>modo turbo</b> solo pregunta lo serio, y con el <b>modo YOLO</b> no pregunta nada. Vigílalo mientras trabaja.</p>')}
{card('Qué sale del PC','<p>Tu voz la transcribe Anthropic con tu cuenta, y con ella van nombres de apps, ventanas, agenda, archivos y notas. En modo libre, también lo que se ve en la ventana que usa y lo que sacan las órdenes. Gasta de tu plan. Apagado, no se manda nada. Con un modelo de Ollama, todo menos la voz va a Ollama.</p>')}</div></div>''')

pag('Todos los atajos','También los tienes siempre en la pantalla con Win + H.',f'''
<div class="g2 a"><div class="col">{card('Abrir',filas([(k('Win'),'Buscador de la barra'),(k('Win+S'),'Buscador de la barra'),(k('Win+Q'),'Buscador del centro'),(k('Win+J'),'Hablarle a la barra'),(k('Win+H'),'Chuleta de atajos'),(k('Win+N'),'Avisos y semana'),(k('Win+A'),'Centro de control'),(k('Win+W'),'Panel del día'),(k('Win+B'),'Iconos en segundo plano'),(k('Win+Z'),'Plantillas')]))}
{card('Herramientas',filas([(k('Win+Alt+T'),'Panel del día'),(k('Win+Alt+O'),'Modos'),(k('Win+Alt+N'),'Notas'),(k('Win+Alt+C'),'Calculadora'),(k('Win+Alt+D'),'Calendario'),(k('Win+Alt+M'),'Notificaciones'),(k('Win+Alt+X'),'Routing del GoXLR')]))}
{card('¿Prefieres los de Windows?','<p>Win + N, A, S, Q, H, B y W se devuelven a Windows con un interruptor en Ajustes.</p>')}</div>
<div class="col">{card('Ventanas',filas([(k('Win+Ctrl+1…9'),'Aplicar una plantilla'),(k('Win+Ctrl+0'),'Dejarlas como estaban'),(k('Win')+k('←')+k('→'),'Zona vecina'),(k('Win+↑'),'Maximizar'),(k('Win+↓'),'Restaurar o minimizar'),(k('Win+Alt')+k('← ↑ ↓ →'),'Mover por las zonas y entre pantallas'),(k('Ctrl+Alt+G'),'Mosaico'),(k('Alt+Tab'),'Cambiar de ventana; la X la cierra')]))}
{card('Espacios y sesión',filas([(k('Win+Alt+1…9'),'Abrir un espacio guardado'),(k('Win+Alt+0'),'Recuperar las ventanas de la sesión anterior')]))}
{card('En el buscador',filas([(k('Tab'),'Cambiar de sección'),(k('Ctrl+Intro'),'Buscar en la web'),(k('Mayús+Intro'),'Ver en su carpeta'),(k('Mayús+F10'),'Más opciones')]))}</div></div>''')

pag('Si algo va mal','Y dónde queda cada cosa en tu PC.',f'''
<div class="g2 a"><div class="col">{card('No vuelve la barra de Windows','<p>Un vigilante la devuelve aunque Rustydows se cierre de golpe. Si no aparece, pulsa '+k('Win+R')+', pega esto y dale a Intro:</p><p><code>%LOCALAPPDATA%\\Programs\\<wbr>Rustydows\\<wbr>rustydows.exe --restaurar</code></p>')}
{card('Un atajo no hace nada','<p>Windows no deja que Rustydows reciba teclas mientras la ventana activa es de un programa abierto como administrador. Cambia de ventana y vuelve a probar.</p>')}
{card('Quiero empezar de cero','<p>Cierra Rustydows y borra la carpeta <code>Rustydows</code> de tu usuario.</p>')}
{card('Quiero contarlo','<p>Abre un aviso en <a href="https://github.com/n0c3Nz/Rustydows/issues">la página del proyecto</a>. Si existe <code>errores.txt</code> en esa carpeta, ayuda mucho; léelo antes por si hay algo que no quieras enseñar.</p>')}</div>
<div class="col">{card('Actualizar','<p>La barra te avisa cuando hay versión nueva: pulsa «Actualizar» y se instala sola, con tus ajustes. Para no esperar, pulsa «Buscar actualizaciones» en el Centro de control.</p>')}
{card('Desinstalar','<p>Ajustes de Windows &gt; Aplicaciones &gt; Aplicaciones instaladas &gt; Rustydows. Tus ajustes, notas y tareas se quedan por si vuelves.</p>')}
{card('Tus datos','<p>Todo está en tu PC, en la carpeta <code>Rustydows</code> de tu usuario. No hay cuentas, anuncios ni telemetría. Una vez al día pregunta a GitHub si hay versión nueva; se puede apagar. Lo que buscas en la web solo sale al pulsar Intro, y se abre en tu navegador. Si conectas Discord, habla con el Discord de tu PC y pide a su web el permiso y las fotos.</p>')}
{card('Licencia','<p>MIT: puedes usarlo, cambiarlo y compartirlo. Letra Inter (OFL) e iconos Lucide (ISC). La idea de las islas está inspirada en Refract. Proyecto independiente, sin relación con Refract, Microsoft ni la Rust Foundation.</p>')}</div></div>''')

css='''
@font-face{font-family:Inter;src:url(../assets/fonts/InterVariable.ttf);font-weight:100 900}
@page{size:210mm 297mm;margin:0}
*{box-sizing:border-box;margin:0;padding:0}
html{-webkit-print-color-adjust:exact;print-color-adjust:exact}
body{font:400 10.7pt/1.52 Inter,sans-serif;color:#c9c9d1;background:#08080b}
.pag{width:210mm;height:297mm;padding:17mm 16mm 27mm;position:relative;overflow:hidden;break-after:page;background:radial-gradient(130mm 90mm at 92% -6%,#f7702b38,transparent 70%),radial-gradient(110mm 80mm at -6% 104%,#2ba4f51c,transparent 70%),#08080b;display:flex;flex-direction:column;gap:5mm}
.pag:last-child{break-after:auto}
h1{font:700 27pt/1.1 Inter;color:#fff;letter-spacing:-.022em}
.lead{font-size:11.5pt;line-height:1.45;color:#a4a4ae;margin-top:1.6mm;max-width:172mm}
h3{font:650 11.8pt/1.3 Inter;color:#fff;margin-bottom:1.8mm}
.card{background:#1b1b1f;border-radius:5mm;padding:4.6mm 5mm}
.card p+p{margin-top:1.6mm}
.aviso{background:#f7702b1f;box-shadow:inset 0 0 0 .35mm #f7702b66}
.paso{display:flex;gap:4mm;align-items:flex-start}
.paso>b{flex:none;width:9mm;height:9mm;border-radius:50%;background:#f7702b;color:#0a0a0c;font:700 11pt/9mm Inter;text-align:center}
.g2,.g3{display:grid;gap:4.5mm;grid-template-columns:1fr 1fr}.g3{grid-template-columns:1fr 1fr 1fr}
.g2.p{grid-template-columns:1fr 1.02fr}
.col{display:flex;flex-direction:column;gap:4.5mm}
.a{align-items:start}
figure img{display:block;width:100%;border-radius:5mm}
.g2.dia{grid-template-columns:1.2fr 1fr;align-items:end}
figure.mini{margin-top:2.6mm}figure.mini img{border-radius:3mm}
figcaption{font-size:9.2pt;color:#9a9aa5;margin-top:1.8mm;text-align:center;line-height:1.45}
.f{gap:3mm 3.5mm}.f img{border-radius:3.6mm;aspect-ratio:16/8.4;object-fit:cover}.f figcaption{margin-top:1mm}
table{width:100%;border-collapse:collapse}td{padding:1.15mm 0;vertical-align:top;border-top:.2mm solid #ffffff12}tr:first-child td{border-top:0}
td.t{color:#fff;padding-right:3mm;width:49%}
ul{list-style:none}li{padding:.7mm 0 .7mm 4.4mm;position:relative}li:before{content:"";position:absolute;left:0;top:2.9mm;width:1.7mm;height:1.7mm;border-radius:.6mm;background:#f7702b}
kbd{display:inline-block;font:600 8.8pt/1 Inter;color:#fff;background:#ffffff1c;border-radius:1.5mm;padding:1.15mm 1.8mm;margin-right:.8mm;white-space:nowrap}
code{font:500 9.6pt/1.4 "Cascadia Mono",Consolas,monospace;color:#ffb27d;overflow-wrap:break-word}
a{color:#6cc8ff;text-decoration:none}
.pie{position:absolute;left:0;right:0;bottom:9mm;display:flex;justify-content:center;gap:2mm}
.isla{height:9.4mm;border-radius:4.7mm;background:#000;box-shadow:inset 0 0 0 .25mm #ffffff1f;display:flex;align-items:center;gap:2.4mm;padding:0 4mm;font:600 8.6pt/1 Inter;color:#fff}
.isla img{width:5.4mm;height:5.4mm}.isla span{color:#9a9aa5;font-weight:400}
.isla i{width:1.8mm;height:1.8mm;border-radius:.9mm;background:#ffffff2e;display:block}.isla i.on{width:5mm;background:#f7702b}
.por{background:linear-gradient(158deg,#1d1433 0%,#8a2f3a 42%,#e8703a 76%,#ffc27a 100%);align-items:center;justify-content:flex-start;padding:52mm 16mm 0;gap:0}
.por .ico{width:62mm;height:62mm;filter:drop-shadow(0 8mm 14mm #0007)}
.por h1{font-size:47pt;margin-top:11mm;letter-spacing:-.035em}
.por .lead{color:#ffe6d6;text-align:center;font-size:14pt;margin-top:3mm}
.por .bar{position:absolute;left:14mm;right:14mm;bottom:26mm}.por .bar img{width:100%;display:block}
.por .isla{margin-top:10mm;height:11mm;border-radius:5.5mm;padding:0 5.4mm;font-size:10pt;box-shadow:none}
'''
n=len(P)+1
h=f'<!DOCTYPE html>\n<!-- Manual de Rustydows. Para rehacer el PDF: msedge --headless --no-pdf-header-footer --print-to-pdf=Rustydows-Manual.pdf manual.html -->\n<html lang="es"><head><meta charset="utf-8"><title>Rustydows: manual</title><style>{css}</style></head><body>\n'
h+=f'<section class="pag por"><img class="ico" src="../assets/icono.svg" alt=""><h1>Rustydows</h1><p class="lead">Una barra de tareas para Windows 11<br>hecha de islas que se abren</p><div class="isla">Manual <span>Versión 1.12.0</span></div><div class="bar"><img src="@@BAR@@" alt="La barra de Rustydows"></div></section>\n'
for i,(t,l,b) in enumerate(P):
    dots=''.join(f'<i class="{"on" if j==i else ""}"></i>' for j in range(len(P)))
    h+=f'<section class="pag"><header><h1>{t}</h1><p class="lead">{l}</p></header>{b}<div class="pie"><div class="isla"><img src="../assets/icono.svg" alt="">Rustydows</div><div class="isla">{dots}</div><div class="isla">{t}</div><div class="isla">{i+2}<span>de {n}</span></div></div></section>\n'
h+='</body></html>\n'
open('docs/manual.html','w',encoding='utf-8',newline='\n').write(h.replace('@@BAR@@','img/barra-suelta.png'))

raiz=pathlib.Path('docs').resolve(); edge=os.path.expandvars(r'%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe')
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
    subprocess.run([edge,'--headless=new','--disable-gpu','--no-first-run','--user-data-dir='+t,'--allow-file-access-from-files','--no-pdf-header-footer','--virtual-time-budget=4000',f'--print-to-pdf={raiz/"Rustydows-Manual.pdf"}',(raiz/'manual.html').as_uri()],check=True,capture_output=True)
print('hecho:',(raiz/'Rustydows-Manual.pdf').stat().st_size//1024,'KB')
