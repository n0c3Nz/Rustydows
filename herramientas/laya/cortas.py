exec(open('exporta4.py',encoding='utf8').read().split('# ── protobuf')[0].replace("print('fijo'","0 and print('fijo'"))
m.half().cuda()
def q(t):
    b=collate_items([[it(t)]],tok.pad_token_id)
    with torch.no_grad(): p=m(*(b[k].cuda() for k in('input_ids','attention_mask','marker_pos','marker_mask','qtype')))[0].float().softmax(-1)[0]
    return CL[p.argmax()],p.max().item()
C='''baja: ponlo más flojito|más flojito|que suene menos|esto está muy alto|me revienta los oídos|bájale un poco
sube: no se oye nada|dale caña|más fuerte|ponlo más alto|que suene más
pausa: deja de sonar|corta la música|quita la música|para eso|que pare la música|para la canción
sigue: vuelve a poner la música|que siga la música|dale al play
siguiente: pasa de esta|ponme otra|esta no me gusta|salta esta|cambia de canción
anterior: pon la de antes|vuelve a la de antes
silencio: calla eso|que no suene nada|quita el sonido
izquierda: ponme el Discord a un lado, el izquierdo|el Spotify a la izquierda|échame el Opera hacia la izquierda
derecha: el Discord al lado derecho|mándame el Spotify a la derecha
maximiza: el Opera a lo grande|ponme el Discord que ocupe todo
otra: llévate el Spotify a la otra pantalla|pásame el Discord al otro monitor'''
n=ok=mal=0
for l in C.split('\n'):
    c,v=l.split(': ')
    for t in v.split('|'):
        a,p=q(' '.join(fl(t).split())); n+=1; hace=p>=.97 and a not in('falta','nada'); ok+=hace and a==c; mal+=hace and a!=c
        print(('BIEN ' if hace and a==c else 'MAL  ' if hace else 'calla'),c,'·',t,'→',a,round(p,2))
print(n,'cortas: acierta',ok,'se equivoca',mal,'calla',n-ok-mal)
import collections; k=collections.Counter()
for c,w,_ in examen():
    if c in ('nada','falta'): continue
    a=[q(' '.join(w[:j])) for j in range(2,len(w)+1)]; h=next((x for x,p in a if p>=.97 and x not in('falta','nada')),None); k[('≤4' if len(w)<=4 else '>4')+(' bien' if h==c else ' mal' if h else ' calla')]+=1
print('examen por palabras',dict(k))
