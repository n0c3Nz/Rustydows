import re,random,unicodedata,glob,os
from ordenes import OP
CL=[k for k in OP]  # con nada y falta
fl=lambda s:' '.join(re.sub(r'[^a-z0-9ñ ]',' ',''.join(c for c in unicodedata.normalize('NFD',s.lower().replace('ñ','\1')) if unicodedata.category(c)!='Mn').replace('\1','ñ')).split())
def frases():
    out=[]
    for f in sorted(glob.glob('gen/*.txt')):
        k=os.path.basename(f)[:-4].split('__')[0]; seen=set()
        for l in open(f,encoding='utf8').read().splitlines():
            a,_,b=l.partition('|'); A,B=fl(a).split(),fl(b).split(); t=' '.join(A+B)
            if t in seen or len(A)<2: continue
            seen.add(t)
            if k.startswith('nada'):
                if k=='nada1' and not re.search(r'\b(no|ni|nada|deja|tampoco)\b',t): continue
                if k=='nada2' and not re.search(r'\b(si|cuando|luego|despues|mas tarde|antes de|en cuanto|igual)\b',t): continue
                out.append(('nada',A+B,len(A+B)))
            else: out.append((k,A+B,len(A)))
    return out
def examen():
    o=[]
    for l in open('examen.txt',encoding='utf8').read().splitlines():
        k,f=l.split('\t'); a,_,b=f.partition('|'); A,B=fl(a).split(),fl(b).split(); o.append((k,A+B,len(A)))
    return o
def parte():
    F=frases(); ex={' '.join(w) for _,w,_ in examen()}; F=[f for f in F if ' '.join(f[1]) not in ex]; random.Random(3).shuffle(F); n=len(F)//7; return F[n:],F[:n]
def trozos(F,r):
    o=[]
    for k,w,m in F:
        o.append((' '.join(w[:m]),k)); 
        if len(w)>m: o.append((' '.join(w),k)); o.append((' '.join(w[:r.randint(m,len(w))]),k))
        for j in r.sample(range(1,m),min(2,m-1)): o.append((' '.join(w[:j]),'falta'))
        if m>2: o.append((' '.join(w[:m-1]),'falta'))
    return list(dict.fromkeys(o))
def juzga(F,P,u):
    """P[i][j]: probabilidades con las j+2 primeras palabras. Actúa con la primera clase segura."""
    bien=mal=0; ade=[]; err=[]
    for (k,w,m),p in zip(F,P):
        hit=None
        for j,q in enumerate(p):
            c=max(q,key=q.get)
            if c not in('nada','falta') and q[c]>=u: hit=(c,min(j+2,len(w))); break
        if hit is None: continue
        if hit[0]==k: bien+=1; ade.append(len(w)-hit[1])
        else: mal+=1; err.append((k,hit[0],' '.join(w[:hit[1]])))
    return bien,mal,sum(ade)/max(1,len(ade)),err
def informe(n,V,PV,E,PE):
    print('==',n); o=sum(k!='nada' for k,_,_ in E)
    ent=lambda F,P:sum(max(p[-1],key=p[-1].get)==k for (k,_,_),p in zip(F,P))
    print(f'  frase entera: práctica {ent(V,PV)}/{len(V)}, examen {ent(E,PE)}/{len(E)}')
    for u in(.5,.8,.9,.95,.98,.99,.995):
        b,m,a,_=juzga(V,PV,u); B,M,A,err=juzga(E,PE,u); print(f'  umbral {u}: práctica actúa bien {b}, mal {m} de {len(V)} | examen bien {B}/{o}, mal {M}/{len(E)}, le sobraban {A:.1f} palabras')
    print('  fallos con 0.95:',*juzga(E,PE,.95)[3][:14],sep='\n     ')
