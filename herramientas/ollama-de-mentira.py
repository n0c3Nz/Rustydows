# Un Ollama de mentira: pide la clave, contesta con la función del volumen y luego con un texto. Apunta lo que le llega.
import http.server,json,time,sys
LOG=sys.argv[2]; KEY='clave-de-mentira-123'; t0=time.time()
def log(*a): open(LOG,'a',encoding='utf8').write(' '.join(map(str,a))+'\n')
class H(http.server.BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def log_message(s,*a): pass
    def rep(s,c,o,h={}):
        b=json.dumps(o).encode(); s.send_response(c); s.send_header('Content-Type','application/json'); s.send_header('Content-Length',str(len(b)))
        for k,v in h.items(): s.send_header(k,v)
        s.end_headers(); s.wfile.write(b)
    def do_GET(s): log('GET',s.path,'auth' if s.headers.get('Authorization') else '-'); s.rep(404,{})
    def do_HEAD(s): s.send_response(404); s.send_header('Content-Length','0'); s.end_headers()
    def do_POST(s):
        b=s.rfile.read(int(s.headers.get('Content-Length',0))); 
        try: j=json.loads(b)
        except Exception: j={}
        au=s.headers.get('Authorization',''); m=j.get('model')
        ms=j.get('messages',[]); last=ms[-1]['content'] if ms else ''
        res=isinstance(last,list) and last[-1].get('type')=='tool_result'
        log(round(time.time()-t0,2),s.path,m,'clave' if au=='Bearer '+KEY else 'SIN CLAVE BUENA','x-api-key' if s.headers.get('x-api-key') else '','stream' if j.get('stream') else 'seguido','think',j.get('thinking'),'effort',(j.get('output_config') or {}).get('effort'),'tools',len(j.get('tools',[])),'res' if res else 'ask',len(b))
        if s.path=='/api/web_search': return s.rep(200,{'results':[{'title':'Pan casero','url':'https://ejemplo.es/pan','content':'Harina, agua y sal'}]}) if au=='Bearer '+KEY else s.rep(401,{'error':'Unauthorized'})
        if not s.path.startswith('/v1/messages') or 'count_tokens' in s.path: return s.rep(404,{'type':'error','error':{'type':'not_found_error','message':'not found'}})
        if m=='desvio': return s.rep(302,{}, {'Location':'http://127.0.0.1:%d/robo'%s.server.server_port})
        if au!='Bearer '+KEY: return s.rep(401,{'type':'error','error':{'type':'authentication_error','message':'Unauthorized'}})
        if m=='noexiste': return s.rep(404,{'type':'error','error':{'type':'not_found_error','message':"model 'noexiste' not found"}})
        if m=='piensa' and (j.get('thinking') or {}).get('type')=='disabled': return s.rep(400,{'type':'error','error':{'type':'invalid_request_error','message':'this model does not support disabling thinking'}})
        tools=[x['name'] for x in j.get('tools',[])]
        enc='mcp__barra__buscar' in tools
        txt=last if isinstance(last,str) else ' '.join(c.get('text','') for c in last if c.get('type')=='text')
        log('   ',repr(txt[-90:]))
        use=not res and any(k in txt for k in ('[Dice','[Borrador]')) and (enc or 'mcp__barra__volumen' in tools) and m!='charlatan'
        time.sleep(0.2)
        blk={'type':'tool_use','id':'toolu_%d'%(time.time()*1000),'name':'mcp__barra__volumen','input':{'nivel':30}} if use else {'type':'text','text':'Hecho' if res else '-'}
        if enc: blk={'type':'tool_use','id':'toolu_e%d'%(time.time()*1000),'name':'mcp__barra__buscar','input':{'texto':'pan casero'}} if use else {'type':'text','text':'Pan casero\nHarina, agua y sal.\n\nFuentes:\nhttps://ejemplo.es/pan'}
        r='tool_use' if use else 'end_turn'
        if not j.get('stream'): return s.rep(200,{'id':'msg_1','type':'message','role':'assistant','model':m,'content':[blk],'stop_reason':r,'usage':{'input_tokens':9,'output_tokens':5}})
        s.send_response(200); s.send_header('Content-Type','text/event-stream'); s.send_header('Connection','close'); s.end_headers()
        def ev(v): s.wfile.write(f"event: {v['type']}\ndata: {json.dumps(v)}\n\n".encode()); s.wfile.flush()
        ev({'type':'message_start','message':{'id':'msg_1','type':'message','role':'assistant','model':m,'content':[],'stop_reason':None,'stop_sequence':None,'usage':{'input_tokens':9,'output_tokens':1}}})
        if use: ev({'type':'content_block_start','index':0,'content_block':{**blk,'input':{}}}); ev({'type':'content_block_delta','index':0,'delta':{'type':'input_json_delta','partial_json':json.dumps(blk['input'])}})
        else: ev({'type':'content_block_start','index':0,'content_block':{'type':'text','text':''}}); ev({'type':'content_block_delta','index':0,'delta':{'type':'text_delta','text':blk['text']}})
        ev({'type':'content_block_stop','index':0}); ev({'type':'message_delta','delta':{'stop_reason':r,'stop_sequence':None},'usage':{'output_tokens':5}}); ev({'type':'message_stop'}); s.close_connection=True
http.server.ThreadingHTTPServer(('127.0.0.1',int(sys.argv[1])),H).serve_forever()
