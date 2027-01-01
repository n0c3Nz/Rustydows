//! Lo que se aprende al corregir: si «Discord» abre una app y la persona dice «no, el otro», la próxima vez «Discord» es la otra.
//! Se decide aquí, sin Claude. Solo se guarda cómo la llama y qué app es, en los ajustes de este PC.
use crate::frases::plain;
use crate::habla::Quien;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use serde::{Deserialize, Serialize};

/// Cómo la llama, y qué app es. El nombre vale si cambia la forma de abrirla.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Apodo { pub dicho: String, pub app: String, pub launch: String }
/// La última app que se ha abierto hablando, y cómo la ha llamado.
struct Ultima { dicho: String, q: Quien, at: Instant }
thread_local! { static ULT: RefCell<Option<Ultima>> = const { RefCell::new(None) }; }
const RATO: Duration = Duration::from_secs(90);
const TOPE: usize = 60;

fn flat(t: &str) -> Vec<String> { crate::directo::flat(t).split(' ').filter(|w| !w.is_empty()).map(String::from).collect() }
fn abre(w: &str) -> bool { matches!(w, "abre" | "abreme" | "abrir" | "abras" | "pon" | "ponme" | "lanza" | "inicia" | "ejecuta" | "trae" | "traeme") }
fn cambia(w: &str) -> bool { matches!(w, "no" | "nono" | "mejor" | "perdon" | "perdona" | "digo" | "otro" | "otra" | "equivocado" | "equivocas") }
fn articulo(w: &str) -> bool { matches!(w, "el" | "la" | "los" | "las" | "mi" | "un" | "una") }
/// Dónde está `s` dentro de `t`, por palabras enteras.
fn en(t: &[String], s: &[String]) -> Option<usize> { if s.is_empty() { None } else { t.windows(s.len()).position(|w| w == s) } }

