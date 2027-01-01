//! Lo de siempre, dicho como se habla: «ponme el Discord a pantalla completa, que no lo veo», «quítame Spotify de en medio».
//! No adivina: cada palabra tiene que encajar en algo. Con una de más, la frase es de Laya o de Claude.
use crate::habla::{panel_of, Como, Donde, Quien, Voc};
use crate::ordenes::Orden;

/// Lo que se hace con una ventana: la de una app o, sin decir cuál, la de delante.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ven {
    /** A pantalla completa de verdad donde se pueda (vídeo y navegador); en lo demás, en grande. */ Completa(bool),
    Grande, Mini, Trae, Restaura, Cierra,
    /** En esa parte y esa pantalla. */ Pon([f32; 4], Option<Donde>),
}
pub const TODA: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
impl Ven {
    pub fn show(self, name: &str) -> (&'static str, String) {
        let t = match self {
            Ven::Completa(true) => format!("{name} a pantalla completa"), Ven::Completa(false) => format!("{name}: salir de pantalla completa"), Ven::Grande => format!("{name} en grande"),
            Ven::Mini => format!("Minimizar {name}"), Ven::Trae => format!("Traer {name}"), Ven::Restaura => format!("Devolver {name} a su tamaño"), Ven::Cierra => format!("Cerrar {name}"), Ven::Pon(..) => format!("Colocar {name}"),
        };
        (if self == Ven::Cierra { "o_x" } else { "o_open" }, t)
    }
}

/// Las páginas de Ajustes de Windows que más se buscan: cómo se llaman, cómo se abren y cómo las piden.
pub const AJUSTES: [(&str, &str, &[&str]); 21] = [
    ("Bluetooth", "bluetooth", &["bluetooth", "dispositivos"]), ("Wi-Fi", "network-wifi", &["wifi", "wi fi"]), ("Red e internet", "network", &["red", "internet", "red e internet"]), ("VPN", "network-vpn", &["vpn"]),
    ("Pantalla", "display", &["pantalla", "pantallas", "monitor", "monitores", "resolucion", "brillo"]), ("Luz nocturna", "nightlight", &["luz nocturna"]), ("Sonido", "sound", &["sonido", "audio", "altavoces", "microfono"]),
    ("Notificaciones de Windows", "notifications", &["notificaciones", "avisos"]), ("Energía", "powersleep", &["energia", "suspension", "bateria"]), ("Almacenamiento", "storagesense", &["almacenamiento", "disco", "espacio"]),
    ("Personalización", "personalization", &["personalizacion", "tema", "temas"]), ("Fondo de Windows", "personalization-background", &["fondo", "fondo de pantalla"]), ("Colores", "colors", &["colores", "modo oscuro"]),
    ("Aplicaciones instaladas", "appsfeatures", &["aplicaciones", "apps", "programas"]), ("Aplicaciones de inicio", "startupapps", &["inicio", "arranque"]), ("Aplicaciones predeterminadas", "defaultapps", &["aplicaciones predeterminadas", "apps predeterminadas"]),
    ("Ratón", "mousetouchpad", &["raton"]), ("Teclado", "keyboard", &["teclado"]), ("Impresoras", "printers", &["impresora", "impresoras"]), ("Fecha y hora", "dateandtime", &["fecha y hora", "hora", "fecha"]),
    ("Windows Update", "windowsupdate", &["windows update", "actualizaciones", "actualizaciones de windows"]),
];
pub fn ajuste(n: &str) -> Option<usize> { let n = crate::state::plain(n.trim()); AJUSTES.iter().position(|a| a.2.contains(&n.as_str()) || crate::state::plain(a.0) == n) }

