import sys,os,time,random,json,math
sys.path.insert(0,'rueda/laya'); os.environ.update(HF_HUB_OFFLINE='1',USE_TF='0'); sys.stdout.reconfigure(encoding='utf8')
import torch
from laya.train import load_checkpoint,encode_item
from laya.common import collate_items,encode_text
from datos import *
from cortas_datos import *
from contraste import contraste
CORTO={'sube':'subir volumen','baja':'bajar volumen','silencio':'silencio','pausa':'pausar música','sigue':'seguir música','siguiente':'canción siguiente','anterior':'canción anterior','tempo':'temporizador','abre':'abrir programa','cierra':'cerrar programa','izquierda':'ventana a la izquierda','derecha':'ventana a la derecha','otra':'ventana a otra pantalla','maximiza':'ventana completa','modo':'activar modo','canta':'poner artista','web':'buscar en internet','nota':'apuntar nota','nada':'no pide nada','falta':'frase a medias'}
Q={'t':'choice','ins':'¿Qué le pide el usuario al ordenador?','crit':{CORTO[k]:None for k in CL}}
def main(ep=2,bs=24):
    torch.manual_seed(0); r=random.Random(0); dev=torch.device('cuda'); m,tok,cfg=load_checkpoint('modelo'); m.load_state_dict(torch.load('ensenada2.pt',weights_only=True)); m.to(dev)
    def item(t,k=None): 
        d={'q':Q,'qtype':0,'k':len(CL),'state_ids':encode_text(tok,t,add_special_tokens=False)['input_ids'],'target':[float(c==k) for c in CL]}
        return encode_item(tok,d,512,256)
    T,V=parte(); E=examen(); c=cortas(r); ex={' '.join(w) for _,w,_ in E}|{' '.join(w) for _,w,_ in V}|TEST|{' '.join(fl(x).split()) for x in NEG}; c+=contraste(r,ex); print(len(c),'cortas'); I=[item(t,k) for t,k in trozos(T,r)+trozos_c(c,r)]; print(len(I),'trozos, fichas',len(I[0]['ids']),flush=True)
    for n,p in m.named_parameters():
        if 'tok_embeddings' in n or 'act_head' in n: p.requires_grad_(False)
    g=[{'params':[p for n,p in m.named_parameters() if p.requires_grad and n.startswith('encoder.')],'lr':3e-5},{'params':[p for n,p in m.named_parameters() if p.requires_grad and not n.startswith('encoder.')],'lr':6e-5}]
    op=torch.optim.AdamW(g,weight_decay=.01); N=ep*math.ceil(len(I)/bs); sch=torch.optim.lr_scheduler.LambdaLR(op,lambda s:min(1,(s+1)/40)*max(.02,1-s/N))
    def go(b): 
        with torch.autocast('cuda',torch.bfloat16): return m(*(b[x].to(dev) for x in('input_ids','attention_mask','marker_pos','marker_mask','qtype')))[0].float()
    t=time.time(); m.train()
    for e in range(ep):
        r.shuffle(I); tot=0
        for i in range(0,len(I),bs):
            b=collate_items([I[i:i+bs]],tok.pad_token_id); l=-(b['target'].to(dev)*go(b).log_softmax(-1)).sum(-1).mean(); op.zero_grad(set_to_none=True); l.backward(); torch.nn.utils.clip_grad_norm_([p for x in g for p in x['params']],1.); op.step(); sch.step(); tot+=l.item()*len(b['qtype'])
        print('vuelta',e+1,round(tot/len(I),3),round(time.time()-t),'s',flush=True)
    print('memoria pico',torch.cuda.max_memory_allocated()//2**20,'MB'); m.eval()
    @torch.no_grad()
    def pred(F):
        X=[(i,item(' '.join(w[:j]))) for i,(_,w,_) in enumerate(F) for j in range(2,len(w)+1)]; o=[[] for _ in F]
        for i in range(0,len(X),64):
            for (n,_),q in zip(X[i:i+64],go(collate_items([[x for _,x in X[i:i+64]]],tok.pad_token_id)).softmax(-1).tolist()): o[n].append(dict(zip(CL,q)))
        return o
    PV,PE=pred(V),pred(E); json.dump([PV,PE],open('p_laya4.json','w')); informe('Laya enseñada',V,PV,E,PE)
    x=[item(' '.join(w)) for _,w,_ in E]
    for half in(0,1):
        if half: m.half()
        ts=[]
        for y in x*2:
            b=collate_items([[y]],tok.pad_token_id); a=time.perf_counter(); 
            with torch.no_grad(): go(b).cpu() if not half else m(*(b[k].to(dev) for k in('input_ids','attention_mask','marker_pos','marker_mask','qtype')))[0].cpu()
            ts.append((time.perf_counter()-a)*1000)
        ts=sorted(ts[10:]); print('media precisión' if half else 'normal','ms mediana %.1f p90 %.1f'%(ts[len(ts)//2],ts[int(len(ts)*.9)]))
    torch.save(m.state_dict(),'ensenada4.pt')
main()
