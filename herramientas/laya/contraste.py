import random
from datos import fl
# Lo que se parece a una orden sencilla y no lo es
ART='Estopa|Queen|Bad Bunny|Aitana|Melendi|Shakira|Sabina|Extremoduro|Coldplay|Metallica|Vetusta Morla|Fito|Mecano|Camarón|C Tangana|Morad|Daft Punk|Eminem|Héroes del Silencio|Leiva|Amaral|jazz|rock|flamenco|techno|música clásica|reggaeton|Mozart'.split('|')
CAN='ponme una de {a}|pon una de {a}|pon algo de {a}|ponme algo de {a}|ponme a {a}|pon a {a}|quiero oír {a}|quiero escuchar {a}|quiero escuchar algo de {a}|me apetece {a}|me apetece oír {a}|ponme la última de {a}|pon la nueva de {a}|ponme otra de {a}|otra de {a}|ponme música de {a}|pon música de {a}|ponme la mejor de {a}|venga ponme {a}|ponme esa de {a}|ponme un poco de {a}|que suene {a}|que suene algo de {a}|búscame una de {a} y ponla'.split('|')
APP='Spotify|Discord|Chrome|Opera|Steam|Word|Excel|WhatsApp|terminal|navegador|OBS|Telegram|Firefox'.split('|')
NAP='antes tenía el {a} a la derecha|antes tenía el {a} en grande|ayer puse el {a} a la izquierda|el {a} ya está a la izquierda|el {a} ya está a la derecha|el {a} ya está en la otra pantalla|tengo el {a} en la otra pantalla|tengo el {a} a la derecha|no muevas el {a}|no toques el {a}|no pongas el {a} a la derecha|no maximices el {a}|el {a} se abre solo|el {a} va lento|el {a} no me va|me gusta el {a} a la derecha|siempre dejo el {a} a la izquierda|el {a} me sale en grande solo|el {a} se me pone a la izquierda siempre|qué raro el {a}'.split('|')
NAD='todavía no pares la música|no pares la música|no quites la música|no me quites la música|aún no la pauses|no la pares todavía|no cambies de canción|no pases la canción|no bajes el volumen|no lo bajes|no subas el volumen|no lo subas más|no lo silencies|no hace falta que lo bajes|no hace falta subirlo|antes estaba más alto|antes se oía mejor|ayer se oía muy bajo|el volumen está bien|así de volumen está bien|la música está bien|la música está bien así|esa canción la conozco|esa canción es de mi padre|la siguiente canción es mejor|luego paso a la siguiente|luego la pauso|luego lo bajo|ya lo he bajado|ya lo he subido yo|ya la he parado|ya he pasado de canción|la música se ha parado sola|se ha parado la música|si suena muy alto te aviso|si te molesta la bajo|cuando acabe la paras|cuando acabe esta canción|qué volumen tenía antes|cómo se llama esta canción|de quién es esta canción|quién canta esto|sube tú primero|sube tú si quieres|baja tú que yo no puedo|baja tú primero|sube a la azotea|baja al garaje|subo en un minuto|bajo en un minuto|pasa tú primero|pasa tú que eres mayor|para tú de hablar|para mañana mejor|calla que no oigo|cállate ya hombre'.split('|')
CIE='apaga el {a}|apágame el {a}|para el {a}|quita el {a} ya|cierra el {a} ya|quítame el {a} de ahí|echa el cierre al {a}|fuera el {a}'.split('|')
SIL='quita el sonido de aquí|quita el sonido ya|quita todo ruido'.split('|')
def contraste(r,fuera):
    o=[('canta',t.replace('{a}',a)) for t in CAN for a in r.sample(ART,5)]+[('nada',t.replace('{a}',a)) for t in NAP for a in r.sample(APP,3)]+[('nada',t) for t in NAD]+[('nada',p+t) for t in NAD for p in r.sample(['oye ','no espera ','bueno ','ya ya ','mira '],1)]+[('cierra',t.replace('{a}',a)) for t in CIE for a in r.sample(APP,4)]+[('silencio',t) for t in SIL]
    s={}
    for k,t in o:
        w=fl(t).split(); t=' '.join(w)
        if t not in fuera: s[t]=(k,w,len(w))
    return list(s.values())
