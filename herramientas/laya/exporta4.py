# Escribe laya.onnx (sin vocabulario, media precisión) y laya.bin (trocear el texto y sus vectores). Sin paquetes de más.
import sys,os,time,re,json,struct
src=open('ensena.py',encoding='utf8').read().split('def main(')[0]; exec(src)
import numpy as np
L=128; D=768; OUT='sale4/'; os.makedirs(OUT,exist_ok=True)
m,tok,cfg=load_checkpoint('modelo'); m.load_state_dict(torch.load('ensenada4.pt',weights_only=True)); m.eval()
def it(t): return encode_item(tok,{'q':Q,'qtype':0,'k':len(CL),'state_ids':encode_text(tok,t,add_special_tokens=False)['input_ids'],'target':[0]*len(CL)},512,256)
a=it('sube el volumen'); PRE=a['ids'][:-4]; MK=a['markers']; EOS=a['ids'][-1]; print('fijo',len(PRE),'opciones',len(MK),CL)
# ── protobuf a mano
def vi(n):
    n&=(1<<64)-1; o=b''
    while True:
        b=n&127; n>>=7
        if n: o+=bytes([b|128])
        else: return o+bytes([b])
F=lambda k,v:(vi(k<<3)+vi(v)) if isinstance(v,int) else vi(k<<3|2)+vi(len(v))+(v if isinstance(v,(bytes,bytearray)) else v.encode())
def attr(n,v):
    if isinstance(v,float): return F(1,n)+vi(2<<3|5)+struct.pack('<f',v)+F(20,1)
    if isinstance(v,int): return F(1,n)+F(3,v)+F(20,2)
    return F(1,n)+b''.join(F(8,x) for x in v)+F(20,7)
TI={np.dtype('float16'):10,np.dtype('float32'):1,np.dtype('int64'):7}
nodes=[]; ini=[]; cnt=[0]; seen={}
def C(x,n=None):
    x=np.ascontiguousarray(x); key=(x.dtype.str,x.shape,x.tobytes()) if x.size<4096 else None
    if key in seen: return seen[key]
    cnt[0]+=1; n=n or f'c{cnt[0]}'; ini.append(b''.join(F(1,int(d)) for d in x.shape)+F(2,TI[x.dtype])+F(8,n)+F(9,x.tobytes()))
    if key: seen[key]=n
    return n
def N(op,ins,o=1,**at):
    outs=[]; 
    for _ in range(o): cnt[0]+=1; outs.append(f't{cnt[0]}')
    nodes.append(b''.join(F(1,i) for i in ins)+b''.join(F(2,x) for x in outs)+F(3,f'n{cnt[0]}')+F(4,op)+b''.join(F(5,attr(k,v)) for k,v in at.items())); return outs[0] if o==1 else outs
h16=lambda t:t.detach().float().numpy().astype(np.float16); I=lambda *v:C(np.array(v,np.int64))
def lin(x,w,b=None): y=N('MatMul',[x,C(h16(w).T)]); return y if b is None else N('Add',[y,C(h16(b))])
def ln(x,l): return N('LayerNormalization',[x,C(h16(l.weight))]+([C(h16(l.bias))] if l.bias is not None else []),axis=-1,epsilon=float(l.eps))
def gelu(x): return N('Mul',[N('Mul',[x,C(np.array(.5,np.float16))]),N('Add',[N('Erf',[N('Mul',[x,C(np.array(2**-.5,np.float16))])]),C(np.array(1,np.float16))])])
def partes(x,n): return N('Split',[x,I(*([D]*n))],n,axis=-1)
H=12; dh=64
def cabezas(x,n=L): return N('Transpose',[N('Reshape',[x,I(1,n,H,dh)])],perm=[0,2,1,3])
def aten(q,k,v,mask,n=L):
    s=N('Mul',[N('MatMul',[q,N('Transpose',[k],perm=[0,1,3,2])]),C(np.array(1/8,np.float16))]); p=N('Softmax',[N('Add',[s,mask])],axis=-1)
    return N('Reshape',[N('Transpose',[N('MatMul',[p,v])],perm=[0,2,1,3]),I(1,n,D)])
x=N('Cast',['entra'],to=10); pad=N('Cast',['tapa'],to=10)
pos=np.arange(L); far=np.where(np.abs(pos[:,None]-pos[None])>m.encoder.config.sliding_window,-6e4,0).astype(np.float16)[None,None]
cerca=N('Min',[pad,C(far)])
inv=1/(160000**(np.arange(0,dh,2)/dh)); fr=np.concatenate([pos[:,None]*inv]*2,-1); cos,sen=(C(f(fr).astype(np.float16)[None,None]) for f in(np.cos,np.sin))
def gira(q):
    a,b=N('Split',[q,I(32,32)],2,axis=-1); return N('Add',[N('Mul',[q,cos]),N('Mul',[N('Concat',[N('Neg',[b]),a],axis=-1),sen])])
