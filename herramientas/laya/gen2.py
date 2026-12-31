# Ejemplos para enseñar a Laya, escritos por Haiku. No ve el examen.
import subprocess,json,os,sys,concurrent.futures as cf
from ordenes import OP
e={k:v for k,v in os.environ.items() if not k.upper().startswith('CLAUDE') or k=='CLAUDE_CONFIG_DIR'}; e['DISABLE_AUTOUPDATER']='1'
P='''Escribe {n} frases distintas que una persona en España le diría DE VIVA VOZ a su ordenador (dictadas: sin signos de puntuación ni números en cifra). {que}
Varía mucho: verbos, orden de las palabras, muletillas (oye, mira, a ver, porfa), cortas y largas, unas con el motivo detrás («que me duele la cabeza», «porque…», «para…») y otras sin él, unas con el motivo delante. Apps posibles: Opera, Chrome, Discord, Spotify, Steam, la terminal, el explorador, la calculadora, el bloc de notas, OBS, Notion, Word, el correo, WhatsApp, Telegram, Photoshop.
{marca}
Responde solo con las frases, una por línea, sin numerar ni comentar.'''
M='Pon el signo | justo detrás de la palabra con la que la orden queda completa, o sea, cuando ya no hace falta oír más para saber exactamente qué hacer (si falta el lado, los minutos, el nombre o si es más o menos, aún no está completa). El motivo va detrás del |. Si acaba ahí, pon el | al final.'
T=[]
for k,v in OP.items():
    if k in('nada','falta'): continue
    T.append((k,60,f'Todas piden lo mismo: {v}.',M))
N=['Hablan de música, volumen, programas o ventanas pero NO piden nada: cuentan algo que pasó o que hace otra persona, opinan o se quejan.','PROHÍBEN hacer algo con el ordenador: no subas, no cierres, no abras, no toques, no pongas, no quites… de todos los tipos (volumen, música, programas, ventanas, alarmas).','Son CONDICIONALES o para más tarde, así que ahora no hay que hacer nada: si te digo que…, cuando acabe te pido…, luego igual cierro…','Hablan con otra persona que está al lado, por teléfono o con su familia, no con el ordenador; a veces mencionan la música, la pantalla o una alarma.','Son dudas, titubeos o arranques sin orden: espera, a ver, no sé si poner…, estaba pensando en abrir…']
for i,q in enumerate(N): T.append((f'nada{i}',60,q,'No uses el signo |.'))
ES=[('b',' Que sean muy coloquiales y espontáneas, como habla la gente de verdad: con pronombres (ponlo, bájamelo, quítala), sin nombrar siempre el programa, con frases indirectas («necesito…», «quiero…», «me gustaría…», «no me…»), y cada una con un verbo o una construcción diferente.'),('c',' Que cada frase use palabras poco habituales pero naturales, sinónimos y giros distintos entre sí; mezcla frases de tres o cuatro palabras con otras de quince; empieza muchas contando el motivo y deja la orden para el final.')]
T=[(k+'__'+z,n,q+x,m) for k,n,q,m in T for z,x in ES]
def haz(t):
    k,n,q,m=t; f=f'gen/{k}.txt'
    if os.path.exists(f): return k,'ya'
    r=subprocess.run([os.path.expanduser('~/.local/bin/claude.exe'),'-p','--model','claude-haiku-5-5','--tools','','--strict-mcp-config','--setting-sources','','--no-session-persistence','--max-turns','1'],input=P.format(n=n,que=q,marca=m).encode(),capture_output=True,env=e,timeout=90,cwd=os.path.abspath('gen'))
    t=[l.strip(' -•\t').lower() for l in r.stdout.decode('utf8').splitlines() if len(l.split())>1]; open(f,'w',encoding='utf8').write('\n'.join(t)); return k,len(t)
with cf.ThreadPoolExecutor(8) as x:
    for r in x.map(haz,T): print(*r,end='; ',flush=True)
