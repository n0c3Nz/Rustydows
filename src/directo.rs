//! En directo: lo que se va diciendo se cumple mientras aún se habla. Lo claro lo hace la barra al momento; lo demás se le pasa a Claude.
use crate::llano::Ven;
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
    /// Dónde empieza lo suyo.
    cede: usize,
    /// Ha cambiado algo de lo que ya se había hecho.
    pub odd: bool,
}
/// Silencio que basta para dar por acabada una orden que se puede retocar, y para pasarle algo a Claude (ms).
pub const YA: u64 = 180;
pub const PASA: u64 = 450;
/// Y si se ha quedado a medias: «llévate…», «ponlo en la…».
const MEDIAS: u64 = 1200;
/// Cerrar deja tiempo a un «no».
const CIERRA: u64 = 700;
/// El texto libre, solo cuando ya se ha callado.
const BUSCA: u64 = 600;

/// Lo dicho sin comas ni mayúsculas, para saber si ha cambiado algo de verdad.
pub fn flat(t: &str) -> String { t.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }
fn same(a: &str, b: &str) -> bool { norm(a) == norm(b) }
fn norm(a: &str) -> String { plain(a).chars().filter(|c| c.is_alphanumeric() || *c == '%').collect() }
fn verb(w: &str) -> bool { matches!(w, "abre" | "abreme" | "cierra" | "cierrame" | "pon" | "ponme" | "ponlo" | "ponla" | "ponlos" | "sube" | "baja" | "minimiza" | "maximiza" | "silencia" | "mueve" | "muevelo" | "muevela" | "coloca" | "colocalo" | "colocala" | "pausa" | "quita" | "busca" | "buscame" | "escribe" | "dime" | "apunta" | "recuerdame" | "avisame") }
fn no(w: &str) -> bool { matches!(w, "no" | "mejor" | "perdon" | "perdona" | "digo" | "espera") }
fn fill(w: &str) -> bool { matches!(w, "" | "eh" | "em" | "mmm" | "pues" | "bueno" | "vale" | "venga" | "a" | "ver" | "oye" | "y" | "luego" | "despues" | "tambien" | "ya" | "gracias" | "porfa" | "por" | "favor" | "ahora" | "entonces") }
/// Se puede hacer sin esperar al final: no pregunta nada, no lleva texto libre y se arregla repitiéndola.
fn live(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Panel(_) | Orden::Volumen(_) | Orden::Silencio(_) | Orden::Sube(_) | Orden::VolApp(..) | Orden::Calla(..) | Orden::Suena(_) | Orden::Modo(_) | Orden::Plantilla(..) | Orden::Mosaico(_) | Orden::Fondo(_) | Orden::Micro(_) | Orden::Sordo(_) | Orden::Ajuste(_)) || matches!(o, Orden::Mano(g) if !g.closes()) || matches!(o, Orden::Ven(_, v) if *v != Ven::Cierra) }
/// En conversación, lo que lleva texto libre o no se retoca: en cuanto se queda callado un momento.
fn calm(o: &Orden) -> bool { matches!(o, Orden::Busca(..) | Orden::Tarea(_) | Orden::Evento(_) | Orden::Tempo(_) | Orden::ParaTempo | Orden::Energia(_) | Orden::Escritorio | Orden::Deshacer | Orden::Spoti(_) | Orden::SinModo | Orden::Bloquear | Orden::Recorte) }
/// La barra lo hará ella sola en cuanto se calle: Claude no hace falta.
pub fn sola(v: &[Orden]) -> bool { !v.is_empty() && v.iter().all(|o| live(o) || calm(o) || matches!(o, Orden::Cerrar(_) | Orden::Mano(_) | Orden::Ven(..))) }
/// Se puede hacer aunque ya se le hubiera pasado a Claude: es de las inmediatas y no lleva texto.
pub fn junta(v: &[Orden]) -> bool { !v.is_empty() && v.iter().all(live) }
/// Repetirla con más palabras deja lo mismo que haberla dicho entera de una vez.
fn again(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Volumen(_) | Orden::VolApp(_, None, _) | Orden::Plantilla(..) | Orden::Mosaico(_) | Orden::Panel(_) | Orden::Ven(..) | Orden::Ajuste(_)) }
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
// ───────────── Conversación: el micro sigue abierto y lo dicho se parte en trozos ─────────────
/// Dónde queda en el texto nuevo lo que estaba en `at`: el dictado repasa lo de atrás y a veces cambia cuántas palabras hay.
pub fn remap(old: &[String], new: &[String], at: usize) -> usize {
    let n = |v: &[String]| v.iter().map(|w| norm(w)).collect::<Vec<_>>();
    let (a, b) = (n(old), n(new));
    let at = at.min(a.len());
    if b.len() >= at && a[..at] == b[..at] { return at }
    // Lo que tienen en común, en orden
    let mut m = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() { for j in (0..b.len()).rev() { m[i][j] = if a[i] == b[j] { m[i + 1][j + 1] + 1 } else { m[i + 1][j].max(m[i][j + 1]) } } }
    let (mut i, mut j, mut last, mut next) = (0, 0, None, b.len());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] { if i < at { last = Some((i, j)) } else { next = j; break } i += 1; j += 1 } else if m[i + 1][j] >= m[i][j + 1] { i += 1 } else { j += 1 }
    }
    let digit = |w: Option<&String>| w.is_some_and(|w| w.chars().any(|c| c.is_ascii_digit()));
    match last {
        // «cuatro cuatro cuatro» que acaba siendo «444»: varias palabras en una
        Some((i, j)) if at - i > 2 && digit(b.get(j + 1)) && !a[i + 1..at].iter().any(|w| digit(Some(w))) => j + 2,
        Some((i, j)) => j + at - i,
        None => at,
    }.min(next)
}
fn bare(w: &[String]) -> Vec<String> { w.iter().map(|w| norm(w)).filter(|w| !w.is_empty()).collect() }
fn all(w: &[String], some: &[&str], more: &[&str]) -> bool { let v = bare(w); v.iter().any(|x| some.contains(&x.as_str())) && v.iter().all(|x| some.contains(&x.as_str()) || more.contains(&x.as_str())) }
/// Le está corrigiendo, o frenando: hay que parar ya, sin esperar a oír el resto.
pub fn corrige(w: &[String]) -> bool {
    // «No se oye nada, súbelo» se queja, pero no de lo que se está haciendo
    let f = flat(&w.join(" "));
    if ["no se oye", "no se escucha", "no oigo", "no escucho", "esta cancion no me gusta"].iter().any(|x| f.starts_with(x)) { return false }
    let v = bare(w);
    let v: Vec<&str> = v.iter().map(|w| w.as_str()).skip_while(|w| fill(w) || matches!(*w, "pero" | "que" | "ay" | "uy" | "hey" | "claude")).collect();
    let Some(first) = v.first() else { return false };
    matches!(*first, "no" | "nono" | "para" | "parate" | "espera" | "esperate" | "quieto" | "alto" | "stop" | "mejor" | "perdon" | "perdona" | "digo" | "cancela" | "cancelalo" | "dejalo" | "deshaz" | "deshazlo" | "vuelve" | "atras" | "mal" | "basta" | "corrige" | "detente")
    // «así no», «por ahí no», «ese no»
    || !matches!(*first, "si" | "cuando" | "como" | "donde" | "porque") && v.iter().take(4).skip(1).any(|w| *w == "no") && v.iter().take(3).any(|w| matches!(*w, "asi" | "ahi" | "ese" | "esa" | "eso" | "este" | "esta" | "esto" | "aqui" | "alli" | "tanto"))
}
/// Solo pide que pare.
pub fn basta(w: &[String]) -> bool { all(w, &["para", "parate", "stop", "alto", "quieto", "cancela", "cancelalo", "dejalo", "basta", "olvidalo", "detente", "espera", "esperate"], &["ya", "no", "un", "momento", "segundo", "todo", "vale", "eso", "lo", "por", "favor", "porfa", "claude", "nono", "quieta", "asi", "nada", "y"]) }
/// Se despide: ya no hace falta seguir escuchando.
pub fn adios(w: &[String]) -> bool {
    // En mitad de una guía, «ya está» es «ya lo he pulsado»
    if crate::guia::sigue(w) { return false }
    let f = bare(w).join(" ");
    all(w, &["gracias", "adios"], &["muchas", "vale", "perfecto", "genial", "ya", "esta", "eso", "es", "todo", "nada", "mas", "claude", "muy", "bien", "ok", "listo", "pues", "hasta", "luego", "y", "no"])
    || ["eso es todo", "nada mas", "no nada mas", "ya esta", "vale ya esta", "hasta luego", "deja de escuchar", "deja de escucharme", "ya puedes cerrar", "cierra el micro"].contains(&f.as_str())
}
/// Un «vale» o un «genial»: no pide nada.
pub fn vale(w: &[String]) -> bool { !crate::guia::sigue(w) && bare(w).iter().all(|w| fill(w) || matches!(w.as_str(), "perfecto" | "genial" | "ok" | "okay" | "bien" | "guay" | "muy" | "eso" | "es" | "asi" | "si" | "exacto" | "claro" | "ahi" | "mola" | "hala" | "jaja" | "claude" | "esta")) }
pub fn manda(w: &str) -> bool { verb(w) || matches!(w, "haz" | "hazme" | "hazlo" | "crea" | "creame" | "ejecuta" | "lanza" | "conecta" | "conectate" | "conectalo" | "conectala" | "entra" | "ve" | "vete" | "pulsa" | "pulsale" | "dale" | "descarga" | "descargame" | "reproduce" | "cambia" | "cambiale" | "borra" | "borralo" | "guarda" | "guardalo" | "copia" | "copialo" | "pega" | "pegalo" | "selecciona" | "ensename" | "muestrame" | "cuentame" | "resume" | "resumeme" | "traduce" | "traducelo" | "lee" | "leeme" | "apaga" | "enciende" | "vuelve" | "arrastra" | "arrastralo" | "junta" | "juntalos" | "ordena" | "compara" | "mira" | "comprueba" | "instala" | "arranca" | "escucha" | "llama" | "rellena" | "marca" | "sigue" | "termina" | "agranda" | "deja" | "dejalo" | "trae" | "traeme" | "abrelo" | "abrela" | "abrelos" | "cierralo" | "cierrala" | "ponle" | "ponerlo" | "metelo" | "mete" | "saca" | "tradúceme") }
/// Solo cuenta el motivo, sin pedir nada: «que no lo veo», «porque me llaman», «para verlo mejor».
pub fn porque(w: &[&str]) -> bool {
    let g = |k: usize| w.get(k).copied().unwrap_or("");
    (g(0) == "porque" || g(0) == "que" && !matches!(g(1), "" | "tambien" | "luego" | "mejor") || g(0) == "es" && g(1) == "que" || g(0) == "para" && ["arme", "erme", "irme", "arlo", "erlo", "arla", "erla"].iter().any(|e| g(1).ends_with(e)))
        && w.len() <= 12 && !(0..w.len()).any(|k| manda(w[k]) || matches!(g(k), "y" | "tambien" | "luego" | "despues" | "mejor" | "espera" | "digo")
            // «Que quiero dormir» lo explica; «que quiero que abras…», «que quiero poner…», no
            || matches!(g(k), "quiero" | "necesito") && matches!(g(k + 1), "que" | "abrir" | "poner" | "cerrar" | "subir" | "bajar" | "quitar" | "buscar" | "escribir" | "mandar" | "apagar" | "cambiar" | "mover") || g(k) == "no" && matches!(g(k + 1), "" | "que" | "no"))
}
/// Lleva un texto libre: lo que venga detrás puede ser parte de él, aunque parezca una orden.
fn libre(w: &str) -> bool { ["escrib", "dile", "diles", "decirle", "manda", "envia", "respond", "contest", "apunt", "anot", "record", "recuerd", "avis", "pregunt", "nota", "mensaj", "correo", "tarea", "busca"].iter().any(|k| w.starts_with(k)) }
impl Vivo {
    /// La frase de ahora sin lo que cuelga al final: «haz esto y» es, de momento, «haz esto».
    pub fn now(&self) -> String { let mut k = self.toks.len(); while k > 0 && matches!(norm(&self.toks[k - 1]).as_str(), "" | "y" | "eh" | "em" | "mmm" | "pues" | "luego" | "bueno") { k -= 1 } flat(&self.toks[..k].join(" ")) }
    /// Las palabras de esta frase.
    pub fn toks(&self) -> &[String] { &self.toks }
    /// Una frase nueva: solo se recuerda de qué app se hablaba.
    pub fn next_one(&self, rest: &[String]) -> Vivo { let mut v = Vivo { who: self.who.clone(), ..Default::default() }; v.hear(&rest.join(" ")); v }
    /// Hasta dónde llega el primer encargo si ya ha empezado otro: «abre dos terminales | y pon una a escuchar…». Así se hace el primero mientras dice el segundo.
    pub fn clausula(&self) -> Option<usize> {
        let w: Vec<String> = self.toks.iter().map(|w| norm(w)).collect();
        let from = self.used.min(w.len());
        let first = |k: usize| w[from..k].iter().any(|w| manda(w)) && w[from..k].iter().filter(|w| !fill(w) && !no(w)).count() >= 2;
        for k in from + 2..w.len() {
            if w[from..k].iter().any(|w| libre(w)) { return None }
            // «y luego pon…»: hasta el verbo solo hay relleno
            let mut v = k;
            while v < w.len() && matches!(w[v].as_str(), "y" | "luego" | "despues" | "entonces" | "ahora" | "tambien" | "a" | "la" | "vez" | "me" | "lo" | "te" | "") { v += 1 }
            if v >= w.len() || !manda(&w[v]) { continue }
            let link = v > k || self.toks[k - 1].ends_with([',', '.', ';', ':']);
            let loose = !matches!(w[k - 1].as_str(), "no" | "que" | "de" | "a" | "para" | "la" | "el" | "un" | "una" | "se" | "lo" | "me" | "y" | "o" | "si" | "en" | "con" | "luego" | "ahora" | "despues" | "tambien" | "entonces");
            if (link || loose && k - from >= 4) && first(k) { return Some(k) }
        }
        None
    }
    /// Todo lo que se ha oído hasta ahora.
    pub fn said(&self) -> String { self.toks.join(" ") }
    /// Lo que falta por atender.
    pub fn rest(&self) -> String { self.toks[self.used.min(self.toks.len())..].join(" ") }
    /// Ya no queda nada que merezca la pena.
    pub fn empty(&self) -> bool { self.toks[self.used.min(self.toks.len())..].iter().all(|w| fill(&norm(w))) }
    /// Cuántas palabras se han atendido ya.
    pub fn used(&self) -> usize { self.used }
    pub fn acted(&self) -> bool { self.last.is_some() }
    /// Lo que falta pasa a ser de Claude.
    pub fn toma(&mut self) { self.claude = true; self.cede = self.used }
    /// Todo lo que no ha hecho la barra, aunque ya se le haya pasado a Claude: con una pausa por medio sigue siendo la misma frase.
    pub fn suyo(&self) -> &[String] { let k = if self.claude { self.cede.min(self.used) } else { self.used }; &self.toks[k.min(self.toks.len())..] }
    /// Lo que falta no se sostiene solo: un verbo sin nada detrás, o acaba en «al», «la», «otro»…
    pub fn medias(&self) -> bool {
        let w: Vec<String> = self.toks[self.used.min(self.toks.len())..].iter().map(|w| norm(w)).filter(|w| !fill(w) || w == "a").collect();
        match &w[..] {
            [] => false,
            [x] if x == "pantalla" => true,
            // «Tradúcelo» ya dice qué
            [x] => !["lo", "la", "los", "las"].iter().any(|e| x.len() > 5 && x.ends_with(e)),
            // «Pon esto…», «llévate eso…»: falta dónde
            [v, x] if matches!(x.as_str(), "esto" | "eso") && ["pon", "manda", "lleva", "muev", "pasa", "coloca", "deja", "echa"].iter().any(|p| v.starts_with(p)) => true,
            [.., x] => matches!(x.as_str(), "a" | "al" | "de" | "del" | "el" | "la" | "los" | "las" | "un" | "una" | "en" | "con" | "por" | "para" | "hacia" | "sobre" | "otro" | "otra" | "mi" | "que") || x == "pantalla" && w.len() > 1 && matches!(w[w.len() - 2].as_str(), "en" | "a"),
        }
    }
    /// Laya ha hecho lo que se llevaba dicho: cuenta como hecho por la barra, y Claude solo hace falta si viene algo más.
    pub fn hecha(&mut self, v: Vec<Orden>) {
        let k = if self.claude { self.cede.min(self.used) } else { self.used };
        let h = Hecho::Ordenes(v);
        if let Some(q) = named(&h) { self.who = Some(q) }
        self.last = Some((k, h)); self.claude = false;
        // Un «que» suelto al final es el principio de otra cosa
        let mut n = self.toks.len();
        while n > k + 1 && matches!(norm(&self.toks[n - 1]).as_str(), "que" | "porque" | "para" | "y" | "es") { n -= 1 }
        self.eat(n)
    }
    /// Lo que queda solo explica lo ya hecho: «… que no lo veo», «… porque me llaman». No pide nada.
    fn cola(&self) -> bool {
        if self.last.is_none() || self.claude { return false }
        let w: Vec<String> = self.toks[self.used.min(self.toks.len())..].iter().map(|w| norm(w)).filter(|w| !w.is_empty()).collect();
        let g = |k: usize| w.get(k).map_or("", |w| w.as_str());
        // «bájalo un… poco»
        if !w.is_empty() && matches!(&self.last, Some((_, Hecho::Ordenes(v))) if matches!(v[..], [Orden::Sube(_) | Orden::VolApp(..)])) && w.iter().all(|w| matches!(w.as_str(), "un" | "poco" | "poquito" | "pelin" | "mas")) { return true }
        // «esta canción no me gusta… nada»
        if w.len() == 1 && matches!(g(0), "nada" | "mucho" | "ya") { return true }
        if colgada(&w) { return true }
        porque(&w.iter().map(|w| w.as_str()).collect::<Vec<_>>())
    }
    /// Palabras con miga que la barra aún no ha entendido.
    pub fn loose(&self) -> usize {
        if self.cola() { return 0 }
        self.toks[self.used.min(self.toks.len())..].iter().filter(|w| { let w = norm(w); !fill(&w) && !no(&w) }).count() }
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
    /// La barra no ha podido con lo último: que lo haga Claude.
    pub fn devuelve(&mut self) { if let Some((k, _)) = self.last.take() { self.used = k; self.done.truncate(k); self.toma() } }
    fn eat(&mut self, to: usize) { self.used = to.min(self.toks.len()); self.done = self.toks[..self.used].to_vec() }
    /// Dónde puede acabar una orden, contando desde lo que falta. El último es el final de lo dicho.
    fn cuts(&self) -> Vec<usize> {
        let n = |k: usize| self.toks.get(k).map(|w| norm(w)).unwrap_or_default();
        let mut v = vec![];
        for k in self.used + 1..self.toks.len() {
            let w = n(k);
            if self.toks[k - 1].ends_with([',', '.', ';', ':', '!', '?', '…']) || matches!(w.as_str(), "y" | "luego" | "despues" | "tambien" | "no" | "mejor") || verb(&w) || w == "a" && n(k + 1) == "la" && matches!(n(k + 2).as_str(), "izquierda" | "derecha") { v.push(k) }
        }
        // Lo que sigue es el porqué: la orden ya está entera
        let w: Vec<String> = self.toks[self.used.min(self.toks.len())..].iter().map(|w| norm(w)).collect();
        if let Some(k) = crate::carril::motivo(&w.iter().map(|w| w.as_str()).collect::<Vec<_>>()).map(|k| self.used + k).filter(|k| !v.contains(k)) { v.push(k); v.sort() }
        v.push(self.toks.len());
        v
    }
    /// Lo siguiente que toca hacer, si hay algo claro. `quiet` son los ms sin palabras nuevas; `end`, que ya ha terminado de hablar.
    pub fn next(&mut self, voc: &Voc, quiet: u64, end: bool) -> Option<Toca> {
        loop {
            // Lo que no dice nada se salta
            while self.used < self.toks.len() && { let w = norm(&self.toks[self.used]); fill(&w) && w != "a" } { let k = self.used + 1; self.eat(k) }
            if self.used >= self.toks.len() { return None }
            // Tras «pon Opera… en» se da más tiempo: lo normal es que venga dónde
            if self.cola() { let w: Vec<String> = self.toks[self.used..].iter().map(|w| norm(w)).collect(); if quiet < if colgada(&w) { MEDIAS } else { PASA } && !end { return None } let k = self.toks.len(); self.eat(k); return None }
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
                let ok = end || if voc.charla && v.iter().any(calm) && sola(v) { !closed && quiet >= BUSCA } else if voc.manos && !closed && matches!(&w[..], [x] if x == "siguiente" || x == "anterior") { quiet >= PASA } else if v.iter().all(live) { closed || quiet >= YA } else if v.iter().all(|o| live(o) || matches!(o, Orden::Cerrar(_) | Orden::Mano(_) | Orden::Ven(..))) { if closed { !no(&norm(&self.toks[cut])) } else { quiet >= CIERRA } } else { false };
                if !ok { return None }
                if let Some((_, h)) = &new { if let Some(q) = named(h) { self.who = Some(q) } }
                self.last = new;
                self.eat(cut);
                match t { Some(t) => return Some(t), None => break }
            }
            if self.used != from { continue }
            // Nada claro todavía: se espera a que siga o se calle, y entonces es cosa de Claude
            if end || quiet >= if self.medias() { MEDIAS } else { PASA } && !self.toks[from..].iter().all(|w| { let w = norm(w); no(&w) || fill(&w) }) { self.toma(); continue }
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
        if let Some((q, l, act)) = side(&w[n..], voc) { 
            // «… y el cuaderno a la derecha»: sin verbo, sigue con lo de colocar, pero con la que ha nombrado
            let more = matches!(self.last, Some((_, Hecho::Lado(..))));
            if let Some(q) = match q { Some(q) => (act || fix || more).then_some(q), None => self.who.clone().filter(|_| w[n..].len() < 9) } { return put(q, l) }
        }
        // «abre Discord y ponlo a pantalla completa»: es la que acaba de nombrar, no la de delante
        let mine = |v: Vec<Orden>| match (&v[..], &self.who, &self.last) { ([Orden::Ven(None, x)], Some(q), Some(_)) if !w.iter().any(|w| matches!(w.as_str(), "esto" | "esta" | "este")) => vec![Orden::Ven(Some(q.clone()), *x)], ([Orden::Mano(crate::gesto::Gesto::Entera(on))], Some(q), Some(_)) if w.iter().any(|w| w.ends_with("lo") || w.ends_with("la") && w.len() > 2) => vec![Orden::Ven(Some(q.clone()), Ven::Completa(*on))], _ => v };
        if let Some(v) = voc.parse(&rest).map(mine).filter(|v| cut == self.toks.len() || !v.iter().any(|o| matches!(o, Orden::Busca(..)))) { return Some(orders(v, fix, from)) }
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
        if *at < from { if let Some(v) = voc.parse(&self.toks[*at..cut].join(" ")).filter(|v| v == was || v.iter().all(again)) { return Some(orders(v, false, *at)) } }
        None
    }
}
/// «pon Opera… en»: se ha quedado sin decir dónde, y lo de antes ya está hecho.
fn colgada(w: &[String]) -> bool { !w.is_empty() && w.iter().all(|w| matches!(w.as_str(), "a" | "al" | "de" | "del" | "el" | "la" | "en" | "con" | "por" | "para")) }
fn named(h: &Hecho) -> Option<Quien> { match h { Hecho::Lado(q, _) => Some(q.clone()), Hecho::Ordenes(v) => v.iter().rev().find_map(|o| match o { Orden::Abrir(v, _) => v.last().cloned(), Orden::Ven(q, _) => q.clone(), _ => None }) } }