#[derive(Clone, Copy, PartialEq, Debug)]
enum V { Pon, Lleva, Maxi, Mini, Trae, Ve, Quita, Sal, Cierra, Abre, Restaura, Quiero }
fn verbo(w: &str) -> Option<V> { Some(match w {
    "pon" | "poner" | "deja" | "coloca" | "haz" | "pasa" | "cambia" => V::Pon,
    "manda" | "echa" | "lleva" | "mueve" | "tira" | "arrima" => V::Lleva,
    "maximiza" | "maximizar" | "agranda" | "amplia" => V::Maxi,
    "minimiza" | "minimizar" | "esconde" | "oculta" => V::Mini,
    "trae" | "ensena" | "muestra" | "saca" => V::Trae,
    "ve" | "vuelve" => V::Ve,
    "quita" | "aparta" => V::Quita, "sal" => V::Sal, "cierra" | "cerrar" => V::Cierra,
    "abre" | "abrir" | "arranca" | "enciende" | "lanza" | "inicia" | "ejecuta" | "mete" | "entra" => V::Abre,
    "restaura" | "recupera" => V::Restaura, "quiero" | "quiere" => V::Quiero, _ => return None,
}) }
/// El verbo sin lo que lleva pegado, y si dentro iba un «lo» o «la»: «pónmelo» es «pon» con «lo».
fn suelto(w: &str) -> Option<(V, bool)> {
    if let Some(v) = verbo(w) { return Some((v, false)) }
    for (e, it) in [("melo", true), ("mela", true), ("telo", true), ("tela", true), ("me", false), ("te", false), ("nos", false), ("lo", true), ("la", true), ("le", false)] {
        if let Some(v) = w.strip_suffix(e).and_then(verbo) { return Some((v, it)) }
    }
    None
}
/// Lo que se quita sin que cambie nada: a quién, por favor, qué clase de cosa es…
fn paja(w: &str) -> bool { matches!(w, "el" | "la" | "los" | "las" | "un" | "una" | "a" | "al" | "en" | "de" | "del" | "me" | "te" | "porfa" | "ahora" | "ya" | "bien" | "anda" | "venga" | "oye" | "vale" | "puedes" | "podrias" | "ventana" | "app" | "aplicacion" | "programa" | "juego" | "cliente" | "hacia" | "para" | "parte" | "mitad" | "lado" | "ver" | "momento" | "momentito" | "mismo" | "todo" | "mas") }

