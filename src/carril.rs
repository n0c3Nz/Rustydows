//! Ayudantes que se adelantan: mientras se habla, varios Claude leen cada uno un trozo de la frase, sin que nadie les corte, y proponen qué harían.
//! No tocan nada. La barra lo hace cuando dos trozos distintos piden lo mismo, y solo si tiene arreglo; el Claude de la conversación lo repasa después.
use crate::bus::{post, Msg};
use crate::ia::{Ev, Haz};
use crate::ordenes::Orden;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Cuántos a la vez: Claude tarda unas tres palabras en contestar.
const N: usize = 3;
/// Lo que siguen abiertos después de la última frase. Ocupan memoria: fuera de una conversación no se quedan.
const QUEDAN: u64 = 90;
const SOLO: &str = "[Borradores] Tú solo adelantas trabajo: te llegan trozos sueltos de lo que va diciendo, a veces a medias. Cada [Borrador] es independiente y parte de cero: nada de los anteriores se ha hecho, así que vuelve a llamar aunque sea lo mismo. Contesta siempre llamando ya a las funciones que harías con ese trozo, completas y todas a la vez, sin escribir nada. El volumen, sin un número dicho, con «cambio»: «un poco», 10; «bastante» o «mucho», 25; negativo para bajar. Con «abrir» basta para colocar una app: no pidas «ventanas». Aunque suene cortado, haz lo más probable con lo que hay. Solo si el trozo no pide nada (cuenta algo, o aún no ha dicho qué quiere), contesta «-». Ahora contesta «-».";

