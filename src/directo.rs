//! En directo: lo que se va diciendo se cumple mientras aún se habla. Lo claro lo hace la barra al momento; lo demás se le pasa a Claude.
use crate::habla::{Como, Quien, Voc};
use crate::ordenes::Orden;
use crate::state::plain;

/// Dónde se deja una ventana: izquierda, derecha…
pub type Lado = [f32; 4];
#[derive(Clone, Debug, PartialEq)]
pub enum Toca {
    /// Órdenes de las de siempre. Con `true` corrigen a la anterior: lo que aquella abrió ya no se quiere.
    Haz(Vec<Orden>, bool),
    /// Colocar esa app en un lado de la pantalla.
    Pon(Quien, Lado),
    /// «No, mejor esta otra», después de colocar: la nueva va donde estaba la de antes.
    Cambia(Quien, Lado),
    /// Esto no lo sabe hacer la barra.
    Claude(String),
}
#[derive(Clone, Debug, PartialEq)]
enum Hecho { Ordenes(Vec<Orden>), Lado(Quien, Lado) }
#[derive(Default)]
pub struct Vivo {
    /// Lo oído hasta ahora, por palabras, y cuántas se han atendido ya.
    toks: Vec<String>, used: usize, done: Vec<String>,
    /// Lo último que se hizo y en qué palabra empezaba.
    last: Option<(usize, Hecho)>, who: Option<Quien>,
    /// Desde aquí se encarga Claude: lo suyo puede llevar dentro palabras que parecen órdenes.
    pub claude: bool,
    /// Ha cambiado algo de lo que ya se había hecho.
    pub odd: bool,
}
/// Silencio que basta para dar por acabada una orden que se puede retocar, y para pasarle algo a Claude (ms).
pub const YA: u64 = 180;
pub const PASA: u64 = 450;
/// Cerrar deja tiempo a un «no».
const CIERRA: u64 = 700;