/// Volumen y sonido en general.
fn sonido(t: &[&str]) -> Option<Orden> {
    let has = |v: &[&str]| t.iter().any(|w| v.contains(w));
    let only = |v: &[&[&str]]| t.iter().all(|w| matches!(*w, "el" | "la" | "lo" | "los" | "del" | "de" | "al" | "a" | "en" | "me" | "todo" | "ya" | "ahora" | "por" | "favor" | "porfa" | "esto") || v.iter().any(|v| v.contains(w)));
    const COSA: &[&str] = &["volumen", "sonido", "audio", "musica"];
    const PC: &[&str] = &["pc", "ordenador", "equipo", "windows"];
    const PON: &[&str] = &["pon", "ponme", "ponlo", "deja", "dejame", "dejalo", "quiero", "sube", "subeme", "subelo", "baja", "bajame", "bajalo"];
    if has(COSA) && has(PON) && only(&[COSA, PON, &["mitad", "maximo", "tope", "minimo"]]) {
        if has(&["mitad"]) { return Some(Orden::Volumen(50)) }
        if has(&["maximo", "tope"]) { return Some(Orden::Volumen(100)) }
        if has(&["minimo"]) { return Some(Orden::Volumen(5)) }
    }
    const CALLA: &[&str] = &["silencia", "silenciame", "mutea", "calla"];
    const QUITA: &[&str] = &["quita", "quitame", "quitale", "apaga", "corta"];
    if has(CALLA) && (has(PC) || has(&["sonido", "todo"])) && only(&[CALLA, PC, &["sonido"]]) || has(QUITA) && has(&["sonido", "audio"]) && only(&[QUITA, PC, &["sonido", "audio"]]) || has(&["silencio"]) && has(&["pon", "deja"]) && has(PC) && only(&[PC, &["pon", "deja", "silencio"]]) { return Some(Orden::Silencio(true)) }
    if has(&["vuelve", "pon", "ponme", "activa", "devuelve", "devuelveme", "enciende"]) && has(&["sonido", "audio"]) && only(&[&["vuelve", "poner", "pon", "ponme", "activa", "activar", "devuelve", "devuelveme", "enciende", "sonido", "audio"], PC]) || has(QUITA) && has(&["silencio"]) && only(&[QUITA, &["silencio"], PC]) { return Some(Orden::Silencio(false)) }
    // «bájame la música un poco», «sube un pelín el volumen»
    const SUBE: &[&str] = &["sube", "subeme", "subele"];
    const BAJA: &[&str] = &["baja", "bajame", "bajale"];
    const CUANTO: &[&str] = &["un", "poco", "poquito", "pelin", "pelo", "mas", "mucho", "bastante"];
    if has(COSA) && has(SUBE) != has(BAJA) && only(&[COSA, SUBE, BAJA, CUANTO]) {
        let n = if has(&["poco", "poquito", "pelin", "pelo"]) { 5 } else if has(&["mucho", "bastante"]) { 25 } else { 10 };
        return Some(Orden::Sube(if has(SUBE) { n } else { -n }))
    }
    None
}
fn musica(t: &str) -> Option<u8> { Some(match t {
    "para la musica" | "pausa la musica" | "corta la musica" | "quita la musica" | "quitame la musica" | "apaga la musica" | "pausame la musica" | "parame la musica" | "deten la musica" | "para la cancion" | "pausa la cancion" | "para spotify" | "pausa spotify" | "para el spotify" | "pausa el spotify" | "quita esta cancion" => 0,
    "sigue con la musica" | "vuelve a poner la musica" | "continua la musica" | "continua con la musica" | "reanuda spotify" | "dale al play a la musica" | "ponme la musica" | "ponme musica" | "devuelveme la musica" => 1,
    "pasa la musica" | "pasa esta cancion" | "pasame la cancion" | "pasame de cancion" | "pasame esta cancion" | "salta la cancion" | "salta esta cancion" | "salta de cancion" | "pon otra cancion" | "ponme otra cancion" | "cambia de cancion" | "cambia la cancion" | "cambiame la cancion" | "pon la siguiente" | "ponme la siguiente" | "pon la siguiente cancion" | "ponme la siguiente cancion" | "la siguiente" | "la siguiente cancion" | "pasa a la siguiente" | "pasa a la siguiente cancion" => 2,
    "reproduce la cancion anterior" | "pon la cancion anterior" | "ponme la cancion anterior" | "ponme la anterior" | "vuelve a la cancion anterior" | "la cancion anterior" | "la anterior" | "pon la cancion de antes" | "ponme la cancion de antes" | "pon la de antes" | "ponme la de antes" | "vuelve a la de antes" | "vuelve a poner la de antes" | "vuelve a la cancion de antes" => 3,
    _ => return None,
}) }
/// Sin la explicación ni la cortesía del final: «quita la música | que me llaman», «… | un momento, por favor».
fn limpia<'a, 'b>(t: &'a [&'b str]) -> &'a [&'b str] {
    let mut t = crate::carril::motivo(t).filter(|k| crate::directo::porque(&t[*k..])).map_or(t, |k| &t[..k]);
    while let Some(w) = t.first() { if matches!(*w, "oye" | "vale" | "venga" | "anda" | "porfa" | "puedes" | "podrias" | "y") { t = &t[1..] } else { break } }
    loop {
        let n = t.len();
        for e in [&["por", "favor"][..], &["un", "momento"], &["un", "momentito"], &["un", "rato"], &["ahora", "mismo"], &["porfa"], &["ya"], &["ahora"], &["anda"], &["venga"], &["gracias"]] { if t.len() > e.len() && t.ends_with(e) { t = &t[..t.len() - e.len()] } }
        if t.len() == n { return t }
    }
}
/// Lo que tiene que mirarse antes que la música y los nombres sueltos, porque se le parece.
pub fn antes(t: &[&str]) -> Option<Orden> {
    let t = limpia(t);
    let s = t.join(" ");
    if let Some(k) = musica([" en spotify", " de spotify"].iter().find_map(|e| s.strip_suffix(e)).unwrap_or(&s)) { return Some(Orden::Suena(k)) }
    if matches!(s.as_str(), "bloquea el ordenador" | "bloqueame el ordenador" | "bloqueame el pc" | "bloquea el equipo" | "bloquea la pantalla" | "bloquea la sesion") { return Some(Orden::Bloquear) }
    // «ponme diez minutos para la pasta»
    if t.len() > 2 && matches!(t[0], "pon" | "ponme" | "avisame") {
        let n = t[1..].iter().take_while(|w| w.chars().all(|c| c.is_ascii_digit()) || matches!(**w, "media" | "hora" | "horas" | "minuto" | "minutos" | "y" | "en" | "un" | "una")).count() + 1;
        let own = t[1..n].iter().any(|w| matches!(*w, "minuto" | "minutos" | "hora" | "horas"));
        if own && (n == t.len() || t[n] == "para" && t.len() <= n + 6 && !t.contains(&"y")) { if let Some(Orden::Tempo(s)) = crate::ordenes::parse(&format!("temporizador de {}", t[1..n].iter().filter(|w| !matches!(**w, "en" | "un" | "una")).copied().collect::<Vec<_>>().join(" ")), Default::default(), &[], None).filter(|o| *o != Orden::Tempo(0)) { return Some(Orden::Tempo(s)) } }
    }
    // «haz una captura», «sácame un recorte de pantalla»
    const FOTO: [&str; 4] = ["captura", "recorte", "pantallazo", "capturame"];
    if t.iter().any(|w| FOTO.contains(w)) && t.iter().all(|w| FOTO.contains(w) || matches!(*w, "haz" | "hazme" | "saca" | "sacame" | "toma" | "quiero" | "hacer" | "un" | "una" | "de" | "la" | "pantalla")) { return Some(Orden::Recorte) }
    // «abre los ajustes de bluetooth»
    if let Some(k) = t.iter().position(|w| matches!(*w, "ajustes" | "configuracion" | "opciones")) {
        if k > 0 && k <= 3 && matches!(suelto(t[0]), Some((V::Abre | V::Pon | V::Trae | V::Ve | V::Lleva, _))) && t[1..k].iter().all(|w| paja(w)) {
            let mut r = &t[k + 1..];
            while r.first().is_some_and(|w| matches!(*w, "de" | "del" | "la" | "el" | "los" | "las")) { r = &r[1..] }
            if let Some(k) = ajuste(&r.join(" ")).filter(|_| !r.is_empty()) { return Some(Orden::Ajuste(k)) }
        }
    }
    // «no se oye nada, súbelo»
    if (3..8).contains(&t.len()) && t[0] == "no" && matches!(t[t.len() - 1], "subelo" | "sube" | "subele" | "subeme") && t[1..t.len() - 1].iter().all(|w| matches!(*w, "se" | "oye" | "escucha" | "oigo" | "escucho" | "nada" | "bien" | "lo" | "casi" | "y" | "me")) && t.iter().any(|w| matches!(*w, "oye" | "escucha" | "oigo" | "escucho")) { return Some(Orden::Sube(10)) }
    sonido(t)
}
/// Lo que Claude puede hacer de un toque en la ventana de delante: cómo se llama y qué tecla es.
/// Los que admiten un texto lo escriben detrás y le dan a Intro.
pub const ATAJOS: [(&str, &str); 26] = [
    ("nueva_pestana", "ctrl+t"), ("cerrar_pestana", "ctrl+w"), ("reabrir_pestana", "ctrl+mayus+t"), ("pestana_siguiente", "ctrl+tab"), ("pestana_anterior", "ctrl+mayus+tab"),
    ("direccion", "ctrl+l"), ("buscar_aqui", "ctrl+f"), ("ir_a_chat", "ctrl+k"), ("atras", "alt+izquierda"), ("adelante", "alt+derecha"), ("recargar", "f5"), ("descargas", "ctrl+j"), ("historial", "ctrl+h"),
    ("acercar", "ctrl+mas"), ("alejar", "ctrl+menos"), ("zoom_normal", "ctrl+0"), ("principio", "ctrl+inicio"), ("final", "ctrl+fin"),
    ("video_pausa", "k"), ("video_subtitulos", "c"), ("video_adelantar", "l"), ("video_retroceder", "j"),
    ("seleccionar_todo", "ctrl+a"), ("deshacer", "ctrl+z"), ("rehacer", "ctrl+y"), ("guardar", "ctrl+s"),
];
pub fn atajo(n: &str) -> Option<&'static str> { ATAJOS.iter().find(|a| a.0 == n).map(|a| a.1) }
/// En los que tiene sentido escribir algo detrás.
pub const CON_TEXTO: [&str; 4] = ["nueva_pestana", "direccion", "buscar_aqui", "ir_a_chat"];
/// Ventanas y programas. Se prueba al final, cuando nada más ha entendido la frase.
pub fn entiende(t: &[&str], voc: &Voc) -> Option<Orden> {
    let t = limpia(t);
    if t.is_empty() || t.len() > 14 { return None }
    // «enséñame las notificaciones»
    if let Some((V::Trae | V::Abre | V::Pon | V::Quiero, false)) = suelto(t[0]) {
        let mut r = &t[1..];
        while r.first().is_some_and(|w| matches!(*w, "el" | "la" | "los" | "las" | "ver")) { r = &r[1..] }
        if let Some(p) = panel_of(&r.join(" ")) { return Some(Orden::Panel(p)) }
    }
    let (mut verb, mut it, mut apps): (Option<V>, bool, Vec<Quien>) = (None, false, vec![]);
    let (mut full, mut big, mut front, mut away) = (false, false, false, false);
    let (mut side, mut at): (Option<[f32; 4]>, Option<Donde>) = (None, None);
    let mut k = 0;
    'w: while k < t.len() {
        let r = &t[k..];
        for (p, w) in [(&["pantalla", "completa"][..], 0), (&["pantalla", "entera"], 0), (&["toda", "la", "pantalla"], 0), (&["en", "grande"], 1), (&["a", "lo", "grande"], 1), (&["bien", "grande"], 1), (&["maximizado"], 1), (&["maximizada"], 1), (&["al", "frente"], 2), (&["por", "delante"], 2), (&["delante"], 2), (&["en", "primer", "plano"], 2), (&["por", "encima"], 2), (&["encima"], 2), (&["de", "en", "medio"], 3), (&["del", "medio"], 3), (&["de", "ahi"], 3), (&["de", "aqui"], 3), (&["por", "favor"], 4)] {
            if r.starts_with(p) { match w { 0 => full = true, 1 => big = true, 2 => front = true, 3 => away = true, _ => {} } k += p.len(); continue 'w }
        }
        // Antes la pantalla que el lado: «a la pantalla izquierda»
        if at.is_none() { if let Some((d, n)) = voc.sitio(r) { at = Some(d); k += n; continue } }
        if side.is_none() { if let Some(z) = match r[0] { "izquierda" | "izquierdo" => Some([0.0, 0.0, 0.5, 1.0]), "derecha" | "derecho" => Some([0.5, 0.0, 0.5, 1.0]), "arriba" => Some([0.0, 0.0, 1.0, 0.5]), "abajo" => Some([0.0, 0.5, 1.0, 0.5]), "centro" => Some([0.15, 0.08, 0.7, 0.84]), _ => None } { side = Some(z); k += 1; continue } }
        // El verbo va delante; solo «quiero» y «puedes» llevan otro detrás
        if verb.is_none() || verb == Some(V::Quiero) && apps.is_empty() { if let Some((v, x)) = suelto(r[0]) { verb = Some(v); it |= x; k += 1; continue } }
        if let Some((q, n)) = voc.programa(r) { if !apps.contains(&q) { apps.push(q) } k += n; continue }
        if matches!(r[0], "esto" | "esta" | "este" | "eso" | "lo") { it = true; k += 1; continue }
        // Una coma suena a «y»: vale tras el verbo o delante de «a la…»
        if r[0] == "y" && k > 0 && (suelto(t[k - 1]).is_some() || r.get(1).is_some_and(|w| matches!(*w, "a" | "al" | "en" | "hacia"))) { k += 1; continue }
        if !paja(r[0]) { return None }
        // «la ventana» a secas es la de delante
        if r[0] == "ventana" && apps.is_empty() { it = true }
        k += 1
    }
    if apps.len() > 1 && !matches!(verb, Some(V::Abre | V::Cierra)) || it && !apps.is_empty() && !matches!(verb, Some(V::Pon | V::Lleva)) { return None }
    let who = apps.first().cloned();
    let some = who.is_some() || it;
    let ven = |v: Ven| Some(Orden::Ven(who.clone(), v));
    let put = |z: Option<[f32; 4]>, at: Option<Donde>| match &who { Some(q) => Some(Orden::Abrir(vec![q.clone()], Como { zone: z, at, ..Default::default() })), None => Some(Orden::Ven(None, Ven::Pon(z.unwrap_or(TODA), at))) };
    // Un lado y a la vez en grande no tiene sentido
    if side.is_some() && (full || big) || front && (full || big || side.is_some()) { return None }
    match verb {
        Some(V::Quita | V::Sal) if full && at.is_none() => ven(Ven::Completa(false)),
        Some(V::Quita) if away && some && !full && !big && side.is_none() && at.is_none() => ven(Ven::Mini),
        _ if away => None,
        Some(V::Mini) if some && !full && !big && side.is_none() && at.is_none() => ven(Ven::Mini),
        Some(V::Restaura) if some && !full && !big && side.is_none() && at.is_none() => ven(Ven::Restaura),
        Some(V::Cierra) if !full && !big && side.is_none() && at.is_none() => if !apps.is_empty() { Some(Orden::Cerrar(apps)) } else if it { ven(Ven::Cierra) } else { None },
        Some(V::Quita | V::Sal | V::Mini | V::Restaura | V::Cierra) => None,
        _ if full || big => if at.is_some() { put(Some(TODA), at) } else if full { ven(Ven::Completa(true)) } else if some { ven(Ven::Grande) } else { None },
        Some(V::Maxi) if some && side.is_none() => if at.is_some() { put(Some(TODA), at) } else { ven(Ven::Grande) },
        Some(V::Abre) if !apps.is_empty() => Some(Orden::Abrir(apps, Como { zone: side, at, ..Default::default() })),
        Some(V::Pon | V::Lleva | V::Quiero | V::Trae) if some && (side.is_some() || at.is_some()) => put(side, at),
        Some(V::Trae | V::Ve) if who.is_some() && side.is_none() && at.is_none() => ven(Ven::Trae),
        // «pon Opera delante», «Opera al frente»
        Some(V::Pon | V::Lleva | V::Quiero) if front && some => ven(Ven::Trae),
        None if front && who.is_some() && side.is_none() && at.is_none() => ven(Ven::Trae),
        // «pásame a Discord», «cambia a Spotify»
        Some(V::Pon) if who.is_some() && !it && t.iter().skip(1).take(2).any(|w| matches!(*w, "a" | "al")) && side.is_none() && at.is_none() => ven(Ven::Trae),
        _ => None,
    }
}
/// Cuánto rato, dicho en medio de otra cosa: «ponme diez minutos para la pasta».
pub fn rato(t: &str, voc: &Voc) -> Option<u32> {
    let w = crate::habla::words(t);
    let k = w.iter().position(|x| x.chars().all(|c| c.is_ascii_digit()) || matches!(x.as_str(), "media"))?;
    let mut e = k + 1;
    while e < w.len() && e < k + 5 && (matches!(w[e].as_str(), "minuto" | "minutos" | "hora" | "horas" | "segundo" | "segundos" | "y" | "media") || w[e].chars().all(|c| c.is_ascii_digit())) { e += 1 }
    if e == k + 1 { return None }
    match voc.parse(&format!("temporizador de {}", w[k..e].join(" ").trim_end_matches(" y")))?.pop()? { Orden::Tempo(s) if s > 0 => Some(s), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Option<Orden> { crate::habla::sample().parse(s).filter(|v| v.len() == 1).map(|mut v| v.remove(0)) }
    fn v(s: &str) -> Option<(String, Ven)> { match p(s) { Some(Orden::Ven(q, v)) => Some((q.map_or("-".into(), |q| q.name), v)), _ => None } }
    #[test] fn ventanas() {
        for (s, n, x) in [("pon Discord en pantalla completa", "Discord", Ven::Completa(true)), ("ponme el Discord a pantalla completa por favor", "Discord", Ven::Completa(true)), ("Discord a pantalla completa", "Discord", Ven::Completa(true)), ("ponme esto a pantalla completa que no lo veo", "-", Ven::Completa(true)), ("quita Discord de pantalla completa", "Discord", Ven::Completa(false)),
            ("maximízame el Discord", "Discord", Ven::Grande), ("quiero ver el Spotify a lo grande", "Spotify", Ven::Grande), ("minimiza Discord", "Discord", Ven::Mini), ("quítame el Discord de en medio", "Discord", Ven::Mini), ("trae Spotify al frente", "Spotify", Ven::Trae), ("pásame a Discord", "Discord", Ven::Trae), ("restaura Discord", "Discord", Ven::Restaura),
            ("llévate esto a la otra pantalla", "-", Ven::Pon(TODA, Some(Donde::Una(0)))), ("pon esto a la izquierda", "-", Ven::Pon([0.0, 0.0, 0.5, 1.0], None))] { assert_eq!(v(s), Some((n.into(), x)), "{s}") }
        assert!(matches!(p("mándame el Spotify a la izquierda"), Some(Orden::Abrir(q, c)) if q[0].name == "Spotify" && c.zone == Some([0.0, 0.0, 0.5, 1.0])));
        assert!(matches!(p("Llévate, Discord, al otro monitor."), Some(Orden::Abrir(q, c)) if q[0].name == "Discord" && c.at == Some(Donde::Una(0))));
        assert!(matches!(p("abre el cliente de Steam"), Some(Orden::Abrir(q, _)) if q[0].name == "Steam"));
        assert!(matches!(p("ciérrame el Spotify que no lo uso"), Some(Orden::Cerrar(q)) if q[0].name == "Spotify"));
    }
    #[test] fn lo_demas() {
        for (s, o) in [("quita la música que me llaman", Orden::Suena(0)), ("pon la canción anterior", Orden::Suena(3)), ("pon el volumen a la mitad", Orden::Volumen(50)), ("silencia el ordenador", Orden::Silencio(true)), ("vuelve a poner el sonido", Orden::Silencio(false)), ("bájame la música un poco", Orden::Sube(-5)),
            ("bloquéame el ordenador", Orden::Bloquear), ("hazme un recorte de pantalla", Orden::Recorte), ("abre los ajustes de bluetooth", Orden::Ajuste(0)), ("abre la configuración de la pantalla", Orden::Ajuste(4)), ("enséñame las notificaciones", Orden::Panel(crate::ui::P::Notifs))] { assert_eq!(p(s), Some(o), "{s}") }
        assert_eq!(rato("ponme diez minutos para la pasta", &crate::habla::sample()), Some(600));
        assert_eq!(rato("ponme una alarma para la pasta", &crate::habla::sample()), None);
    }
    /// Lo que se le parece y es otra cosa: aquí no encaja nada.
    #[test] fn cortas() { for t in [&[][..], &["no"], &["porfa"], &["y"], &["por", "favor"], &["pon"], &["sube"], &["ajustes"]] { antes(t); let v = crate::habla::sample(); entiende(t, &v); rato(&t.join(" "), &v); } }
    #[test] fn nada_de_mas() {
        for s in ["cómo se pone Discord en pantalla completa", "no pongas Discord en pantalla completa", "ayer puse Discord en pantalla completa y se colgó", "por qué se minimiza Discord solo", "quita Spotify que me molesta", "abre Word y escribe una carta", "trae el mensaje de Discord a la nota", "resume esta página y ponla a la izquierda", "maximiza", "minimiza", "cierra la pestaña de Discord", "quita el sonido de Discord", "sube el sonido del vídeo de Discord", "haz una captura de Discord y mándala"] { let r = p(s); assert!(r.is_none(), "{s}: {r:?}") }
    }
}
