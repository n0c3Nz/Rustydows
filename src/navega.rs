//! Un navegador propio e invisible para los encargos: perfil vacío, sin sesiones del usuario y manejado por una tubería privada (no abre ningún puerto).
use serde_json::{json, Value};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Pipes::CreatePipe;

type Res<T> = Result<T, String>;
/// Texto de una página que se da de una vez.
const PART: usize = 9000;

pub fn find() -> Option<PathBuf> {
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var_os(v)).map(PathBuf::from).collect();
    [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"].iter().find_map(|p| roots.iter().map(|r| r.join(p)).find(|p| p.is_file()))
}
/// Solo páginas públicas: ni archivos, ni el propio PC, ni la red de casa.
pub fn public(u: &str) -> bool {
    let l = u.trim().to_lowercase();
    let Some(rest) = l.strip_prefix("https://").or_else(|| l.strip_prefix("http://")) else { return false };
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    if host.contains('@') || host.starts_with('[') { return false }
    let host = host.split(':').next().unwrap_or("").trim_end_matches('.');
    // Una dirección en números no hace falta nunca, y así no hay formas raras de escribir la de casa
    let last = host.rsplit('.').next().unwrap_or("");
    host.contains('.') && !last.is_empty() && !last.starts_with(|c: char| c.is_ascii_digit()) && !["local", "localhost", "internal", "lan", "home", "arpa", "test"].contains(&last)
}

pub struct Navega { child: Child, tx: Option<File>, rx: Receiver<Value>, n: u64, ses: String, dir: PathBuf, text: Vec<char>, at: usize }
impl Drop for Navega {
    fn drop(&mut self) {
        // Sin tubería se cierra él solo; si tarda, se le cierra
        self.tx = None;
        let t = Instant::now();
        while t.elapsed().as_millis() < 1500 && self.child.try_wait().is_ok_and(|s| s.is_none()) { std::thread::sleep(Duration::from_millis(50)) }
        let _ = self.child.kill(); let _ = self.child.wait();
        for _ in 0..10 { if std::fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() { break } std::thread::sleep(Duration::from_millis(200)) }
    }
}
fn duct() -> Res<(File, File)> { unsafe { let (mut r, mut w) = (HANDLE::default(), HANDLE::default()); CreatePipe(&mut r, &mut w, None, 1 << 16).map_err(|e| e.to_string())?; Ok((File::from_raw_handle(r.0), File::from_raw_handle(w.0))) } }
fn lend(f: &File, on: bool) { unsafe { let _ = SetHandleInformation(HANDLE(f.as_raw_handle()), HANDLE_FLAG_INHERIT.0, if on { HANDLE_FLAG_INHERIT } else { HANDLE_FLAGS(0) }); } }