/// Lo dicho sin comas ni mayúsculas, para saber si ha cambiado algo de verdad.
pub fn flat(t: &str) -> String { t.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }
fn same(a: &str, b: &str) -> bool { norm(a) == norm(b) }
fn norm(a: &str) -> String { plain(a).chars().filter(|c| c.is_alphanumeric() || *c == '%').collect() }
fn verb(w: &str) -> bool { matches!(w, "abre" | "abreme" | "cierra" | "cierrame" | "pon" | "ponme" | "ponlo" | "ponla" | "ponlos" | "sube" | "baja" | "minimiza" | "maximiza" | "silencia" | "mueve" | "muevelo" | "muevela" | "coloca" | "colocalo" | "colocala" | "pausa" | "quita" | "busca" | "buscame" | "escribe" | "dime" | "apunta" | "recuerdame" | "avisame") }
fn no(w: &str) -> bool { matches!(w, "no" | "mejor" | "perdon" | "perdona" | "digo" | "espera") }
fn fill(w: &str) -> bool { matches!(w, "" | "eh" | "em" | "mmm" | "pues" | "bueno" | "vale" | "venga" | "a" | "ver" | "oye" | "y" | "luego" | "despues" | "tambien" | "ya" | "gracias" | "porfa" | "por" | "favor" | "ahora" | "entonces") }
/// Se puede hacer sin esperar al final: no pregunta nada, no lleva texto libre y se arregla repitiéndola.
fn live(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Panel(_) | Orden::Volumen(_) | Orden::Silencio(_) | Orden::Sube(_) | Orden::VolApp(..) | Orden::Calla(..) | Orden::Suena(_) | Orden::Modo(_) | Orden::Plantilla(..) | Orden::Mosaico(_) | Orden::Fondo(_) | Orden::Micro(_) | Orden::Sordo(_)) }
/// Repetirla con más palabras deja lo mismo que haberla dicho entera de una vez.
fn again(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Volumen(_) | Orden::VolApp(_, None, _) | Orden::Plantilla(..) | Orden::Mosaico(_) | Orden::Panel(_)) }
/// «a la izquierda», «en la mitad derecha», «en grande». Devuelve también si iba con un verbo.
fn side(w: &[String], voc: &Voc) -> Option<(Option<Quien>, Lado, bool)> {
    let mut t: Vec<&str> = w.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect();
    while t.last().is_some_and(|x| fill(x)) { t.pop(); }
    while t.first().is_some_and(|x| fill(x) && *x != "a") { t.remove(0); }
    let act = t.first().is_some_and(|x| matches!(*x, "pon" | "ponme" | "ponlo" | "ponla" | "ponmelo" | "ponmela" | "mueve" | "muevelo" | "muevela" | "coloca" | "colocalo" | "colocala" | "pasa" | "pasalo" | "pasala" | "deja" | "dejalo" | "dejala"));
    if act { t.remove(0); }
    let z = |l: &str| Some(match l { "izquierda" => [0.0, 0.0, 0.5, 1.0], "derecha" => [0.5, 0.0, 0.5, 1.0], "arriba" => [0.0, 0.0, 1.0, 0.5], "abajo" => [0.0, 0.5, 1.0, 0.5], "centro" | "medio" => [0.15, 0.08, 0.7, 0.84], "grande" => [0.0, 0.0, 1.0, 1.0], _ => return None });
    let l = z(t.pop()?)?;
    // Lo de «pantalla izquierda» es otra pantalla, no un lado
    if t.contains(&"pantalla") || t.contains(&"monitor") { return None }
    while t.last().is_some_and(|x| matches!(*x, "a" | "la" | "el" | "al" | "en" | "hacia" | "mitad" | "lado" | "parte" | "de" | "mas")) { t.pop(); }
    if t.is_empty() { return Some((None, l, act)) }
    Some((Some(voc.quien(&t.join(" "))?), l, act))
}
/// Qué palabras de las dichas sabe ya la barra lo que son: verbos, apps, modos, lados… Solo sirve para enseñarlo.
pub fn known(w: &[&str], voc: &Voc) -> Vec<bool> {
    let n: Vec<String> = w.iter().map(|w| norm(w)).collect();
    let mut v: Vec<bool> = n.iter().map(|w| verb(w) || matches!(w.as_str(), "haz" | "hazme" | "ejecuta" | "lanza" | "crea" | "cuenta" | "mira" | "recuerdame" | "avisame" | "apuntame" | "traduce" | "resume" | "explicame" | "lee" | "izquierda" | "derecha" | "arriba" | "abajo" | "centro" | "pantalla" | "volumen" | "musica" | "mosaico" | "terminal") || w.chars().any(|c| c.is_ascii_digit())).collect();
    for k in 0..n.len() { for l in (1..=3.min(n.len() - k)).rev() {
        if fill(&n[k]) || fill(&n[k + l - 1]) || matches!(n[k].as_str(), "el" | "la" | "los" | "las" | "un" | "una" | "de" | "en" | "que") { continue }
        if voc.sabe(&w[k..k + l].iter().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect::<Vec<_>>().join(" ")) { v[k..k + l].fill(true); break }
    } }
    v
}
impl Vivo {
    /// Todo lo que se ha oído hasta ahora.
    pub fn said(&self) -> String { self.toks.join(" ") }
    /// Lo que falta por atender.
    pub fn rest(&self) -> String { self.toks[self.used.min(self.toks.len())..].join(" ") }
    /// Ya no queda nada que merezca la pena.
    pub fn empty(&self) -> bool { self.toks[self.used.min(self.toks.len())..].iter().all(|w| fill(&norm(w))) }
    /// Cuántas palabras se han atendido ya.
    pub fn used(&self) -> usize { self.used }
    pub fn acted(&self) -> bool { self.last.is_some() }
    /// Palabras con miga que la barra aún no ha entendido.
    pub fn loose(&self) -> usize { self.toks[self.used.min(self.toks.len())..].iter().filter(|w| { let w = norm(w); !fill(&w) && !no(&w) }).count() }
    /// Llega el texto entero otra vez, quizá con palabras de antes cambiadas.
    pub fn hear(&mut self, t: &str) {
        self.toks = t.split_whitespace().map(String::from).collect();
        let ok = |n: usize, s: &Self| s.toks.len() >= n && s.done[..n].iter().zip(&s.toks).all(|(a, b)| same(a, b));
        if ok(self.used, self) { return }
        // Ha cambiado lo último («veinte» era «veinticinco»): se vuelve a leer desde ahí
        match &self.last {
            Some((k, _)) if *k < self.used && ok(*k, self) => { self.used = *k; self.done.truncate(*k) }
            _ => { self.odd = true; self.used = self.used.min(self.toks.len()); self.done = self.toks[..self.used].to_vec() }
        }
    }
    fn eat(&mut self, to: usize) { self.used = to.min(self.toks.len()); self.done = self.toks[..self.used].to_vec() }
    /// Dónde puede acabar una orden, contando desde lo que falta. El último es el final de lo dicho.
    fn cuts(&self) -> Vec<usize> {
        let n = |k: usize| self.toks.get(k).map(|w| norm(w)).unwrap_or_default();
        let mut v = vec![];
        for k in self.used + 1..self.toks.len() {
            let w = n(k);
            if self.toks[k - 1].ends_with([',', '.', ';', ':', '!', '?', '…']) || matches!(w.as_str(), "y" | "luego" | "despues" | "tambien" | "no" | "mejor") || verb(&w) || w == "a" && n(k + 1) == "la" && matches!(n(k + 2).as_str(), "izquierda" | "derecha") { v.push(k) }
        }
        v.push(self.toks.len());
        v
    }
    /// Lo siguiente que toca hacer, si hay algo claro. `quiet` son los ms sin palabras nuevas; `end`, que ya ha terminado de hablar.
    pub fn next(&mut self, voc: &Voc, quiet: u64, end: bool) -> Option<Toca> {
        loop {
            // Lo que no dice nada se salta
            while self.used < self.toks.len() && { let w = norm(&self.toks[self.used]); fill(&w) && w != "a" } { let k = self.used + 1; self.eat(k) }
            if self.used >= self.toks.len() { return None }
            if self.claude { if quiet < PASA && !end { return None } let t = self.rest(); let k = self.toks.len(); self.eat(k); return Some(Toca::Claude(t)) }
            let from = self.used;
            let all = self.toks.len();
            for cut in self.cuts() {
                let closed = cut < all;
                let w: Vec<String> = self.toks[from..cut].iter().map(|w| norm(w)).collect();
                if w.iter().all(|w| no(w) || fill(w)) { continue }
                let Some((t, new)) = self.read(voc, from, cut, &w) else { continue };
                let v = match &t { Some(Toca::Haz(v, _)) => v.as_slice(), _ => &[] };
                // Cerrar algo pide oír lo que viene detrás, por si es un «no»; lo que no se retoca, el final
                let ok = end || if v.iter().all(live) { closed || quiet >= YA } else if v.iter().all(|o| live(o) || matches!(o, Orden::Cerrar(_))) { if closed { !no(&norm(&self.toks[cut])) } else { quiet >= CIERRA } } else { false };
                if !ok { return None }
                if let Some((_, h)) = &new { if let Some(q) = named(h) { self.who = Some(q) } }
                self.last = new;
                self.eat(cut);
                match t { Some(t) => return Some(t), None => break }
            }
            if self.used != from { continue }
            // Nada claro todavía: se espera a que siga o se calle, y entonces es cosa de Claude
            if end || quiet >= PASA && !self.toks[from..].iter().all(|w| { let w = norm(w); no(&w) || fill(&w) }) { self.claude = true; continue }
            return None
        }
    }
    /// Entiende ese trozo, solo o junto con lo anterior. `None` dentro: ya estaba hecho.
    #[allow(clippy::type_complexity)]
    fn read(&self, voc: &Voc, from: usize, cut: usize, w: &[String]) -> Option<(Option<Toca>, Option<(usize, Hecho)>)> {
        let orders = |v: Vec<Orden>, fix: bool, at: usize| {
            let h = Hecho::Ordenes(v.clone());
            if self.last.as_ref().is_some_and(|l| l.1 == h && l.0 == at) { (None, Some((at, h))) } else { (Some(Toca::Haz(v, fix)), Some((at, h))) }
        };
        let put = |q: Quien, l: Lado| Some((Some(Toca::Pon(q.clone(), l)), Some((from, Hecho::Lado(q, l)))));
        let n = w.iter().take_while(|w| no(w) || fill(w) && *w != "a").count();
        let fix = w[..n].iter().any(|w| no(w));
        let rest = self.toks[from + n..cut].join(" ");
        if let Some((q, l, act)) = side(&w[n..], voc) { if let Some(q) = q.filter(|_| act || fix).or_else(|| self.who.clone().filter(|_| w[n..].len() < 9)) { return put(q, l) } }
        if let Some(v) = voc.parse(&rest) { return Some(orders(v, fix, from)) }
        let Some((at, was)) = &self.last else { return None };
        let was = match was { Hecho::Ordenes(v) => v, Hecho::Lado(_, l) => return voc.quien(&rest).filter(|_| fix).map(|q| (Some(Toca::Cambia(q.clone(), *l)), Some((from, Hecho::Lado(q, *l))))) };
        if fix {
            // «no, mejor Discord»: lo mismo, con otra
            if let (Some(q), Some(o)) = (voc.quien(&rest), was.last()) { match o {
                Orden::Abrir(_, how) => return Some(orders(vec![Orden::Abrir(vec![q], *how)], true, from)),
                Orden::Cerrar(_) => return Some(orders(vec![Orden::Cerrar(vec![q])], true, from)),
                Orden::VolApp(_, d, v) => return Some(orders(vec![Orden::VolApp(q, *d, *v)], true, from)),
                _ => {}
            } }
            if let (Some(p), Some(Orden::Abrir(v, how))) = (voc.donde(&rest), was.last()) { return Some(orders(vec![Orden::Abrir(v.clone(), Como { at: Some(p), ..*how })], false, from)) }
            if matches!(was.last(), Some(Orden::Volumen(_) | Orden::Sube(_))) { if let Some(v) = voc.parse(&format!("volumen {rest}")).filter(|v| matches!(v[..], [Orden::Volumen(_)])) { return Some(orders(v, false, from)) } }
            return None
        }
        // «abre Spotify» … «en la otra pantalla»: es la misma orden, más larga
        if *at < from { if let Some(v) = voc.parse(&self.toks[*at..cut].join(" ")).filter(|v| v.iter().all(again)) { return Some(orders(v, false, *at)) } }
        None
    }
}
fn named(h: &Hecho) -> Option<Quien> { match h { Hecho::Lado(q, _) => Some(q.clone()), Hecho::Ordenes(v) => v.iter().rev().find_map(|o| match o { Orden::Abrir(v, _) => v.last().cloned(), _ => None }) } }