/// Cómo ha llamado a la app que pide abrir: lo que va detrás del último «abre».
fn dicho(w: &[String]) -> Option<String> {
    let k = w.iter().rposition(|w| abre(w))?;
    let v: Vec<&str> = w[k + 1..].iter().map(|w| w.as_str()).skip_while(|w| articulo(w)).take_while(|w| !cambia(w) && !matches!(*w, "en" | "a" | "al" | "y" | "con" | "por" | "para" | "que" | "ahora" | "luego" | "delante" | "grande")).collect();
    // «Esto» o «algo de música» no son el nombre de nada
    if !(1..=2).contains(&v.len()) && v != ["bloc", "de", "notas"] || v.iter().any(|w| matches!(*w, "esto" | "esta" | "este" | "eso" | "ese" | "esa" | "algo" | "musica" | "cancion" | "ventana" | "app" | "aplicacion" | "programa" | "ultimo" | "ultima")) { return None }
    let s = v.join(" ");
    (s.chars().count() > 2).then_some(s)
}
/// Se va a abrir `q` después de oír `texto`. Si corrige a la anterior, lo que hay que aprender.
pub fn abierta(texto: &str, q: &Quien) -> Option<Apodo> {
    if q.launch.is_empty() { return None }
    let w = flat(texto);
    let was = ULT.with(|u| u.borrow_mut().take()).filter(|u| u.at.elapsed() < RATO);
    let pon = |d: String| ULT.with(|u| *u.borrow_mut() = Some(Ultima { dicho: d, q: q.clone(), at: Instant::now() }));
    let Some(was) = was else { if let Some(d) = dicho(&w) { pon(d) } return None };
    let s = flat(&was.dicho);
    // Lo que ha dicho desde entonces, y solo lo último: un «no» de hace rato era de otra cosa
    let tras = match en(&w, &s) {
        // «No, el otro Discord» ya es la corrección entera
        Some(k) if w[..k].iter().any(|w| abre(w)) || !w[..k].iter().any(|w| cambia(w)) => &w[k + s.len()..],
        _ => &w[..]
    };
    let fix = tras[tras.len().saturating_sub(8)..].iter().any(|w| cambia(w));
    if was.q.launch == q.launch { pon(dicho(&w).unwrap_or(was.dicho)); return None }
    // «No, mejor Spotify» es cambiar de idea, no llamar Discord a Spotify: o se llaman parecido, o aquello no era su nombre
    let suyo = |n: &str| en(&flat(n), &s).is_some();
    if fix && (suyo(&q.name) || !suyo(&was.q.name)) { let d = was.dicho; pon(d.clone()); return Some(Apodo { dicho: d, app: q.name.clone(), launch: q.launch.clone() }) }
    if let Some(d) = dicho(&w) { pon(d) }
    None
}
/// «El otro», «el otro Discord»: la que se llama como la última sin ser ella, si solo hay una. Con cuántas palabras lo ha dicho.
pub fn otra<'a>(w: &[&str], apps: impl Iterator<Item = &'a Quien>) -> Option<(Quien, usize)> {
    if !matches!(w.first(), Some(&"otro" | &"otra")) { return None }
    ULT.with(|u| {
        let u = u.borrow(); let u = u.as_ref().filter(|u| u.at.elapsed() < RATO)?;
        let s = flat(&u.dicho);
        let n = if w.len() > s.len() && s.iter().zip(&w[1..]).all(|(a, b)| a == b) { 1 + s.len() } else if w.len() == 1 { 1 } else { return None };
        let mut v = apps.filter(|q| q.launch != u.q.launch && q.name != u.q.name && en(&flat(&q.name), &s).is_some());
        let q = v.next()?;
        v.next().is_none().then(|| (q.clone(), n))
    })
}
/// Lo apunta. Si ya se llama así, basta con olvidar lo que se aprendió antes. Lo más viejo se va.
pub fn apunta(v: &mut Vec<Apodo>, a: Apodo) {
    v.retain(|x| x.dicho != a.dicho);
    if plain(&a.app) != a.dicho { v.push(a) }
    if v.len() > TOPE { v.remove(0); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(n: &str) -> Quien { Quien { name: n.into(), launch: format!("app:{n}"), ..Default::default() } }
    fn dos(a: &str, x: &str, b: &str, y: &str) -> Option<(String, String)> { ULT.with(|u| *u.borrow_mut() = None); assert_eq!(abierta(a, &q(x)), None); abierta(b, &q(y)).map(|a| (a.dicho, a.app)) }
    fn si(d: &str, a: &str) -> Option<(String, String)> { Some((d.into(), a.into())) }
    #[test] fn aprende() {
        assert_eq!(dos("abre Discord", "Discord", "abre Discord no, el otro", "Discord Canary"), si("discord", "Discord Canary"));
        assert_eq!(dos("Abre el Discord.", "Discord", "No, el otro Discord", "Discord Canary"), si("discord", "Discord Canary"));
        assert_eq!(dos("abre el navegador", "Microsoft Edge", "no, Opera", "Opera GX"), si("navegador", "Opera GX"));
        assert_eq!(dos("ábreme el juego en la otra pantalla", "Steam", "no, mejor el LoL", "League of Legends"), si("juego", "League of Legends"));
        assert_eq!(dos("abre Discord", "Discord", "abre Discord no abre Discord Canary", "Discord Canary"), si("discord", "Discord Canary"));
    }
    #[test] fn no_aprende() {
        // Cambia de idea, pide otra cosa o no le ha puesto nombre
        assert_eq!(dos("abre Discord", "Discord", "no, mejor Spotify", "Spotify"), None);
        assert_eq!(dos("abre Discord", "Discord", "abre Discord Canary", "Discord Canary"), None);
        assert_eq!(dos("no sé, abre Discord", "Discord", "no sé, abre Discord y abre Discord Canary", "Discord Canary"), None);
        assert_eq!(dos("abre el navegador", "Microsoft Edge", "y ahora abre Spotify", "Spotify"), None);
        assert_eq!(dos("abre algo de música", "Spotify", "no, YouTube", "YouTube"), None);
        assert_eq!(dos("abre esto", "Steam", "no, Blitz", "Blitz"), None);
        assert_eq!(dos("abre Discord", "Discord", "no, Discord", "Discord"), None);
    }
    #[test] fn el_otro() {
        let v = ["Discord", "Discord Canary", "Spotify"].map(q);
        ULT.with(|u| *u.borrow_mut() = None);
        assert_eq!(otra(&["otro"], v.iter()), None);
        abierta("abre Discord", &v[0]);
        assert_eq!(otra(&["otro"], v.iter()), Some((v[1].clone(), 1)));
        assert_eq!(otra(&["otro", "discord"], v.iter()), Some((v[1].clone(), 2)));
        assert_eq!(otra(&["otra", "pantalla"], v.iter()), None);
        // Con dos más que se llaman así no se adivina
        let mas = ["Discord", "Discord Canary", "Discord PTB"].map(q);
        assert_eq!(otra(&["otro"], mas.iter()), None);
    }
    #[test] fn se_apunta() {
        let (mut v, a) = (vec![], |d: &str, n: &str| Apodo { dicho: d.into(), app: n.into(), launch: format!("app:{n}") });
        apunta(&mut v, a("discord", "Discord Canary")); apunta(&mut v, a("discord", "Discord PTB"));
        assert_eq!(v, [a("discord", "Discord PTB")]);
        // Vuelve a la de siempre: no hace falta recordar nada
        apunta(&mut v, a("discord", "Discord")); assert!(v.is_empty());
        for k in 0..70 { apunta(&mut v, a(&format!("cosa{k}"), "Steam")) }
        assert_eq!((v.len(), v[0].dicho.as_str()), (TOPE, "cosa10"));
    }
}
