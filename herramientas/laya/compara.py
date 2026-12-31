import sys; peso=sys.argv[1]
s=open('ensena.py',encoding='utf8').read().split('def main(')[0]; exec(s)
from cortas_datos import NEG
m,tok,cfg=load_checkpoint('modelo'); m.load_state_dict(torch.load(peso,weights_only=True)); m.eval().half().cuda()
def it(t): return encode_item(tok,{'q':Q,'qtype':0,'k':len(CL),'state_ids':encode_text(tok,t,add_special_tokens=False)['input_ids'],'target':[0]*len(CL)},512,256)
@torch.no_grad()
def pred(W):
    X=[(i,it(' '.join(w[:j]))) for i,w in enumerate(W) for j in range(min(2,len(w)),len(w)+1)]; o=[[] for _ in W]
    for i in range(0,len(X),64):
        b=collate_items([[x for _,x in X[i:i+64]]],tok.pad_token_id)
        for (n,_),q in zip(X[i:i+64],m(*(b[k].cuda() for k in('input_ids','attention_mask','marker_pos','marker_mask','qtype')))[0].float().softmax(-1).tolist()): o[n].append(q)
    return o
# Lo que hace sin nombres que falten: la barra solo actúa con estas
AC=['sube','baja','silencio','pausa','sigue','siguiente','anterior','izquierda','derecha','otra','maximiza']
def mira(n,F,ver=99):
    P=pred([w for _,w in F]); 
    for u in(.9,.97,.99):
        ok=mal=0; tot=sum(k in AC for k,_ in F); er=[]; ade=[]
        for (k,w),p in zip(F,P):
            h=next(((CL[max(range(20),key=q.__getitem__)],j) for j,q in enumerate(p) if max(q)>=u and CL[max(range(20),key=q.__getitem__)] in AC),None)
            if h and h[0]==k: ok+=1; ade.append(len(p)-1-h[1])
            elif h: mal+=1; er.append(f"{k}→{h[0]}: {' '.join(w[:h[1]+min(2,len(w))])}")
        print(f'{n:9} {u}: bien {ok}/{tot}, mal {mal} de {len(F)}, palabras de ventaja {sum(ade)/max(1,len(ade)):.1f}'+(' | '+'; '.join(er[:ver]) if u==.97 else ''))
C=[(l.split(': ')[0],fl(t).split()) for l in open('cortas.py',encoding='utf8').read().split("C='''")[1].split("'''")[0].split('\n') for t in l.split(': ')[1].split('|')]
print('=====',peso); mira('cortas',C); mira('sin orden',[('nada',fl(t).split()) for t in NEG]); mira('examen',[(k,w) for k,w,_ in examen()]); mira('práctica',[(k,w) for k,w,_ in parte()[1]],8)