/// Para las pruebas.
#[cfg(any(test, debug_assertions))]
pub fn show(t: &Toca) -> String {
    let l = |l: &Lado| match (l[0], l[2]) { (0.0, 0.5) => "izq", (0.5, _) => "der", (0.0, 1.0) if l[3] == 1.0 => "todo", _ => "otro" };
    let o = |o: &Orden| match o { Orden::Abrir(v, h) => format!("abre {}{}", v.iter().map(|q| q.name.as_str()).collect::<Vec<_>>().join("+"), if h.at.is_some() { " en otra" } else if h.tile { " mosaico" } else { "" }), Orden::Cerrar(v) => format!("cierra {}", v[0].name), o => format!("{o:?}") };
    match t { Toca::Haz(v, f) => format!("{}{}", if *f { "corrige: " } else { "" }, v.iter().map(o).collect::<Vec<_>>().join(", ")), Toca::Pon(q, s) => format!("{} {}", q.name, l(s)), Toca::Cambia(q, s) => format!("cambia a {} {}", q.name, l(s)), Toca::Claude(t) => format!("claude: {t}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habla::sample;
    /// Cada trozo es lo oído hasta ahí; «|» es una pausa y el final, haber callado.
    fn run(parts: &[&str]) -> Vec<String> {
        let (voc, mut v, mut out) = (sample(), Vivo::default(), vec![]);
        for p in parts { let (t, q) = p.strip_suffix('|').map_or((*p, 60), |t| (t, 500)); v.hear(t); while let Some(t) = v.next(&voc, q, false) { out.push(show(&t)) } }
        while let Some(t) = v.next(&voc, 0, true) { out.push(show(&t)) }
        out
    }
    /// La frase entera, palabra a palabra y sin pausas.
    fn flow(s: &str) -> Vec<String> { let w: Vec<&str> = s.split(' ').collect(); let v: Vec<String> = (1..=w.len()).map(|k| w[..k].join(" ")).collect(); run(&v.iter().map(|s| s.as_str()).collect::<Vec<_>>()) }
    #[test] fn seguido() {
        assert_eq!(flow("abre Spotify y ponlo a la izquierda"), ["abre Spotify", "Spotify izq"]);
        assert_eq!(flow("Abre Spotify, ponlo a la izquierda. No, a la derecha."), ["abre Spotify", "Spotify izq", "Spotify der"]);
        assert_eq!(flow("abre Discord no mejor Spotify"), ["abre Discord", "corrige: abre Spotify"]);
        assert_eq!(flow("abre Discord y ponlo a la derecha, no, mejor Spotify y luego ponlo en grande"), ["abre Discord", "Discord der", "cambia a Spotify der", "Spotify todo"]);
        assert_eq!(flow("abre Discord y baja el volumen al veinte"), ["abre Discord", "Volumen(20)"]);
    }
    #[test] fn con_pausas() {
        assert_eq!(run(&["abre Spotify|", "abre Spotify en la otra pantalla|"]), ["abre Spotify", "abre Spotify en otra"]);
        assert_eq!(run(&["volumen al veinte|", "volumen al veinticinco|"]), ["Volumen(20)", "Volumen(25)"]);
        assert_eq!(run(&["abre spotify|", "Abre Spotify,|", "Abre Spotify."]), ["abre Spotify"]);
        assert_eq!(run(&["abre Spotify|", "abre Spotify y Discord en mosaico|"]), ["abre Spotify", "abre Spotify+Discord mosaico"]);
        assert_eq!(run(&["volumen al veinte|", "volumen al veinte no|", "volumen al veinte no al treinta|"]), ["Volumen(20)", "Volumen(30)"]);
    }
    #[test] fn con_calma() {
        // Cerrar espera a lo que viene detrás
        assert_eq!(run(&["cierra Discord|", "cierra Discord y abre Spotify|"]), ["cierra Discord", "abre Spotify"]);
        assert_eq!(run(&["cierra Discord|", "cierra Discord no|", "cierra Discord no Spotify|"]).last().unwrap(), "corrige: cierra Spotify");
        assert!(run(&["apaga el pc en una hora|"]).len() == 1);
        assert_eq!(run(&[]), Vec::<String>::new());
    }
    #[test] fn para_claude() {
        assert_eq!(run(&["abre Spotify y", "abre Spotify y busca vuelos a Roma|", "abre Spotify y busca vuelos a Roma para mayo|"]), ["abre Spotify", "claude: busca vuelos a Roma", "claude: para mayo"]);
        // Dentro de un texto, lo que parece una orden no lo es
        assert_eq!(run(&["escríbele a Ana que", "escríbele a Ana que venga y abre Discord"]), ["claude: escríbele a Ana que venga y abre Discord"]);
    }
}