e=m.encoder
for k,l in enumerate(e.layers):
    y=x if isinstance(l.attn_norm,torch.nn.Identity) else ln(x,l.attn_norm)
    q,kk,v=(cabezas(z) for z in partes(lin(y,l.attn.Wqkv.weight,l.attn.Wqkv.bias),3))
    x=N('Add',[x,lin(aten(gira(q),gira(kk),v,pad if e.config.layer_types[k]=='full_attention' else cerca),l.attn.Wo.weight,l.attn.Wo.bias)])
    a,g=N('Split',[lin(ln(x,l.mlp_norm),l.mlp.Wi.weight,l.mlp.Wi.bias),I(1152,1152)],2,axis=-1)
    x=N('Add',[x,lin(N('Mul',[gelu(a),g]),l.mlp.Wo.weight,l.mlp.Wo.bias)])
x=N('Add',[ln(x,e.final_norm),C(h16(m.type_emb.weight[0]))])
for l in m.head.layers:
    s=l.self_attn; assert s.num_heads==H; y=ln(x,l.norm1); q,kk,v=(cabezas(z) for z in partes(lin(y,s.in_proj_weight,s.in_proj_bias),3))
    x=N('Add',[x,lin(aten(q,kk,v,pad),s.out_proj.weight,s.out_proj.bias)]); act=l.activation; act=getattr(act,'__name__',str(act)); assert act=='relu',act
    x=N('Add',[x,lin(N('Relu',[lin(ln(x,l.norm2),l.linear1.weight,l.linear1.bias)]),l.linear2.weight,l.linear2.bias)])
s=m.scorer; x=N('Gather',[x,I(*MK)],axis=1); x=lin(gelu(lin(ln(x,s[0]),s[1].weight,s[1].bias)),s[3].weight,s[3].bias)
x=N('Cast',[N('Reshape',[x,I(1,len(MK))])],to=1); nodes.append(F(1,x)+F(2,'sale')+F(3,'fin')+F(4,'Identity'))
io=lambda n,d:F(1,n)+F(2,F(1,F(1,1)+F(2,b''.join(F(1,F(1,k)) for k in d))))
g=b''.join(F(1,n) for n in nodes)+F(2,'laya')+b''.join(F(5,i) for i in ini)+F(11,io('entra',[1,L,D]))+F(11,io('tapa',[1,1,1,L]))+F(12,io('sale',[1,len(MK)]))
open(OUT+'laya.onnx','wb').write(F(1,8)+F(2,'rustydows')+F(7,g)+F(8,F(1,'')+F(2,17))); print('onnx',os.path.getsize(OUT+'laya.onnx')>>20,'MB,',len(nodes),'nodos')
# ── texto
t=json.load(open('modelo/tokenizer/tokenizer.json',encoding='utf8'))['model']; ok=re.compile('^▁?[a-z0-9ñ]+$|^▁$'); V=t['vocab']; P=[k for k in V if ok.match(k)]; ix={k:i for i,k in enumerate(P)}
M=[]
for r,(a,b) in enumerate(t['merges']):
    if a in ix and b in ix and a+b in ix: M.append((ix[a],ix[b],r,ix[a+b]))
M.sort(); ch=sorted((ord(k),i) for k,i in ix.items() if len(k)==1)
E=e.embeddings
emb=lambda ids:E.norm(E.tok_embeddings(torch.tensor(ids))).detach().numpy().astype(np.float16)
with open(OUT+'laya.bin','wb') as f:
    f.write(b'LAYA0001'+struct.pack('<6I',L,len(PRE),len(CL),len(P),len(M),len(ch))); f.write(np.array(ch,np.uint32).tobytes()); f.write(np.array(M,np.uint32).tobytes()); f.write(emb(PRE+[EOS]).tobytes()); f.write(emb([V[k] for k in P]).tobytes())
print('bin',os.path.getsize(OUT+'laya.bin')>>20,'MB, piezas',len(P),'mezclas',len(M),'letras',len(ch))
# ── para comprobarlo: lo que contesta el de verdad
T=[' '.join(w[:j]) for _,w,_ in examen() for j in range(2,len(w)+1)]+[' '.join(fl(x['frase']).split()[:j]) for x in json.load(open('filas.json',encoding='utf8')) for j in range(2,len(x['frase'].split())+1)]
from cortas_datos import NEG,TEST; T+=[' '.join(fl(x).split()) for x in list(NEG)+sorted(TEST)]; T=list(dict.fromkeys(T)); m.half().cuda(); R=[]
for i in T:
    b=collate_items([[it(i)]],tok.pad_token_id)
    with torch.no_grad(): q=m(*(b[k].cuda() for k in('input_ids','attention_mask','marker_pos','marker_mask','qtype')))[0].float().softmax(-1)[0].tolist()
    R.append({'t':i,'n':len(it(i)['ids']),'p':[round(z,5) for z in q]})
json.dump({'cl':CL,'r':R,'frases':[' '.join(w) for _,w,_ in frases()][:1500],'ids':[[P.index(tok.convert_ids_to_tokens(z)) for z in encode_text(tok,' '.join(w),add_special_tokens=False)['input_ids']] for _,w,_ in frases()[:300]]},open(OUT+'prueba.json','w',encoding='utf8'),ensure_ascii=False); print('pruebas',len(R))