/// Para las pruebas.
#[cfg(any(test, debug_assertions))]
pub fn show(t: &Toca) -> String {
    let l = |l: &Lado| match (l[0], l[2]) { (0.0, 0.5) => "izq", (0.5, _) => "der", (0.0, 1.0) if l[3] == 1.0 => "todo", _ => "otro" };
    let o = |o: &Orden| match o { Orden::Abrir(v, h) => format!("abre {}{}", v.iter().map(|q| q.name.as_str()).collect::<Vec<_>>().join("+"), match h.zone { Some([0.0, 0.0, 0.5, 1.0]) => " izq", Some([0.5, ..]) => " der", Some([0.0, 0.0, 1.0, 1.0]) => " todo", _ => "" }.to_string() + if h.at.is_some() { " en otra" } else if h.tile { " mosaico" } else { "" }), Orden::Cerrar(v) => format!("cierra {}", v[0].name), o => format!("{o:?}") };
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
        assert_eq!(flow("pon Discord a la izquierda y el Spotify a la derecha"), ["abre Discord", "Discord izq", "Spotify der"]);
    }
    #[test] fn el_otro() {
        // «No, el otro»: la que se llama parecido, sin pasar por Claude
        let (mut voc, mut v) = (sample(), Vivo::default());
        let unity = voc.quien("Unity").unwrap();
        v.hear("abre Unity"); assert_eq!(show(&v.next(&voc, 500, false).unwrap()), "abre Unity");
        assert_eq!(crate::apodos::abierta("abre Unity", &unity), None);
        v.hear("abre Unity no, el otro"); assert_eq!(show(&v.next(&voc, 1300, false).unwrap()), "corrige: abre Unity Hub");
        let a = crate::apodos::abierta("abre Unity no, el otro", &voc.quien("Unity Hub").unwrap()).unwrap();
        // La próxima vez, a la primera. Y la de antes sigue a mano con «el otro»
        let mut st = crate::habla::inventado(); st.cfg.apodos = vec![a]; voc = Voc::new(&st, 1);
        assert_eq!(voc.quien("unity").unwrap().name, "Unity Hub");
        assert_eq!(voc.quien("el otro Unity").unwrap().name, "Unity");
        st.cfg.ia_aprende = false; assert_eq!(Voc::new(&st, 1).quien("unity").unwrap().name, "Unity");
    }
    #[test] fn con_pausas() {
        assert_eq!(run(&["abre Spotify|", "abre Spotify en la otra pantalla|"]), ["abre Spotify", "abre Spotify en otra"]);
        assert_eq!(run(&["volumen al veinte|", "volumen al veinticinco|"]), ["Volumen(20)", "Volumen(25)"]);
        assert_eq!(run(&["abre spotify|", "Abre Spotify,|", "Abre Spotify."]), ["abre Spotify"]);
        assert_eq!(run(&["abre Spotify|", "abre Spotify y Discord en mosaico|"]), ["abre Spotify", "abre Spotify+Discord mosaico"]);
        assert_eq!(run(&["volumen al veinte|", "volumen al veinte no|", "volumen al veinte no al treinta|"]), ["Volumen(20)", "Volumen(30)"]);
    }
    #[test] fn al_frente() {
        let v = flow("pon Opera delante");
        assert!(v.len() == 1 && v[0].contains("Navegador Opera") && v[0].ends_with("Trae)"), "{v:?}");
        // Con una pausa por medio se abre, y luego solo pasa delante: nada para Claude
        for p in [&["pon Opera|", "pon Opera delante|"][..], &["pon Opera|", "pon Opera en|", "pon Opera en pantalla|", "pon Opera en pantalla 1|"], &["pon Opera en", "pon Opera en pantalla 1|"], &["pon Opera|", "pon Opera en|"]] {
            let v = run(p);
            assert!(!v.is_empty() && !v.iter().any(|t| t.starts_with("claude")), "{p:?}: {v:?}")
        }
    }
    #[test] fn delante() {
        // Lo que se hace en la ventana de delante, solo en conversación con el modo libre
        let go = |parts: &[(&str, u64)]| { let (mut voc, mut v, mut out) = (sample(), Vivo::default(), vec![]); voc.manos = true; voc.charla = true; for (t, q) in parts { v.hear(t); while let Some(t) = v.next(&voc, *q, false) { out.push(show(&t)) } } out };
        assert_eq!(go(&[("baja", 200), ("baja la página", 200)]), ["Mano(Rueda(7))"]);
        assert_eq!(go(&[("siguiente", 200), ("siguiente pestaña", 200)]), ["Mano(Pestana(2))"]);
        assert_eq!(go(&[("siguiente", 460), ("siguiente vídeo", 200)]), ["Suena(2)"]);
        assert_eq!(go(&[("cierra la pestaña", 300)]), Vec::<String>::new());
        assert_eq!(go(&[("cierra la pestaña", 700)]), ["Mano(Pestana(1))"]);
        assert_eq!(go(&[("minimiza", 300), ("minimiza esta ventana", 200)]), ["Mano(Ventana(1))"]);
        assert_eq!(go(&[("busca recetas", 300), ("busca recetas de lentejas en YouTube", 620)]), ["Busca(\"recetas de lentejas\", \"youtube\")"]);
        assert_eq!(go(&[("recuérdame llamar a Ana mañana a las cinco", 300)]), Vec::<String>::new());
        assert_eq!(go(&[("recuérdame llamar a Ana mañana a las cinco", 620)]), ["Evento(\"llamar a Ana mañana a las cinco\")"]);
        assert_eq!(go(&[("pon un temporizador de diez minutos", 620)]), ["Tempo(600)"]);
        assert_eq!(go(&[("abre Discord en la otra pantalla", 200), ("abre Discord en la otra pantalla a la derecha", 200)]), ["abre Discord en otra", "Discord der"]);
        assert_eq!(go(&[("pon Discord en la otra pantalla a la derecha", 200)]), ["abre Discord en otra", "Discord der"]);
        assert_eq!(go(&[("apaga el pc en una hora", 1000)]), Vec::<String>::new());
        assert!(!run(&["baja la página|"]).iter().any(|s| s.contains("Mano")));
    }
    #[test] fn con_calma() {
        // Cerrar espera a lo que viene detrás
        assert_eq!(run(&["cierra Discord|", "cierra Discord y abre Spotify|"]), ["cierra Discord", "abre Spotify"]);
        assert_eq!(run(&["cierra Discord|", "cierra Discord no|", "cierra Discord no Spotify|"]).last().unwrap(), "corrige: cierra Spotify");
        assert!(run(&["apaga el pc en una hora|"]).len() == 1);
        assert_eq!(run(&[]), Vec::<String>::new());
    }
    fn w(s: &str) -> Vec<String> { s.split_whitespace().map(String::from).collect() }
    #[test] fn dialogo() {
        for s in ["no", "No, por ahí no, por aquí", "para", "espera", "pero no", "mejor en Opera", "así no", "por ahí no", "ese no, el otro", "eso no", "vuelve atrás", "ay no, la otra"] { assert!(corrige(&w(s)), "{s}") }
        for s in ["abre también Discord", "y baja el volumen", "si no hay, créalo", "y luego pon música", "ahora la otra terminal", "vale", "pon una que no sea larga", ""] { assert!(!corrige(&w(s)), "{s}") }
        for s in ["para", "Para, para", "espera un momento", "no, para", "déjalo", "cancela todo", "Stop."] { assert!(basta(&w(s)), "{s}") }
        for s in ["para la música", "no", "cancela la reunión", "espera, abre Discord", "no, por aquí"] { assert!(!basta(&w(s)), "{s}") }
        for s in ["gracias", "Vale, gracias.", "eso es todo", "ya está, gracias", "nada más"] { assert!(adios(&w(s)), "{s}") }
        for s in ["dale las gracias a Ana", "ya está roto", "vale", "abre Discord gracias"] { assert!(!adios(&w(s)), "{s}") }
        for s in ["vale", "Perfecto.", "eh, bueno", "muy bien"] { assert!(vale(&w(s)), "{s}") }
        assert!(!vale(&w("vale, ahora la otra")));
    }
    #[test] fn trozos() {
        let cut = |s: &str| { let mut v = Vivo::default(); v.hear(s); v.clausula().map(|k| v.toks[..k].join(" ")) };
        assert_eq!(cut("Abre dos terminales de WSL de Kali y pon"), Some("Abre dos terminales de WSL de Kali".into()));
        assert_eq!(cut("pon una a escuchar con Netcat en el puerto 4444 y conecta la otra"), Some("pon una a escuchar con Netcat en el puerto 4444".into()));
        assert_eq!(cut("busca el tiempo y luego"), None);
        assert_eq!(cut("crea una carpeta prueba y luego abre la"), Some("crea una carpeta prueba".into()));
        for s in ["Abre dos terminales de WSL de Kali y", "Abre dos terminales de WSL de Kali", "escríbele a Ana que venga y abre la puerta", "haz una nota que diga compra pan y pon la mesa", "pon música y", "no pon la otra", "quiero que pongas eso", "haz que abra"] { assert_eq!(cut(s), None, "{s}") }
    }
    #[test] fn recolocar() {
        let f = |a: &str, b: &str, at: usize| remap(&w(a), &w(b), at);
        assert_eq!(f("abre dos terminables de", "abre dos terminales de Kali", 3), 3);
        assert_eq!(f("abre el cuaderno y", "abre cuaderno y pon", 3), 2);
        assert_eq!(f("pon la uno dos tres", "pon la 123 y luego", 5), 3);
        assert_eq!(f("abre spotify", "abre Spotify, ponlo", 2), 2);
        assert_eq!(f("", "hola", 0), 0); assert_eq!(f("a b c", "", 3), 0);
        assert_eq!(f("net cat en el puerto y", "Netcat en el puerto y conecta", 5), 4);
    }
    #[test] fn para_claude() {
        assert_eq!(run(&["abre Spotify y", "abre Spotify y busca vuelos a Roma|", "abre Spotify y busca vuelos a Roma para mayo|"]), ["abre Spotify", "claude: busca vuelos a Roma", "claude: para mayo"]);
        // Una pausa a media frase no la parte en dos
        let mut v = Vivo::default();
        for (t, q) in [("Llévate,", 494), ("Llévate, Claude, al", 170)] { v.hear(t); assert!(v.next(&sample(), q, false).is_none(), "{t}"); }
        v.hear("Llévate, Claude, al otro monitor.");
        assert_eq!(v.next(&sample(), 200, false).map(|t| show(&t)).unwrap(), "abre Claude en otra");
        let mut v = Vivo::default();
        v.hear("Llévate la foto al rincón");
        assert_eq!(v.next(&sample(), 460, false).map(|t| show(&t)).unwrap(), "claude: Llévate la foto al rincón");
        v.hear("Llévate la foto al rincón de abajo");
        assert_eq!(v.suyo().join(" "), "Llévate la foto al rincón de abajo");
        let mut v = Vivo::default();
        v.hear("Pon esto"); assert!(v.next(&sample(), 700, false).is_none());
        // El porqué no es otro encargo; lo que venga detrás con su verbo, sí
        assert_eq!(run(&["quita la música", "quita la música que me están llamando|"]), ["Suena(0)"]);
        assert_eq!(run(&["pon Discord en pantalla completa que no", "pon Discord en pantalla completa que no lo veo|"]).len(), 1);
        assert_eq!(run(&["quita la música|", "quita la música que quiero dormir y apaga la luz|"]), ["Suena(0)", "claude: apaga la luz"]);
        // Lo que hace Laya cuenta como hecho
        let mut v = Vivo::default();
        v.hear("ponme esto más flojito que"); v.hecha(vec![Orden::Sube(-10)]);
        v.hear("ponme esto más flojito que me duele la cabeza"); assert!(v.loose() == 0 && v.next(&sample(), 500, false).is_none());
        v.hear("ponme esto más flojito que me duele la cabeza y dime la hora"); assert!(v.loose() > 0);
        // Lo que ya ha hecho la barra no vuelve a contar
        let mut v = Vivo::default();
        for t in ["abre Spotify y", "abre Spotify y llévate el correo", "abre Spotify y llévate el correo al lado"] { v.hear(t); while v.next(&sample(), 500, false).is_some() {} }
        assert_eq!(v.suyo().join(" "), "llévate el correo al lado");
        // Dentro de un texto, lo que parece una orden no lo es
        assert_eq!(run(&["escríbele a Ana que", "escríbele a Ana que venga y abre Discord"]), ["claude: escríbele a Ana que venga y abre Discord"]);
    }
}
