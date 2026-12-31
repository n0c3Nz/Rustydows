# Baja ruedas de PyPI o PyTorch con curl y comprueba el sha256 que publica el índice
import sys,json,re,subprocess,hashlib,os,html
d=sys.argv[1]
def curl(u,o=None):
    r=subprocess.run(['curl','-sSL','--fail','--retry','3']+(['-o',o] if o else [])+[u],capture_output=True); 
    if r.returncode: raise SystemExit(f'{u}: {r.stderr.decode()[:200]}')
    return r.stdout
for spec in sys.argv[2:]:
    n,_,v=spec.partition('==')
    if n=='torch':
        t=html.unescape(curl('https://download.pytorch.org/whl/cu126/torch/').decode())
        c=[(m[2],m[0],m[1]) for m in re.findall(r'href="([^"#]+)#sha256=([0-9a-f]+)"[^>]*>([^<]*cp312-cp312-win_amd64\.whl)<',t)]
        c.sort(key=lambda x:[int(y) for y in re.findall(r'\d+',x[0].split('+')[0])]); f,u,h=c[-1]; u=u if u.startswith('http') else 'https://download.pytorch.org'+u
    else:
        j=json.loads(curl(f'https://pypi.org/pypi/{n}/'+(v+'/' if v else '')+'json'))
        w=[x for x in j['urls'] if x['filename'].endswith('.whl') and re.search(r'(none-any|cp312-cp312-win_amd64|cp3\d*-abi3-win_amd64|none-win_amd64|cp311-abi3-win_amd64)\.whl$',x['filename'])]
        x=w[0]; f,u,h=x['filename'],x['url'],x['digests']['sha256']
    o=os.path.join(d,f); curl(u,o); g=hashlib.sha256(open(o,'rb').read()).hexdigest()
    print(f, os.path.getsize(o)//1000,'KB','huella bien' if g==h else 'HUELLA MAL',flush=True)
    if g!=h: os.remove(o); sys.exit(1)
