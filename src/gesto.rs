//! Lo que más se pide de viva voz sobre lo que hay delante: vídeo, página, pestañas y ventana. La barra lo entiende sola y lo hace al momento, sin preguntarle a Claude.
use crate::directo::manda;
use crate::state::plain;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesto {
    /// Vídeo: a pantalla completa o no, subtítulos, y adelantar o retroceder tantas veces diez segundos.
    Entera(bool), Subs, Salta(i8),
    /// Página: ruedas hacia abajo (o arriba, en negativo), y del todo abajo o arriba.
    Rueda(i8), Tope(bool), Atras, Delante, Recarga,
    /// Pestaña: 0 nueva, 1 cerrar, 2 siguiente, 3 anterior, 4 volver a abrir la cerrada.
    Pestana(u8),
    /// La ventana de delante: 1 minimizar, 2 cerrar, 3 en grande.
    Ventana(u8),
}
use Gesto::*;

/// Sitios de vídeo que usan las mismas teclas.
const VIDEO: [&str; 9] = ["youtube", "twitch", "netflix", "prime video", "disney+", "hbo", "max |", "vimeo", "crunchyroll"];
pub fn video(title: &str) -> bool { let t = plain(title); VIDEO.iter().any(|k| t.contains(k)) }

impl Gesto {
    /// Lo que se ha dicho, ya sin mayúsculas ni acentos y con los números en cifras.
    pub fn parse(t: &[&str]) -> Option<Gesto> {
        let w: Vec<&str> = t.iter().copied().filter(|w| !matches!(*w, "el" | "la" | "los" | "las" | "un" | "una" | "de" | "del" | "a" | "al" | "en" | "por" | "favor" | "porfa" | "me" | "lo" | "esta" | "este" | "ahora" | "y" | "youtube" | "netflix" | "twitch" | "navegador")).collect();
        if w.is_empty() || w.len() > 6 { return None }
        let has = |v: &[&str]| w.iter().any(|x| v.contains(x));
        // Todas las palabras tienen que encajar: con una de más ya es otra cosa, y va a Claude
        let only = |v: &[&[&str]]| w.iter().all(|x| v.iter().any(|v| v.contains(x)));
        let said = t.join(" ");
        const VID: &[&str] = &["video", "videos", "pelicula", "peli", "serie", "capitulo", "directo"];
        const PON: &[&str] = &["pon", "ponme", "ponlo", "ponla", "ponmelo", "ponmela", "activa", "abre", "quiero", "ver", "pasa", "modo"];
        const QUITA: &[&str] = &["quita", "quitalo", "quitame", "sal", "salte", "desactiva", "cierra"];
        if has(&["pantalla"]) && has(&["completa"]) && only(&[&["pantalla", "completa"], PON, QUITA, VID]) { return Some(Entera(!has(QUITA))) }
        if has(&["subtitulos"]) && only(&[&["subtitulos"], PON, QUITA, VID]) { return Some(Subs) }
        // «adelanta 30 segundos», «retrocede un poco»
        const ADELANTA: &[&str] = &["adelanta", "adelantalo", "avanza"];
        const RETROCEDE: &[&str] = &["retrocede", "rebobina", "atrasa"];
        if has(ADELANTA) || has(RETROCEDE) {
            let n = w.iter().find_map(|x| x.parse::<u32>().ok());
            if !w.iter().all(|x| x.parse::<u32>().is_ok() || ADELANTA.contains(x) || RETROCEDE.contains(x) || VID.contains(x) || matches!(*x, "segundos" | "segundo" | "minuto" | "minutos" | "poco" | "poquito" | "mas" | "mucho")) { return None }
            let one = if has(&["minuto", "minutos"]) { 60 } else { 1 };
            let s = match n { Some(n) => n * one, None if one == 60 => 60, None if has(&["mucho"]) => 60, None => 10 };
            let k = s.div_ceil(10).clamp(1, 18) as i8;
            return Some(Salta(if has(RETROCEDE) { -k } else { k }))
        }
        const PESTANA: &[&str] = &["pestana", "pestanas"];
        // «cierra la pestaña de YouTube» puede no ser la que se ve
        if has(PESTANA) && !t.iter().any(|x| matches!(*x, "youtube" | "netflix" | "twitch")) {
            if has(&["nueva", "otra"]) && has(&["abre", "abreme", "crea"]) && only(&[PESTANA, &["nueva", "otra", "abre", "abreme", "crea"]]) || said == "pestana nueva" || said == "nueva pestana" { return Some(Pestana(0)) }
            if has(&["cierra", "cierrame", "quita"]) && only(&[PESTANA, &["cierra", "cierrame", "quita"]]) && w.len() == 2 && !has(&["pestanas"]) { return Some(Pestana(1)) }
            if has(&["siguiente"]) && only(&[PESTANA, &["siguiente", "pasa", "ve", "cambia"]]) { return Some(Pestana(2)) }
            if has(&["anterior"]) && only(&[PESTANA, &["anterior", "vuelve", "ve", "cambia"]]) { return Some(Pestana(3)) }
            if has(&["reabre", "recupera"]) && only(&[PESTANA, &["reabre", "recupera", "cerrada", "ultima"]]) { return Some(Pestana(4)) }
        }
        const PAG: &[&str] = &["pagina", "web"];
        if has(&["recarga", "refresca", "actualiza"]) && has(&["pagina", "web", "pestana"]) && only(&[PAG, PESTANA, &["recarga", "refresca", "actualiza"]]) || said == "recarga" { return Some(Recarga) }
        if has(&["atras"]) && only(&[PAG, &["atras", "vuelve", "ve", "vete", "pagina"]]) || has(&["anterior"]) && has(&["pagina"]) && only(&[PAG, &["anterior", "vuelve", "ve"]]) { return Some(Atras) }
        if has(&["adelante"]) && only(&[PAG, &["adelante", "ve", "vete"]]) { return Some(Delante) }
        // «baja un poco la página», «sube más arriba», «ve al final»
        const BAJA: &[&str] = &["baja", "bajame", "abajo", "final"];
        const SUBE: &[&str] = &["sube", "subeme", "arriba", "principio"];
        const VE: &[&str] = &["ve", "vete", "desplaza", "haz", "scroll", "hasta", "todo", "mas", "poco", "poquito", "mucho", "bastante"];
        if has(BAJA) != has(SUBE) && only(&[PAG, BAJA, SUBE, VE]) && (has(PAG) || has(&["scroll"]) || has(&["abajo", "arriba", "final", "principio"]) && has(&["baja", "sube", "bajame", "subeme", "ve", "vete"])) {
            let down = has(BAJA);
            if has(&["final", "principio", "todo", "hasta"]) { return Some(Tope(down)) }
            let n = if has(&["poco", "poquito"]) { 3 } else if has(&["mucho", "bastante"]) { 14 } else { 7 };
            return Some(Rueda(if down { n } else { -n }))
        }
        let (min, max) = (&["minimiza", "minimizala", "minimizalo"][..], &["maximiza", "maximizala", "maximizalo"][..]);
        // «minimiza» a secas puede ser el principio de «minimiza Discord»
        let what = has(&["ventana", "esto", "minimizala", "minimizalo", "maximizala", "maximizalo"]);
        if what && has(min) && only(&[min, &["ventana", "esto"]]) { return Some(Ventana(1)) }
        if what && has(max) && only(&[max, &["ventana", "esto"]]) { return Some(Ventana(3)) }
        if ["cierra esta ventana", "cierra la ventana", "cierra esto"].contains(&said.as_str()) { return Some(Ventana(2)) }
        None
    }
    pub fn closes(self) -> bool { matches!(self, Ventana(2) | Pestana(1)) }
    /// Solo tiene sentido en un navegador.
    pub fn web(self) -> bool { !matches!(self, Ventana(_)) }
    /// Las teclas que lo hacen y cuántas veces. `None`: no va con teclas, o en ese sitio no se sabe.
    pub fn keys(self, title: &str) -> Option<(&'static str, u8)> {
        let v = video(title);
        let yt = plain(title).contains("youtube");
        Some(match self {
            Entera(_) if v => ("f", 1), Subs if yt => ("c", 1),
            Salta(n) if yt => (if n > 0 { "l" } else { "j" }, n.unsigned_abs()), Salta(n) if v => (if n > 0 { "derecha" } else { "izquierda" }, n.unsigned_abs()),
            Tope(d) => (if d { "ctrl+fin" } else { "ctrl+inicio" }, 1),
            Atras => ("alt+izquierda", 1), Delante => ("alt+derecha", 1), Recarga => ("f5", 1),
            Pestana(k) => (["ctrl+t", "ctrl+w", "ctrl+tab", "ctrl+mayus+tab", "ctrl+mayus+t"][k as usize % 5], 1),
            _ => return None,
        })
    }
    pub fn show(self) -> (&'static str, String) { match self {
        Entera(true) => ("o_open", "Pantalla completa".into()), Entera(false) => ("o_open", "Salir de pantalla completa".into()), Subs => ("o_open", "Subtítulos".into()),
        Salta(n) => ("o_again", format!("{} {} segundos", if n > 0 { "Adelantar" } else { "Retroceder" }, n.unsigned_abs() as u32 * 10)),
        Rueda(n) => ("o_dedo", if n > 0 { "Bajar la página" } else { "Subir la página" }.into()), Tope(d) => ("o_dedo", if d { "Ir al final" } else { "Ir al principio" }.into()),
        Atras => ("web", "Página anterior".into()), Delante => ("web", "Página siguiente".into()), Recarga => ("o_again", "Recargar la página".into()),
        Pestana(k) => ("web", ["Pestaña nueva", "Cerrar la pestaña", "Pestaña siguiente", "Pestaña anterior", "Recuperar la pestaña"][k as usize % 5].into()),
        Ventana(k) => (if k == 2 { "o_x" } else { "o_open" }, ["", "Minimizar la ventana", "Cerrar la ventana", "Ventana en grande"][k as usize % 4].into()),
    } }
}
/// «busca recetas de lentejas en YouTube»: qué y dónde. Si detrás viene otro encargo («y abre el primero»), es de Claude.
pub fn busca(text: &str) -> Option<(String, &'static str)> {
    let raw: Vec<&str> = text.split_whitespace().collect();
    let n: Vec<String> = raw.iter().map(|w| plain(w).chars().filter(|c| c.is_alphanumeric()).collect()).collect();
    let mut i = n.iter().take_while(|w| matches!(w.as_str(), "" | "oye" | "vale" | "venga" | "y" | "luego" | "ahora" | "pues" | "a" | "ver")).count();
    if !matches!(n.get(i)?.as_str(), "busca" | "buscame" | "buscar") { return None }
    i += 1;
    let mut to = n.len();
    while to > i && matches!(n[to - 1].as_str(), "" | "porfa" | "gracias") { to -= 1 }
    if to >= i + 2 && n[to - 2] == "por" && n[to - 1] == "favor" { to -= 2 }
    let place = |w: &str| Some(match w { "youtube" => "youtube", "google" | "internet" | "navegador" | "chrome" | "opera" | "firefox" | "edge" => "google", "wikipedia" => "wikipedia", "maps" => "maps", _ => return None });
    let mut at = None;
    // Al final o justo detrás: «busca en YouTube…», «busca … en la Wikipedia»
    let head = |i: usize| { if n.get(i).map(String::as_str) != Some("en") { return None } let j = i + 1 + n.get(i + 1).is_some_and(|w| matches!(w.as_str(), "la" | "el" | "google")) as usize; for j in [j, i + 1] { if let Some(p) = n.get(j).and_then(|w| place(w)) { return Some((j + 1, p)) } } None };
    if let Some((j, p)) = head(i) { at = Some(p); i = j } else { for k in (i + 1..to).rev().take(4) { if let Some((j, p)) = head(k).filter(|x| x.0 == to) { let _ = j; at = Some(p); to = k; break } } }
    if i >= to { return None }
    // Archivos, notas, correos o algo de un programa no están en internet; y lo que lleva otro encargo dentro, tampoco es solo buscar
    if at.is_none() && n[i..to].iter().any(|w| matches!(w.as_str(), "archivo" | "archivos" | "carpeta" | "documento" | "pdf" | "foto" | "fotos" | "descargas" | "correo" | "mensaje" | "nota" | "notas" | "app" | "ventana" | "pestana" | "discord" | "spotify" | "steam" | "cancion" | "aqui" | "pagina" | "mi" | "mis")) { return None }
    if (i..to).any(|k| matches!(n[k].as_str(), "en" | "dentro") && k + 1 < to && at.is_none() && k + 3 > to) { return None }
    if (i + 1..to).any(|k| matches!(n[k - 1].as_str(), "y" | "luego" | "despues" | "e") && (manda(&n[k]) || n[k].ends_with("me") || n[k].ends_with("lo"))) { return None }
    let q = raw[i..to].join(" ");
    let q = q.trim_matches(|c: char| ".,;:¿?¡!«»\"".contains(c)).trim();
    (q.chars().count() > 1).then(|| (q.to_string(), at.unwrap_or("google")))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(s: &str) -> Option<Gesto> { let s = plain(s); Gesto::parse(&s.split_whitespace().collect::<Vec<_>>()) }
    #[test] fn frases() {
        for (s, x) in [("pon el vídeo de YouTube en pantalla completa", Entera(true)), ("pantalla completa", Entera(true)), ("ponlo en pantalla completa", Entera(true)), ("quita la pantalla completa", Entera(false)), ("sal de pantalla completa", Entera(false)),
            ("pon los subtítulos", Subs), ("adelanta el vídeo", Salta(1)), ("adelanta 30 segundos", Salta(3)), ("retrocede 1 minuto", Salta(-6)), ("retrocede un poco", Salta(-1)),
            ("baja un poco la página", Rueda(3)), ("baja la página", Rueda(7)), ("sube la página", Rueda(-7)), ("baja más abajo", Rueda(7)), ("ve al final de la página", Tope(true)), ("sube arriba del todo", Tope(false)),
            ("abre una pestaña nueva", Pestana(0)), ("cierra la pestaña", Pestana(1)), ("cierra esta pestaña", Pestana(1)), ("siguiente pestaña", Pestana(2)), ("vuelve a la pestaña anterior", Pestana(3)), ("reabre la pestaña cerrada", Pestana(4)),
            ("vuelve atrás", Atras), ("atrás", Atras), ("recarga la página", Recarga), ("minimiza esta ventana", Ventana(1)), ("maximiza la ventana", Ventana(3)), ("cierra esta ventana", Ventana(2))] { assert_eq!(g(s), Some(x), "{s}") }
        for s in ["pon Discord en pantalla completa", "baja", "baja el volumen", "sube Spotify", "sube más", "ponlo abajo", "cierra la pestaña de YouTube", "cierra las pestañas", "minimiza Discord", "minimiza", "maximiza", "busca la página", "abre la página de Netflix", "pon la siguiente canción", "cierra", "adelante", "pon el vídeo del gato", "adelanta la reunión", "actualiza", "baja la música", "abre la web"] { let r = g(s); assert!(r.is_none() || s == "adelante", "{s}: {r:?}") }
    }
    #[test] fn teclas() {
        assert_eq!(Entera(true).keys("Pan - YouTube - Opera"), Some(("f", 1)));
        assert_eq!(Entera(true).keys("Noticias - Opera"), None);
        assert_eq!(Salta(-3).keys("Pan - YouTube"), Some(("j", 3)));
        // Todas las combinaciones existen
        for x in [Entera(true), Subs, Salta(2), Tope(true), Tope(false), Atras, Delante, Recarga, Pestana(0), Pestana(1), Pestana(2), Pestana(3), Pestana(4)] { assert!(crate::manos::combo(x.keys("a - YouTube").unwrap().0).is_ok(), "{x:?}") }
    }
    #[test] fn buscar() {
        let b = |s: &str| busca(s).map(|(q, e)| format!("{e}: {q}"));
        for (s, x) in [("busca recetas de lentejas en YouTube", "youtube: recetas de lentejas"), ("Búscame vuelos baratos a Roma.", "google: vuelos baratos a Roma"), ("busca en YouTube cómo se hace pan", "youtube: cómo se hace pan"), ("busca en la Wikipedia el aeroplano", "wikipedia: el aeroplano"), ("busca el aeroplano en la wikipedia, por favor", "wikipedia: el aeroplano"), ("busca pan y mantequilla", "google: pan y mantequilla"), ("busca en Google Maps una farmacia", "maps: una farmacia")] { assert_eq!(b(s).as_deref(), Some(x), "{s}") }
        for s in ["busca en YouTube pan y pon el primero", "busca pan y ábreme el segundo", "busca", "busca en YouTube", "busca el PDF de la factura", "busca mis fotos", "abre YouTube", "busca una silla en Amazon", "busca una canción tranquila"] { assert_eq!(b(s), None, "{s}") }
    }
}
