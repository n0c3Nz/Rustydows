# Dibuja los diagramas de Windows + J: python herramientas/diagrama.py (desde la raíz del repositorio).
# Los textos, tiempos y cables se cambian aquí. Sin dependencias. Lo que cuentan está explicado en docs/VOZ.md.
import html, pathlib, re
FONDO, TINTA, GRIS = '#faf9f5', '#23221f', '#6b6860'
COLOR = dict(tu='#dedbd3', barra='#a9d6a5', laya='#f7d08a', haiku='#cdb8f0', claude='#a6c8f0', hueco='#ffffff')
W, H = 270, 132                                   # tamaño de un bloque

def texto(x, y, t, tam=17, ancla='middle', color=TINTA, peso=400):
    return f'<text x="{x}" y="{y}" font-size="{tam}" text-anchor="{ancla}" fill="{color}" font-weight="{peso}">{html.escape(t)}</text>'

def bloque(x, y, color, lineas, fichero='', w=W, h=H):
    """La primera línea va en negrita, y también las que empiezan por *."""
    o = [f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="{COLOR[color]}" stroke="#00000022"/>']
    y0 = y + h / 2 - (len(lineas) - 1) * 11.5 + 6
    for i, l in enumerate(lineas):
        n = i == 0 or l.startswith('*')
        o.append(texto(x + w / 2, round(y0 + i * 23, 1), l.lstrip('*'), 18 if i == 0 else 16, peso=700 if n else 400))
    if fichero: o.append(texto(x + w / 2, y + h + 18, fichero, 13, color=GRIS))
    return ''.join(o)

def cable(puntos, rotulo='', en=None, discontinuo=False):
    o = f'<polyline points="{" ".join(f"{x},{y}" for x, y in puntos)}" fill="none" stroke="{TINTA}" stroke-width="2" marker-end="url(#p)"' + (' stroke-dasharray="7 5"' if discontinuo else '') + '/>'
    if rotulo:
        x, y = en or ((puntos[0][0] + puntos[1][0]) / 2, (puntos[0][1] + puntos[1][1]) / 2)
        a = len(rotulo) * 6.9 + 10
        o += f'<rect x="{x - a / 2}" y="{y - 12}" width="{a}" height="24" rx="6" fill="{FONDO}"/>' + texto(x, y + 5, rotulo, 14)
    return o

def leyenda(x, y, v):
    o = ''
    for c, t in v:
        o += f'<rect x="{x}" y="{y}" width="20" height="20" rx="6" fill="{COLOR[c]}" stroke="#00000022"/>' + texto(x + 28, y + 15, t, 15, 'start'); x += 44 + len(t) * 8.1
    return o

def guarda(nombre, ancho, alto, titulo, resumen, cosas):
    s = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {ancho} {alto}" width="{ancho}" height="{alto}" font-family="'Segoe UI', Inter, Helvetica, Arial, sans-serif" role="img" aria-labelledby="t d">
<title id="t">{html.escape(titulo)}</title><desc id="d">{html.escape(' '.join(resumen))}</desc>
<defs><marker id="p" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" fill="{TINTA}"/></marker></defs>
<rect width="{ancho}" height="{alto}" fill="{FONDO}"/>
{texto(40, 62, titulo, 34, 'start', peso=600)}
''' + ''.join(texto(40, 94 + i * 24, l, 17, 'start', GRIS) for i, l in enumerate(resumen)) + '\n' + '\n'.join(cosas) + '\n</svg>\n'
    pathlib.Path('docs/img', nombre).write_text(re.sub(r'(\d)\.0(?=[",])', r'\1', s), encoding='utf8', newline='\n')

def ahora():
    A, B, C, D, E = 40, 400, 770, 1140, 1510
    F = [220, 446, 672, 898]                      # una fila por cada quien
    m = lambda y: y + H / 2
    o = [leyenda(40, 144, [('tu', 'Tú'), ('barra', 'La barra, en tu PC'), ('laya', 'Laya, en tu gráfica'), ('haiku', 'Tres Haiku, por internet'), ('claude', 'El Claude que elijas, por internet')])]
    o += [bloque(A, F[0], 'tu', ['Pulsas Windows + J', 'Se abre el micro y tu micro', 'de Discord se calla'], 'hook.rs · app.rs'),
          bloque(A, F[1], 'claude', ['Dictado', 'Tu voz sale por Claude Code', 'y vuelve escrita, palabra', 'a palabra'], 'oreja.rs · consola.rs'),
          bloque(B, F[0], 'barra', ['1. ¿Lo sabe la barra?', 'Lo mira con cada palabra', '*cada 0,03 s'], 'directo.rs · habla.rs · llano.rs · gesto.rs'),
          bloque(B, F[1], 'laya', ['2. ¿Lo reconoce Laya?', 'Dice de qué va la frase', '*5 ms por palabra'], 'laya.rs'),
          bloque(B, F[2], 'haiku', ['3. Tres Haiku a la vez', 'Leen la frase a trozos.', 'Proponen, no tocan nada', '*casi 1 s por respuesta'], 'carril.rs'),
          bloque(B, F[3], 'claude', ['4. Claude', 'Va leyendo lo que falta y', 'repasa lo hecho', '*Haiku 1,2 s · Opus 1,6 s'], 'ia.rs'),
          bloque(C, F[0], 'barra', ['¿Está completa?', 'Si viene un «no» o falta', 'una palabra, espera', '*0,18 a 0,7 s callado'], 'Vivo::next'),
          bloque(C, F[1], 'barra', ['¿Está segura?', 'Al 97 % o más. La barra', 'pone la app o el número'], 'laya::haz'),
          bloque(C, F[2], 'barra', ['¿Se fía?', 'Dos proponen lo mismo, o la', 'orden ya está dicha entera'], 'carril::elige'),
          bloque(C, F[3], 'barra', ['Espera tu pausa', 'Por si dices «no». Lo que no', 'tiene vuelta atrás, al final', '*0,4 a 0,65 s, a la vez'], 'ia::whole · ia::sure'),
          bloque(D, F[0], 'barra', ['Lo hace la barra', 'Apps, ventanas, volumen,', 'música, vídeo, ajustes', '*unos 0,2 s'], 'App::touch'),
          bloque(D, F[1], 'laya', ['Lo hace Laya', 'Volumen, música, ventanas,', 'abrir, cerrar y alarmas', '*unos 20 ms'], 'App::read'),
          bloque(D, F[2], 'haiku', ['Se hace por adelantado', 'Solo lo fácil de deshacer', '*0,23 s de media'], 'App::ahead'),
          bloque(D, F[3], 'claude', ['Lo hace Claude', 'La barra pulsa, escribe o abre', 'por él y le cuenta cómo queda', '*0,2 a 1,1 s cada vez'], 'App::call · manos.rs · corre.rs'),
          bloque(E, F[0], 'tu', ['Hecho', '', 'Cada paso lleva', 'el icono de quien', 'lo ha hecho.', '', 'Si algo ya estaba', 'hecho, no se repite.', '', '*El micro sigue abierto', 'Se cierra con «gracias»,', 'con Esc o a los 12 s', 'de callarte.'], 'ia::De', 250, F[3] + H - F[0])]
    o += [cable([(A + W / 2, F[0] + H + 26), (A + W / 2, F[1])]),
          cable([(A + W, m(F[1]) + 0), (355, m(F[1])), (355, m(F[0])), (B, m(F[0]))])]
    for i, (si, no) in enumerate([('sí', 'no'), ('sí', 'no, o no segura'), ('propone', 'y a la vez'), ('pide', '')]):
        o.append(cable([(B + W, m(F[i])), (C, m(F[i]))], si, (B + W + 44, m(F[i]))) )
        o.append(cable([(C + W, m(F[i])), (D, m(F[i]))], 'sí' if i < 3 else ''))
        o.append(cable([(D + W, m(F[i])), (E, m(F[i]))]))
        if no: o.append(cable([(B + W / 2, F[i] + H + 26), (B + W / 2, F[i + 1])], no, (B + W / 2, F[i] + H + 52)))
    y = F[3] + H + 26
    o.append(cable([(D + W / 2, y), (D + W / 2, y + 34), (B + W / 2, y + 34), (B + W / 2, y)], 'falta algo: otra vuelta, 1 s o más', (C + W / 2, y + 34)))
    o.append(cable([(E + 125, y), (E + 125, y + 84), (A + W / 2, y + 84), (A + W / 2, F[1] + H + 26)], 'otra frase, o «no, así no»: Claude se frena en el acto y sigue por donde le digas', (C + W / 2, y + 84)))
    # A escala: cuánto pasa desde la última palabra
    y0, x0, k = 1210, 400, 620
    o.append(texto(40, y0 + 8, 'A escala, desde tu última palabra', 24, 'start', peso=600))
    o.append(f'<line x1="{x0}" x2="{x0}" y1="{y0 + 30}" y2="{y0 + 262}" stroke="{TINTA}" stroke-width="2"/>')
    for i, (n, t, c, nota) in enumerate([('Barra, orden clara', .2, 'barra', '0,2 s'), ('Haiku adelantado', .23, 'haiku', '0,23 s de media. A veces antes de que acabes la frase'), ('Barra, con texto libre', .6, 'barra', '0,6 s'), ('Barra, cerrar algo', .7, 'barra', '0,7 s'), ('Claude con Haiku', 1.2, 'claude', '1,2 s'), ('Claude con Opus', 1.6, 'claude', '1,6 s')]):
        y = y0 + 36 + i * 38
        o += [texto(x0 - 16, y + 20, n, 16, 'end'), f'<rect x="{x0 + 1}" y="{y}" width="{round(t * k)}" height="28" rx="4" fill="{COLOR[c]}" stroke="#00000022"/>', texto(x0 + t * k + 12, y + 20, nota, 15, 'start', GRIS)]
    guarda('win-j.svg', 1800, 1500, 'Cómo funciona Windows + J',
           ['Los cuatro escuchan a la vez y actúa el primero que lo tiene claro. Claude es el último recurso: de 123 frases de prueba, la barra hace 95, Laya 11 y a Claude le llegan 17.'], o)

def antes():
    X = [40, 370, 700, 1030, 1360]; Y = [210, 460]; m = lambda y: y + H / 2
    o = [leyenda(40, 144, [('tu', 'Tú'), ('barra', 'La barra, en tu PC'), ('claude', 'Anthropic, por internet')]),
         bloque(X[0], Y[0], 'tu', ['Pulsas Windows + J', 'Se abre el micro y tu micro', 'de Discord se calla']), bloque(X[1], Y[0], 'claude', ['Dictado', 'Tu voz sale y vuelve', 'escrita, palabra a palabra']),
         bloque(X[2], Y[0], 'barra', ['¿Lo sabe hacer la barra?', 'Lo repasa con cada palabra', '*cada 0,03 s']), bloque(X[3], Y[0], 'barra', ['Lo hace ella sola', '*Orden clara: 0,2 s', '*Texto libre: 0,6 s', '*Cerrar algo: 0,7 s']),
         bloque(X[4], Y[0], 'tu', ['Hecho', 'Se cierra con «gracias»,', 'Esc o 12 s callado']), bloque(X[0], Y[1], 'barra', ['Se prepara todo', 'Mira tu ventana y le cuenta', 'a Claude qué tienes abierto']),
         bloque(X[2], Y[1], 'claude', ['Claude pide una acción', 'Te va leyendo mientras hablas', '*Haiku 1,2 s, Opus 1,6 s']), bloque(X[3], Y[1], 'barra', ['Espera tu pausa', 'Por si dices «no».', 'A la vez que Claude', '*0,4 a 0,65 s']),
         bloque(X[4], Y[1], 'barra', ['La barra lo hace', 'Pulsa o escribe, y mira', 'cómo ha quedado', '*0,2 a 1,1 s cada vez'])]
    for i in range(4): o.append(cable([(X[i] + W, m(Y[0])), (X[i + 1], m(Y[0]))], 'sí' if i == 2 else ''))
    o += [cable([(X[0] + W / 2, Y[0] + H), (X[0] + W / 2, Y[1])]), cable([(X[0] + W, m(Y[1])), (X[2], m(Y[1]))], 'tu ventana y tus apps'), cable([(X[2] + W / 2, Y[0] + H), (X[2] + W / 2, Y[1])], 'no'),
          cable([(X[2] + W, m(Y[1])), (X[3], m(Y[1]))]), cable([(X[3] + W, m(Y[1])), (X[4], m(Y[1]))]), cable([(X[4] + W / 2, Y[1]), (X[4] + W / 2, Y[0] + H)], 'acabado'),
          cable([(X[4] + W / 2, Y[1] + H), (X[4] + W / 2, Y[1] + H + 46), (X[2] + W / 2, Y[1] + H + 46), (X[2] + W / 2, Y[1] + H)], 'falta algo: otra vuelta, 1 s o más', (X[3] + W / 2, Y[1] + H + 46)),
          cable([(X[4] + W / 2, Y[0]), (X[4] + W / 2, Y[0] - 28), (X[1] + W / 2, Y[0] - 28), (X[1] + W / 2, Y[0])], 'el micro sigue abierto: otra frase o «no, así no»', (X[2] + W / 2, Y[0] - 28))]
    guarda('win-j-antes.svg', 1680, 680, 'Windows + J, antes de Laya y de los ayudantes',
           ['Lo que no sabía la barra iba siempre a Claude. Los tiempos cuentan desde tu última palabra.'], o)

ahora(); antes(); print('docs/img/win-j.svg y docs/img/win-j-antes.svg')