impl Navega {
    pub fn new() -> Res<Navega> {
        use std::os::windows::process::CommandExt;
        let exe = find().ok_or("No hay ningún navegador que pueda usar")?;
        let id = windows::core::GUID::new().map(|g| format!("{g:?}")).map_err(|e| e.to_string())?;
        let dir = std::env::temp_dir().join(format!("rustydows-encargo-{id}"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Lo que dejara uno que se cortó de golpe (al apagar, por ejemplo): ninguno dura una hora
        for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("rustydows-encargo-") && e.metadata().and_then(|m| m.created()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 3600)) { let _ = std::fs::remove_dir_all(e.path()); } }
        let ((his_in, tx), (rx, his_out)) = (duct()?, duct()?);
        lend(&his_in, true); lend(&his_out, true);
        let child = Command::new(exe).arg("--headless=new").arg("--remote-debugging-pipe").arg(format!("--remote-debugging-io-pipes={},{}", his_in.as_raw_handle() as usize, his_out.as_raw_handle() as usize))
            .arg(format!("--user-data-dir={}", dir.display()))
            .args(["--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--mute-audio", "--window-size=1280,1600", "--lang=es",
                "--host-resolver-rules=MAP localhost ~NOTFOUND, MAP *.localhost ~NOTFOUND, MAP *.local ~NOTFOUND, MAP 127.* ~NOTFOUND, MAP 10.* ~NOTFOUND, MAP 192.168.* ~NOTFOUND, MAP 169.254.* ~NOTFOUND"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn();
        lend(&his_in, false); lend(&his_out, false);
        drop((his_in, his_out));
        let child = child.map_err(|e| format!("El navegador no arranca: {e}"))?;
        let (t, got) = channel();
        let _ = std::thread::Builder::new().name("navegador".into()).spawn(move || for m in BufReader::new(rx).split(0) { let Ok(m) = m else { return }; if let Ok(v) = serde_json::from_slice::<Value>(&m) { if t.send(v).is_err() { return } } });
        let mut me = Navega { child, tx: Some(tx), rx: got, n: 0, ses: String::new(), dir, text: vec![], at: 0 };
        // Una ventana de incógnito: aunque el navegador quisiera entrar con la cuenta de Windows, aquí no hay nadie
        let c = me.call("Target.createBrowserContext", json!({ "disposeOnDetach": true }), 20)?["browserContextId"].clone();
        let t = me.call("Target.createTarget", json!({ "url": "about:blank", "browserContextId": c }), 10)?["targetId"].clone();
        me.ses = me.call("Target.attachToTarget", json!({ "targetId": t, "flatten": true }), 10)?["sessionId"].as_str().unwrap_or("").into();
        let _ = me.call("Browser.setDownloadBehavior", json!({ "behavior": "deny", "browserContextId": c }), 5);
        me.call("Page.enable", json!({}), 5)?;
        Ok(me)
    }
    fn call(&mut self, method: &str, params: Value, secs: u64) -> Res<Value> {
        self.n += 1;
        let mut m = json!({ "id": self.n, "method": method, "params": params });
        if !self.ses.is_empty() && !method.starts_with("Target.") && !method.starts_with("Browser.") { m["sessionId"] = json!(self.ses) }
        let mut b = m.to_string().into_bytes(); b.push(0);
        self.tx.as_mut().ok_or("cerrado")?.write_all(&b).map_err(|_| "El navegador se ha cerrado")?;
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            let v = self.rx.recv_timeout(end.saturating_duration_since(Instant::now())).map_err(|_| "La página no contesta")?;
            if v["id"] == self.n { return if v["error"].is_null() { Ok(v["result"].clone()) } else { Err(v["error"]["message"].as_str().unwrap_or("no se puede").into()) } }
            self.event(&v);
        }
    }
    /// Un cuadro de diálogo de la página la deja parada: se cierra diciendo que no.
    fn event(&mut self, v: &Value) { if v["method"] == "Page.javascriptDialogOpening" { let m = json!({ "id": 0, "sessionId": self.ses, "method": "Page.handleJavaScriptDialog", "params": { "accept": false } }).to_string() + "\0"; if let Some(t) = &mut self.tx { let _ = t.write_all(m.as_bytes()); } } }
    fn eval(&mut self, js: &str) -> Res<Value> {
        let v = self.call("Runtime.evaluate", json!({ "expression": js, "returnByValue": true, "awaitPromise": true }), 12)?;
        if v["exceptionDetails"].is_null() { Ok(v["result"]["value"].clone()) } else { Err("La página no se deja leer".into()) }
    }
    /// Espera a que esté cargada y su texto deje de crecer.
    fn settle(&mut self) {
        let t = Instant::now();
        let (mut last, mut same) = (-1i64, 0);
        while t.elapsed().as_secs() < 14 && same < 3 {
            std::thread::sleep(Duration::from_millis(300));
            let v = self.eval("[document.readyState, (document.body||{innerText:''}).innerText.length]").unwrap_or_default();
            let n = v[1].as_i64().unwrap_or(-1);
            if n == last && n > 0 && (v[0] == "complete" || t.elapsed().as_secs() > 6) { same += 1 } else { same = 0 }
            last = n
        }
    }
    pub fn open(&mut self, u: &str) -> Res<String> {
        if !public(u) { return Err("Solo se pueden abrir páginas públicas de internet, con https://".into()) }
        let v = self.call("Page.navigate", json!({ "url": u.trim() }), 30)?;
        if let Some(e) = v["errorText"].as_str().filter(|e| *e != "net::ERR_ABORTED") { return Err(format!("No se ha podido abrir: {e}")) }
        self.settle();
        self.read()
    }
    fn read(&mut self) -> Res<String> {
        let u = self.eval("location.href")?;
        if !public(u.as_str().unwrap_or("")) { let _ = self.call("Page.navigate", json!({ "url": "about:blank" }), 5); return Err("La página ha llevado a una dirección que no es pública".into()) }
        let v = self.eval(READ)?;
        self.text = v["text"].as_str().unwrap_or("").chars().collect();
        self.at = 0;
        let list: Vec<String> = v["list"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        Ok(format!("{}\n{}\n\n{}\n\nSe puede pulsar:\n{}", v["title"].as_str().unwrap_or(""), u.as_str().unwrap_or(""), self.more(), if list.is_empty() { "nada".into() } else { list.join("\n") }))
    }
    /// El siguiente trozo del texto de la página.
    pub fn more(&mut self) -> String {
        let (a, b) = (self.at.min(self.text.len()), (self.at + PART).min(self.text.len()));
        self.at = b;
        let left = self.text.len() - b;
        format!("{}{}", self.text[a..b].iter().collect::<String>(), if a == b && a > 0 { "No hay más texto".into() } else if left > 0 { format!("\n[Quedan {left} letras: pide «seguir»]") } else { String::new() })
    }
    pub fn press(&mut self, n: u64) -> Res<String> {
        let v = self.eval(&format!("(()=>{{const e=(window.__ry||[])[{n}];if(!e||!e.isConnected)return 'no';if(e.tagName==='A'){{e.target='_self'}}e.scrollIntoView({{block:'center'}});e.click();return 'si'}})()"))?;
        if v != "si" { return Err("Ese número ya no está: abre o lee la página otra vez".into()) }
        self.settle();
        self.read()
    }
    pub fn write(&mut self, n: u64, t: &str) -> Res<String> {
        let v = self.eval(&format!("(()=>{{const e=(window.__ry||[])[{n}];if(!e||!e.isConnected)return 'no';if(e.tagName==='SELECT'){{const o=[...e.options].find(o=>o.text.trim().toLowerCase()==={t}.trim().toLowerCase());if(!o)return 'opcion';e.value=o.value;e.dispatchEvent(new Event('change',{{bubbles:true}}));return 'ya'}}if(!/^(INPUT|TEXTAREA)$/.test(e.tagName)||!/^(text|search|number|)$/.test(e.type==='textarea'?'':e.type))return 'tipo';e.focus();e.select&&e.select();return 'si'}})()", t = json!(t)))?;
        match v.as_str() {
            Some("ya") => {}
            Some("si") => {
                self.call("Input.insertText", json!({ "text": t }), 5)?;
                for k in ["keyDown", "keyUp"] { self.call("Input.dispatchKeyEvent", json!({ "type": k, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": if k == "keyDown" { "\r" } else { "" } }), 5)?; }
            }
            Some("tipo") => return Err("Ahí no se escribe: solo en buscadores y filtros".into()),
            Some("opcion") => return Err("Esa opción no está en la lista".into()),
            _ => return Err("Ese número ya no está: abre o lee la página otra vez".into()),
        }
        self.settle();
        self.read()
    }
}
const READ: &str = r#"(()=>{
const vis=e=>{const r=e.getBoundingClientRect();if(r.width<2||r.height<2)return false;const s=getComputedStyle(e);return s.visibility!=='hidden'&&s.display!=='none'&&+s.opacity>0.05};
const one=s=>(s||'').replace(/\s+/g,' ').trim();
const all=[];const list=[];const seen=new Set();
for(const e of document.querySelectorAll('a[href],button,input,select,textarea,[role=button],[role=tab],[role=option],summary')){
 if(list.length>=90)break;
 if(e.disabled||['hidden','password','file','email','tel'].includes(e.type)||!vis(e))continue;
 const field=/^(INPUT|SELECT|TEXTAREA)$/.test(e.tagName);
 let t=one(e.getAttribute('aria-label')||(field?(e.placeholder||e.name||e.value):e.innerText)||e.title).slice(0,90);
 if(!t)continue;
 let kind='';
 if(e.tagName==='A'){if(!/^https?:/.test(e.href))continue;try{const u=new URL(e.href);kind=u.host===location.host?u.pathname.slice(0,60):u.host}catch(_){continue}}
 else if(e.tagName==='SELECT')kind='lista: '+[...e.options].slice(0,12).map(o=>one(o.text)).join(' / ');
 else if(field)kind=e.type==='checkbox'||e.type==='radio'?(e.checked?'marcada':'sin marcar'):'casilla';
 else kind='boton';
 const k=t+'|'+kind;if(seen.has(k))continue;seen.add(k);
 list.push(all.length+' '+t+' ('+kind+')');all.push(e);
}
window.__ry=all;
let b=document.querySelector('main,article,[role=main]');const whole=document.body?document.body.innerText:'';
let t=b?b.innerText:'';if(t.length<800||t.length<whole.length*0.35)t=whole;
return{title:document.title,text:t.replace(/[ \t\u00a0]+/g,' ').replace(/\n\s*\n+/g,'\n').trim().slice(0,120000),list};
})()"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn solo_lo_publico() {
        for u in ["https://es.wikipedia.org/wiki/Avión", "http://example.com:8080/x"] { assert!(public(u), "{u}") }
        for u in ["file:///C:/x", "chrome://settings", "javascript:alert(1)", "http://localhost/", "http://127.0.0.1", "http://192.168.1.1/", "http://2130706433/", "http://0x7f.1/", "http://router.local", "https://[::1]/", "https://a@10.0.0.1/", "https://bueno.com@malo.com/", "https://", "http://nas/"] { assert!(!public(u), "{u}") }
    }
    /// Con el navegador de verdad y Wikipedia.
    #[test] #[ignore] fn de_verdad() {
        let t = Instant::now();
        let mut n = Navega::new().unwrap();
        println!("abierto en {:?}", t.elapsed());
        let p = n.open("https://es.wikipedia.org/wiki/Monitor_de_computadora").unwrap();
        println!("leida en {:?}: {} letras\n{}", t.elapsed(), p.len(), p.lines().take(4).collect::<Vec<_>>().join("\n").chars().take(300).collect::<String>());
        assert!(p.contains("onitor") && n.more().len() > 100);
        let k: u64 = p.lines().find(|l| l.contains("(casilla)")).and_then(|l| l.split(' ').next()?.parse().ok()).unwrap();
        let q = n.write(k, "Teclado (informática)").unwrap();
        println!("buscado en {:?}: {}", t.elapsed(), q.lines().take(2).collect::<Vec<_>>().join(" | "));
        assert!(q.lines().next().unwrap().contains("Teclado"));
        let k: u64 = q.lines().skip_while(|l| *l != "Se puede pulsar:").find(|l| l.contains("(/wiki/") && !l.contains(':')).and_then(|l| l.split(' ').next()?.parse().ok()).unwrap();
        println!("pulsado: {}", n.press(k).unwrap().lines().take(2).collect::<Vec<_>>().join(" | "));
        assert!(n.open("http://127.0.0.1/").is_err());
        let d = n.dir.clone(); drop(n);
        println!("cerrado en {:?}, carpeta {}", t.elapsed(), if d.exists() { "SIGUE" } else { "quitada" });
        assert!(!d.exists())
    }
}