pub enum Cmd {
    /// Empieza una conversación: que estén despiertos con ese modelo.
    Abre(String),
    /// Un trozo: de qué frase, qué número hace, cómo está el PC y lo dicho.
    Trozo { frase: u32, n: u32, ctx: String, texto: String },
    Cierra,
    Libre(u64, bool),
}
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn send(c: Cmd) {
    let t = TX.get_or_init(|| { let (t, r) = channel(); let me = t.clone(); let _ = std::thread::Builder::new().name("carriles".into()).spawn(move || run(r, me)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}
/// Cada frase, su número: lo que llegue tarde de otra no vale.
pub fn frase() -> u32 { static F: AtomicU32 = AtomicU32::new(0); F.fetch_add(1, Relaxed) + 1 }

struct Carril { id: u64, child: Child, stdin: ChildStdin, pipe: String, free: bool, ctx: u32, now: std::sync::Arc<Mutex<(u32, u32)>> }
impl Carril { fn say(&mut self, t: &str) -> bool { self.free = false; let l = json!({ "type": "user", "message": { "role": "user", "content": t } }).to_string() + "\n"; self.stdin.write_all(l.as_bytes()).and_then(|_| self.stdin.flush()).is_ok() } }
impl Drop for Carril { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::OpenOptions::new().read(true).write(true).open(&self.pipe); } }

fn start(id: u64, k: usize, model: &str, tx: Sender<Cmd>) -> Result<Carril, String> {
    let file = format!("funciones-{k}.json");
    let mut c = crate::ia::command(model, true, &file, "ayudante-borrador.txt")?;
    let (pipe, conf) = crate::ia::pipe(crate::ia::Papel::Borrador)?;
    std::fs::write(crate::ia::place().join(&file), conf).map_err(|e| e.to_string())?;
    // Una sola vuelta: proponer y callarse
    c.args(["--max-turns", "1"]);
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    crate::ia::tie(&child);
    let (stdin, out) = (child.stdin.take().ok_or("")?, child.stdout.take().ok_or("")?);
    let now = std::sync::Arc::new(Mutex::new((0u32, 0u32)));
    let at = now.clone();
    let _ = std::thread::Builder::new().name("carril oye".into()).spawn(move || {
        for l in BufReader::new(out).lines() {
            let Ok(l) = l else { break };
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            let (frase, n) = at.lock().map_or((0, 0), |a| *a);
            if v["type"] == "assistant" && frase != 0 {
                for b in v["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_use") {
                    post(Msg::Ia(Ev::Idea(frase, n, Some((b["name"].as_str().unwrap_or("").trim_start_matches("mcp__barra__").into(), b["input"].clone())))))
                }
            }
            if v["type"] == "result" {
                #[cfg(debug_assertions)] eprintln!("claude carril {frase}.{n} acaba {id}: {} {}", v["subtype"], v["result"].as_str().unwrap_or("").chars().take(90).collect::<String>());
                let s = v["subtype"].as_str().unwrap_or("");
                let ok = s == "error_max_turns" || s == "success" && v["is_error"] != true;
                if ok && frase != 0 { post(Msg::Ia(Ev::Idea(frase, n, None))) }
                let _ = tx.send(Cmd::Libre(id, ok));
            }
        }
        let _ = tx.send(Cmd::Libre(id, false));
    });
    Ok(Carril { id, child, stdin, pipe, free: true, ctx: 0, now })
}
fn run(r: Receiver<Cmd>, tx: Sender<Cmd>) {
    let (mut v, mut model, mut at): (Vec<Carril>, String, Instant) = (vec![], String::new(), Instant::now());
    let mut id = 0;
    // Solo espera el trozo más largo: los de antes ya no dicen nada nuevo
    let mut next: Option<(u32, u32, String, String)> = None;
    // Si falla (límite del plan, sin conexión), la conversación sigue sin ellos y no se insiste
    let mut off: Option<Instant> = None;
    loop {
        match r.recv_timeout(Duration::from_secs(if v.is_empty() { 3600 } else { 10 })) {
            Ok(Cmd::Abre(m)) => {
                if off.is_some_and(|t| t.elapsed().as_secs() < 300) { continue }
                off = None;
                if m != model { v.clear(); model = m }
                at = Instant::now(); next = None;
                v.retain_mut(|c| c.child.try_wait().is_ok_and(|s| s.is_none()));
                if v.is_empty() { let _ = std::fs::write(crate::ia::place().join("ayudante-borrador.txt"), crate::ia::vivo()); }
                for k in v.len()..N { id += 1; match start(id, k, &model, tx.clone()) { Ok(mut c) => if c.say(SOLO) { v.push(c) }, Err(_) => break } }
            }
            Ok(Cmd::Trozo { frase, n, ctx, texto }) => { at = Instant::now(); if !v.is_empty() { next = Some((frase, n, ctx, texto)) } }
            Ok(Cmd::Cierra) => { v.clear(); next = None }
            Ok(Cmd::Libre(k, ok)) => {
                if !ok && v.iter().any(|c| c.id == k) { #[cfg(debug_assertions)] eprintln!("carriles: fuera, uno ha fallado"); v.clear(); next = None; off = Some(Instant::now()) }
                if let Some(c) = v.iter_mut().find(|c| c.id == k) { c.free = true }
            }
            Err(RecvTimeoutError::Timeout) => if at.elapsed().as_secs() > QUEDAN { v.clear() },
            Err(_) => return,
        }
        let Some(c) = v.iter_mut().find(|c| c.free) else { continue };
        let Some((frase, n, ctx, texto)) = next.take() else { continue };
        #[cfg(debug_assertions)] eprintln!("claude carril {frase}.{n} lo lee {}: {}", c.id, texto.replace('\n', " / "));
        if let Ok(mut a) = c.now.lock() { *a = (frase, n) }
        // Cómo está el PC, una vez por frase
        let t = if c.ctx == frase { texto } else { c.ctx = frase; format!("{ctx}\n\n{texto}") };
        if !c.say(&t) { v.clear() }
    }
}

// ───────────── Cuándo fiarse ─────────────
/// Lo que ha propuesto un trozo. `fin`: ya ha acabado de contestar.
#[derive(Debug)]
pub struct Idea { pub n: u32, pub dicho: String, pub haz: Vec<Haz>, pub fin: bool }
/// Se puede hacer con la frase a medias: se ve al momento y se arregla con decirlo.
fn pronto(h: &Haz) -> bool {
    fn o(o: &Orden) -> bool { match o { Orden::Varias(v) => !v.is_empty() && v.iter().all(pronto_o), x => pronto_o(x) } }
    match h { Haz::Orden(x) => o(x), Haz::Ventana(_, k, ..) => *k != 2, Haz::Spoti(p) => p.is_some(), _ => false }
}
fn pronto_o(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Volumen(_) | Orden::Silencio(_) | Orden::Sube(_) | Orden::VolApp(..) | Orden::Calla(..) | Orden::Suena(_) | Orden::Modo(_) | Orden::Plantilla(..) | Orden::Mosaico(_) | Orden::Fondo(_) | Orden::Tempo(1..) | Orden::Panel(_) | Orden::Spoti(_) | Orden::Ajuste(_)) || matches!(o, Orden::Ven(_, v) if *v != crate::llano::Ven::Cierra) }
/// Lo mismo, dicho de otra manera: «un poco más bajo» es 30 o 25.
pub fn casi(a: &Haz, b: &Haz) -> bool {
    use crate::llano::{Ven, TODA};
    let big = |v: &Ven| matches!(v, Ven::Completa(true) | Ven::Grande);
    match (a, b) {
        // «En grande» se puede pedir de varias maneras
        (Haz::Orden(Orden::Ven(Some(p), x)), Haz::Orden(Orden::Ven(Some(q), y))) => p.name == q.name && (x == y || big(x) && big(y)),
        (Haz::Orden(Orden::Ven(Some(p), x)), Haz::Orden(Orden::Abrir(q, c))) => q.len() == 1 && p.name == q[0].name && c.at.is_none() && !c.tile && (big(x) || *x == Ven::Trae && !c.max) && c.zone.is_none_or(|z| z == TODA && big(x)),
        (Haz::Orden(Orden::Abrir(q, c)), Haz::Orden(Orden::Ven(Some(p), x))) => q.len() == 1 && p.name == q[0].name && (*x == Ven::Trae || big(x) && (c.max || c.zone == Some(TODA))),
        (Haz::Orden(Orden::Volumen(x)), Haz::Orden(Orden::Volumen(y))) => x.abs_diff(*y) <= 10,
        (Haz::Orden(Orden::Sube(x)), Haz::Orden(Orden::Sube(y))) => x.signum() == y.signum(),
        (Haz::Orden(Orden::VolApp(p, Some(x), _)), Haz::Orden(Orden::VolApp(q, Some(y), _))) => p.name == q.name && x.signum() == y.signum(),
        (Haz::Orden(Orden::Abrir(p, x)), Haz::Orden(Orden::Abrir(q, y))) => { let z = |c: &crate::habla::Como| { let mut c = *c; if c.zone == Some([0.0, 0.0, 1.0, 1.0]) { c.zone = None } if c.zone.is_some() { c.max = false } c.at = None; c }; p.iter().map(|q| &q.name).eq(q.iter().map(|q| &q.name)) && z(x) == z(y) && (x.at == y.at || x.at.is_none() || y.at.is_none()) }
        // «algo de Estopa» puede llevar el artista dos veces
        (Haz::Spoti(Some(p)), Haz::Spoti(Some(q))) => p.que == q.que && p.name.eq_ignore_ascii_case(&q.name) && p.queue == q.queue,
        _ => a == b,
    }
}
/// Ya está hecho. Sin un número delante, «un poco más bajo» lo decide el primero que llega: dos opiniones moverían el volumen dos veces.
pub fn hecho(gone: &Haz, h: &Haz, now: &str) -> bool {
    casi(gone, h) || match (gone, h) { (Haz::Orden(Orden::Volumen(_)), Haz::Orden(Orden::Volumen(_) | Orden::Sube(_))) | (Haz::Orden(Orden::Sube(_)), Haz::Orden(Orden::Volumen(_))) => vago(now), (Haz::Orden(Orden::VolApp(a, ..)), Haz::Orden(Orden::VolApp(b, ..))) => a.name == b.name && vago(now),
        // «La otra pantalla» depende de dónde esté ya la ventana: vuelta a calcular, la devolvería a su sitio
        (Haz::Orden(Orden::Abrir(p, x)), Haz::Orden(Orden::Abrir(q, y))) => { let no = |c: &crate::habla::Como| crate::habla::Como { at: None, ..*c }; otra(now) && casi(&Haz::Orden(Orden::Abrir(p.clone(), no(x))), &Haz::Orden(Orden::Abrir(q.clone(), no(y))))
            // «A la izquierda» ya está en su mitad: sin nombrar ninguna pantalla, no es irse a la de la izquierda
            || x.zone.is_some() && x.at.is_none() && y.zone.is_none() && y.at.is_some() && p.iter().map(|q| &q.name).eq(q.iter().map(|q| &q.name)) && !now.split(' ').any(|w| vuelta(w) || matches!(w, "pantalla" | "monitor" | "otra" | "otro")) }
        _ => false }
}
/// La barra ya la ha puesto en la pantalla que se ha dicho, y ahora piden lo mismo en otra que nadie ha nombrado.
pub fn de_mas(gone: &Haz, h: &Haz, now: &str) -> bool {
    let (Haz::Orden(Orden::Abrir(_, x)), Haz::Orden(Orden::Abrir(q, y))) = (gone, h) else { return false };
    x.at.is_some() && y.at.is_some() && now.split(' ').filter(|w| matches!(*w, "pantalla" | "monitor" | "otra" | "otro")).count() < 2 && !now.split(' ').any(vuelta) && casi(gone, &Haz::Orden(Orden::Abrir(q.clone(), crate::habla::Como { at: x.at, ..*y })))
}
/// Lo que se le contesta a Claude si pide algo que ya está hecho. Lo que ha hecho la barra se le cuenta, pero a veces lo repite igualmente; «y un poco más» sí es otra vez.
pub fn repite(gone: &[(Haz, String, bool)], h: &Haz, now: &str) -> Option<String> {
    let more = now.split(' ').any(|w| matches!(w, "mas" | "menos" | "otra" | "otro" | "vuelve" | "todavia" | "aun" | "doble" | "dos"));
    gone.iter().find(|g| if g.2 { hecho(&g.0, h, now) } else { !more && casi(&g.0, h) || de_mas(&g.0, h, now) }).map(|g| if g.2 { format!("Hecho, y está bien así: {}. Al contestar, di solo esto", g.1) } else { "Eso ya lo había hecho la barra, no hace falta contarlo. Contesta solo a lo demás".to_string() })
}
/// Habla de la otra pantalla, y sin cambiar de idea.
pub fn otra(now: &str) -> bool { now.split(' ').any(|w| matches!(w, "otra" | "otro")) && !now.split(' ').any(vuelta) }
/// Sin decir cuánto.
pub fn vago(now: &str) -> bool {
    !now.split(' ').any(|w| w.chars().any(|c| c.is_ascii_digit()) || vuelta(w) || matches!(w, "mitad" | "doble" | "maximo" | "minimo" | "tope" | "todo" | "cero") || crate::frases::number(w).is_some_and(|n| n > 1))
}
/// Una palabra que puede darle la vuelta a lo dicho.
pub fn vuelta(w: &str) -> bool { matches!(w, "no" | "mejor" | "espera" | "perdon" | "digo" | "para" | "nono") }
/// Dónde empieza el motivo: «quita la música | que me están llamando». Lo de antes ya es la orden entera.
pub fn motivo(v: &[&str]) -> Option<usize> {
    (2..v.len()).find(|&k| match v[k] {
        "porque" => true,
        "que" => !matches!(v[k - 1], "lo" | "la" | "el" | "los" | "las" | "algo" | "asi" | "digo" | "quiero" | "de") && v.get(k + 1).is_some_and(|w| matches!(*w, "me" | "nos" | "te" | "ya" | "voy" | "vamos" | "tengo" | "estoy" | "hay" | "esta" | "estan" | "luego" | "es" | "quiero") || *w == "no" && v.get(k + 2).is_some_and(|w| !matches!(*w, "que" | "mejor"))),
        "para" => v.get(k + 1).is_some_and(|w| w.len() > 5 && ["arme", "erme", "irme", "arnos", "ernos", "irnos"].iter().any(|e| w.ends_with(e))),
        _ => false,
    })
}
/// Lo que manda de una frase: sin el motivo ni las muletillas del final.
fn nucleo(t: &str) -> Vec<&str> {
    let mut v: Vec<&str> = t.split(' ').collect();
    if let Some(k) = motivo(&v) { v.truncate(k) }
    while v.last().is_some_and(|w| matches!(*w, "que" | "para" | "por" | "favor" | "porfa" | "gracias" | "un" | "momento" | "momentito" | "rato" | "poco" | "ahora" | "mismo" | "ya" | "venga" | "vale" | "anda" | "y")) { v.pop(); }
    v
}
/// Lo leído es todo lo que manda, o al menos una orden entera: detrás ya empieza otra («siguiente canción | y ponme…»).
fn leida(v: &[&str], now: &[&str]) -> bool { now.starts_with(v) && match now[v.len()..] { [] => true, ["y" | "luego" | "despues", w, ..] => crate::directo::manda(w), _ => false } }
/// Acaba en algo que anuncia lo que decide: «un poquito más…», «en la…».
fn abierta(t: &str) -> bool { let v: Vec<&str> = t.split(' ').collect(); motivo(&v).is_none() && v.last().is_some_and(|w| matches!(*w, "mas" | "menos" | "muy" | "bien" | "al" | "a" | "en" | "de" | "del" | "con" | "el" | "la" | "los" | "las" | "lo" | "otra" | "otro" | "esta" | "este" | "mitad" | "parte" | "lado" | "y")) }
/// Merece la pena adelantarla: no es un texto que copiar ni una pregunta.
pub fn merece(w: &[String]) -> bool { if crate::guia::sigue(w) { return false }
    let f = crate::directo::flat(&w.join(" "));
    let v: Vec<&str> = f.split(' ').collect();
    v.len() >= 3 && !v.iter().take(4).any(|w| ["apunt", "anot", "escrib", "dile", "diles", "manda", "envia", "respond", "contest", "pregunt", "busca", "traduc", "resum", "explic", "cuent", "cuanto", "cuando", "quien", "dime", "comand", "encarg"].iter().any(|k| w.starts_with(k)))
}
/// Lo que ya se puede hacer. `now` es lo dicho hasta ahora, `gone` lo ya hecho y `main` lo que pide el Claude de la conversación.
pub fn elige(v: &[Idea], now: &str, quiet: u128, gone: &[&Haz], main: Option<&Haz>) -> Option<Haz> {
    // El dictado corrige palabras de atrás: lo pensado con las viejas no cuenta
    let vale = |i: &&Idea| now == i.dicho || now.strip_prefix(i.dicho.as_str()).is_some_and(|r| r.starts_with(' '));
    let last = v.iter().filter(vale).filter(|i| i.fin || !i.haz.is_empty()).max_by_key(|i| i.n)?;
    // Lo que ha dicho después puede darle la vuelta: que lo lea antes alguno
    if now[last.dicho.len()..].split(' ').any(vuelta) { return None }
    // Está a punto de decir lo que decide
    if quiet < 400 && abierta(now) && nucleo(&last.dicho) == nucleo(now) { return None }
    let h = last.haz.iter().find(|h| !gone.iter().any(|g| hecho(g, h, now)))?;
    // Alguno de los que la piden ha leído la orden entera: lo que quede sin leer no puede cambiarla
    let all = nucleo(now);
    if !v.iter().filter(vale).any(|i| i.haz.iter().any(|x| casi(x, h)) && leida(&nucleo(&i.dicho), &all)) { return None }
    // Un nivel exacto que nadie ha dicho suele estar mal echado: con «cambio» la cuenta la hace la barra
    if matches!(h, Haz::Orden(Orden::Volumen(_) | Orden::VolApp(_, None, _))) && vago(&last.dicho) { return None }
    // Un temporizador sin haber oído cuánto es inventado
    if matches!(h, Haz::Orden(Orden::Tempo(_))) && !last.dicho.split(' ').any(|w| matches!(w, "media" | "cuarto" | "hora" | "minuto") || w.starts_with(|c: char| c.is_ascii_digit()) || crate::frases::number(w).is_some_and(|n| n > 1)) { return None }
    let two = v.iter().filter(vale).any(|i| i.n < last.n && i.haz.iter().any(|x| casi(x, h))) || main.is_some_and(|m| casi(m, h));
    (pronto(h) && (two || quiet >= 400 || motivo(&now.split(' ').collect::<Vec<_>>()).is_some())).then(|| h.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Orden::*;
    fn i(n: u32, d: &str, h: &[Orden]) -> Idea { Idea { n, dicho: d.into(), haz: h.iter().cloned().map(Haz::Orden).collect(), fin: true } }
    fn e(v: &[Idea], now: &str, q: u128) -> Option<Orden> { match elige(v, now, q, &[], None) { Some(Haz::Orden(o)) => Some(o), None => None, x => panic!("{x:?}") } }
    #[test] fn sin_repetir() {
        let voc = crate::habla::sample();
        let o = |s: &str| Haz::Orden(voc.parse(s).unwrap().remove(0));
        let bar = [(o("pon Opera en la pantalla 1"), String::new(), false)];
        let dos = o("pon Opera en la pantalla 2");
        assert!(repite(&bar, &dos, "pon opera en pantalla 1").is_some());
        assert!(repite(&bar, &o("abre Opera"), "pon opera en pantalla 1").is_some());
        // Si ha pedido las dos cosas, o ha cambiado de idea, sí se hace
        assert!(repite(&bar, &dos, "pon opera en pantalla 1 y luego llevalo a la pantalla 2").is_none());
        assert!(repite(&bar, &dos, "pon opera en pantalla 1 no mejor en la 2").is_none());
        assert!(repite(&bar, &o("abre Discord en la pantalla 2"), "pon opera en pantalla 1").is_none());
    }
    #[test] fn dos_coinciden() {
        let v = [i(1, "pon el volumen", &[Sube(10)]), i(2, "pon el volumen un poco mas", &[Sube(-10)])];
        // La primera respuesta sola no basta, ni dos que no se parecen
        assert_eq!(e(&v[..1], "pon el volumen un poco", 100), None);
        assert_eq!(e(&v, "pon el volumen un poco mas", 100), None);
        // Dos que coinciden antes de oír hacia dónde
        let w = [i(1, "pon el volumen un poquito", &[Sube(10)]), i(2, "pon el volumen un poquito mas", &[Sube(10)])];
        for (t, q) in [("pon el volumen un poquito mas", 100), ("pon el volumen un poquito mas bajo", 100), ("pon el volumen un poquito mas bajo", 900)] { assert_eq!(e(&w, t, q), None, "{t}") }
        let v = [i(1, "pon el volumen un poco mas bajo", &[Sube(-10)]), i(2, "pon el volumen un poco mas bajo que", &[Sube(-15)])];
        assert_eq!(e(&v, "pon el volumen un poco mas bajo que me duele", 0), Some(Sube(-15)));
        // Sin un número dicho, un nivel exacto es inventado
        assert_eq!(e(&[i(1, "pon el volumen mas bajo", &[Volumen(60)]), i(2, "pon el volumen mas bajo que", &[Volumen(60)])], "pon el volumen mas bajo que me duele", 900), None);
        assert_eq!(e(&[i(1, "pon el volumen al 60", &[Volumen(60)])], "pon el volumen al 60 que me duele", 0), Some(Volumen(60)));
        // Ya cuenta el motivo: la orden está entera, y basta uno
        assert_eq!(e(&v[..1], "pon el volumen un poco mas bajo que me duele", 0), Some(Sube(-10)));
        assert_eq!(e(&[i(1, "quiero que me", &[Volumen(30)])], "quiero que me", 0), None);
        // Lo último dice que aún no: se espera
        let w = [i(1, "a b c", &[Suena(0)]), i(2, "a b c d", &[Suena(0)]), i(3, "a b c d e", &[])];
        assert_eq!(e(&w, "a b c d e", 0), None);
        assert_eq!(e(&w[..2], "a b c d", 0), Some(Suena(0)));
        assert_eq!(e(&w[..2], "a b c d e", 0), None);
    }
    #[test] fn dos_ordenes() {
        let v = [i(1, "pasa a la siguiente cancion", &[Suena(2)]), i(2, "pasa a la siguiente cancion y", &[Suena(2)])];
        assert_eq!(e(&v, "pasa a la siguiente cancion y ponme algo", 0), Some(Suena(2)));
        let v = [i(1, "pasa a la siguiente", &[Suena(2)]), i(2, "pasa a la siguiente cancion", &[Suena(2)])];
        assert_eq!(e(&v, "pasa a la siguiente cancion y ponme algo", 0), Some(Suena(2)));
        assert_eq!(e(&v, "pasa a la siguiente cancion y otra", 0), None);
        // El más avanzado ya va por la segunda, pero la primera está entera
        let v = [i(1, "pasa a la siguiente cancion", &[Suena(2)]), i(2, "pasa a la siguiente cancion y ponme", &[Suena(2), Sube(10)])];
        assert_eq!(e(&v, "pasa a la siguiente cancion y ponme el volumen", 0), Some(Suena(2)));
        let g = Haz::Orden(Suena(2));
        assert_eq!(elige(&v, "pasa a la siguiente cancion y ponme el volumen", 900, &[&g], None), None);
    }
    #[test] fn frase_entera() {
        let v = [i(1, "quita la musica", &[Suena(0)])];
        assert_eq!(e(&v, "quita la musica", 200), None);
        assert_eq!(e(&v, "quita la musica", 400), Some(Suena(0)));
        assert_eq!(e(&v, "quita la musica un momento", 400), Some(Suena(0)));
        assert_eq!(e(&v, "quita la musica de spotify", 400), None);
    }
    /// Lo que no tiene arreglo, y lo que lleva un texto, espera al final con el Claude de siempre.
    #[test] fn lo_delicado_no() {
        for o in [Apagar(60), Cerrar(vec![]), Suspender, Cuelga, Micro(true), Micro(false), Sordo(false), Tarea("a".into()), Encargo("a".into()), Escritorio, Bloquear, ParaTempo, Varias(vec![Volumen(3), Apagar(60)]), Varias(vec![])] {
            assert_eq!(e(&[i(1, "a b c", &[o.clone()]), i(2, "a b c d", &[o.clone()])], "a b c d", 900), None, "{o:?}")
        }
        for h in [Haz::Web("https://a.com".into(), "a".into()), Haz::Archivo("a".into()), Haz::Ventana(1, 2, None, [0.0; 4]), Haz::Corre(crate::corre::En::Cmd, "dir".into(), false)] {
            let v = [Idea { n: 1, dicho: "a b".into(), haz: vec![h.clone()], fin: true }, Idea { n: 2, dicho: "a b c".into(), haz: vec![h], fin: true }];
            assert_eq!(elige(&v, "a b c", 900, &[], None), None)
        }
    }
    #[test] fn se_arrepiente() {
        let v = [i(1, "sube la musica", &[Sube(10)]), i(2, "sube la musica un", &[Sube(10)])];
        assert_eq!(e(&v, "sube la musica un poco no espera", 0), None);
        // El dictado ha cambiado lo de atrás
        assert_eq!(e(&v, "suba la musica un poco", 0), None);
        assert_eq!(e(&[i(1, "pon el vol", &[Volumen(9)]), i(2, "pon el vol a", &[Volumen(9)])], "pon el volumen a", 900), None);
    }
    /// Lo hecho no se repite, y se pasa a lo siguiente.
    #[test] fn varias() {
        let t = [i(1, "avisame en un rato", &[Tempo(1500)]), i(2, "avisame en un rato que", &[Tempo(1500)])];
        assert_eq!(e(&t, "avisame en un rato que", 900), None);
        let v = [i(1, "5 b c", &[Suena(0), Tempo(60)]), i(2, "5 b c d", &[Suena(0), Tempo(60)])];
        let g = Haz::Orden(Suena(0));
        assert_eq!(elige(&v, "5 b c d", 0, &[&g], None), Some(Haz::Orden(Tempo(60))));
        // Lo delicado que va delante no se salta
        let v = [i(1, "a b c", &[Cuelga, Tempo(60)]), i(2, "a b c d", &[Cuelga, Tempo(60)])];
        assert_eq!(e(&v, "a b c d", 0), None);
        // Un ayudante y el de la conversación también son dos
        assert_eq!(elige(&[i(1, "5 b c", &[Tempo(60)])], "5 b c", 0, &[], Some(&Haz::Orden(Tempo(60)))), Some(Haz::Orden(Tempo(60))));
    }
    #[test] fn una_sola_opinion() {
        let (a, b) = (Haz::Orden(Volumen(30)), Haz::Orden(Volumen(50)));
        assert!(hecho(&a, &b, "ponme el volumen un poquito mas bajo que me duele la cabeza"));
        for t in ["pon el volumen a cincuenta", "pon el volumen al 50", "baja el volumen no mejor subelo", "pon el volumen a la mitad"] { assert!(!hecho(&a, &b, t), "{t}") }
        assert!(!hecho(&a, &Haz::Orden(Suena(0)), "baja un poco"));
        let s = |n| Haz::Orden(Sube(n));
        assert!(hecho(&s(-10), &b, "baja un poco") && hecho(&s(-10), &s(-25), "baja un poco") && !hecho(&s(-10), &s(10), "baja un poco"));
    }
    #[test] fn la_otra_pantalla() {
        let q = |i: &str| crate::habla::Quien { name: "Opera".into(), icon: i.into(), ..Default::default() };
        let h = |i: &str, k| Haz::Orden(Abrir(vec![q(i)], crate::habla::Como { at: Some(crate::habla::Donde::Una(k)), ..Default::default() }));
        assert!(hecho(&h("", 0), &h("x", 1), "llevate el opera al otro monitor"));
        let left = Haz::Orden(Abrir(vec![q("")], crate::habla::Como { zone: Some([0.0, 0.0, 0.5, 1.0]), ..Default::default() }));
        assert!(hecho(&left, &h("x", 0), "echame el opera hacia el lado izquierdo") && !hecho(&left, &h("x", 0), "echame el opera a la pantalla izquierda"));
        assert!(!hecho(&h("", 0), &h("x", 1), "llevate el opera a la dos") && !hecho(&h("", 0), &h("x", 1), "a la otra no mejor a la dos"));
    }
    #[test] fn merecen() {
        let m = |t: &str| merece(&t.split(' ').map(String::from).collect::<Vec<_>>());
        for t in ["ponme el volumen más bajo", "avísame dentro de veinte minutos", "quita la música"] { assert!(m(t), "{t}") }
        for t in ["apunta que tengo que comprar", "búscame en internet la torre", "cuánto mide la torre", "pon la", "oye dile a Ana que voy"] { assert!(!m(t), "{t}") }
    }
}
