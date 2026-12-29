//! Entiende frases de calendario: "en dos semanas canto en el karaoke a las 2", "gimnasio todos los lunes de 7 a 8".
use crate::state::{Date, Now, DIAS_L, MESES};
use serde::{Deserialize, Serialize};

/// Cada cuánto se repite algo. `Days` es una máscara: bit 0 = lunes.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Rep { #[default] No, Days(u8), Every(u16), Month(u16), Year }
impl Rep {
    /// ¿Toca el día `d` algo que empezó el día `from`?
    pub fn on(self, from: Date, d: Date) -> bool {
        if d < from { return false }
        let last = month_len(d);
        match self {
            Rep::No => d == from,
            Rep::Days(m) => m >> d.wd() & 1 == 1,
            Rep::Every(n) => (d.num() - from.num()) % n.max(1) as i64 == 0,
            Rep::Month(n) => ((d.y - from.y) * 12 + d.m as i32 - from.m as i32) % n.max(1) as i32 == 0 && d.d == from.d.min(last),
            Rep::Year => d.m == from.m && d.d == from.d.min(last),
        }
    }
    pub fn label(self) -> String {
        match self {
            Rep::No => String::new(),
            Rep::Days(127) | Rep::Every(1) => "cada día".into(),
            Rep::Days(31) => "lun a vie".into(),
            Rep::Days(m) if m.count_ones() == 1 => format!("cada {}", DIAS_L[m.trailing_zeros() as usize % 7].to_lowercase()),
            Rep::Days(m) => (0..7).filter(|k| m >> k & 1 == 1).map(|k| crate::state::DIAS[k]).collect::<Vec<_>>().join(", "),
            Rep::Every(7) => "cada semana".into(),
            Rep::Every(n) if n % 7 == 0 => format!("cada {} semanas", n / 7),
            Rep::Every(n) => format!("cada {n} días"),
            Rep::Month(1) => "cada mes".into(),
            Rep::Month(n) => format!("cada {n} meses"),
            Rep::Year => "cada año".into(),
        }
    }
}
#[derive(Debug, PartialEq, Clone, Default)]
pub struct Parsed { pub title: String, pub date: Option<Date>, pub time: Option<u16>, pub end: Option<u16>, pub rep: Rep }

pub fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c }).collect()
}
fn month_len(d: Date) -> u8 { Date { d: 1, ..d }.month_add(1).add(-1).d }
/// El mismo día, `n` meses después; el 31 se queda en el último.
fn months(d: Date, n: i32) -> Date { let m = d.month_add(n); Date { d: d.d.min(month_len(m)), ..m } }

fn weekday(w: &str) -> Option<usize> {
    const ES: [&str; 7] = ["lunes", "martes", "miercoles", "jueves", "viernes", "sabado", "domingo"];
    const EN: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    let w = match w { "sabados" => "sabado", "domingos" => "domingo", w => w };
    ES.iter().position(|d| *d == w).or_else(|| EN.iter().position(|d| *d == w || w.strip_suffix('s') == Some(d)))
}
fn month(w: &str) -> Option<u8> {
    const EN: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    const C: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
    let at = |l: &[&str; 12]| l.iter().position(|m| *m == w);
    at(&MESES).or_else(|| at(&EN)).or_else(|| at(&C)).or(match w { "sept" | "setiembre" => Some(8), _ => None }).map(|m| m as u8 + 1)
}
/// Del cero al treinta.
pub const NUMS: [&str; 31] = ["cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "trece", "catorce", "quince", "dieciseis", "diecisiete", "dieciocho", "diecinueve", "veinte", "veintiuno", "veintidos", "veintitres", "veinticuatro", "veinticinco", "veintiseis", "veintisiete", "veintiocho", "veintinueve", "treinta"];
pub fn number(w: &str) -> Option<i64> {
    if !w.is_empty() && w.len() < 5 && w.bytes().all(|b| b.is_ascii_digit()) { return w.parse().ok() }
    const EN: [&str; 13] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    NUMS.iter().position(|n| *n == w).or_else(|| EN.iter().position(|n| *n == w)).map(|n| n as i64)
        .or(match w { "un" | "una" => Some(1), "veintiun" | "veintiuna" => Some(21), "cuarenta" => Some(40), "cincuenta" => Some(50), "noventa" => Some(90), _ => None })
}

#[derive(Clone, Copy, PartialEq)]
enum Part { Dawn, Morning, Noon, Evening, Night }
fn part(w: &str) -> Option<Part> {
    Some(match w { "madrugada" => Part::Dawn, "manana" | "mananas" | "morning" => Part::Morning, "mediodia" => Part::Noon, "tarde" | "tardes" | "afternoon" => Part::Evening, "noche" | "noches" | "evening" | "night" => Part::Night, _ => return None })
}
/// Hora dicha: `loose` si puede ser de la tarde ("las 2").
#[derive(Clone, Copy)]
struct Clock { h: i64, m: i64, loose: bool, pm: Option<bool>, part: Option<Part>, clear: bool }
impl Clock {
    /// Minutos del día y si cae ya en el día siguiente.
    fn at(self, outer: Option<Part>) -> Option<(u16, i64)> {
        let (mut h, mut day) = (self.h, 0);
        if let Some(pm) = self.pm { if h == 0 || h > 12 { return None } h = h % 12 + if pm { 12 } else { 0 } }
        else if self.loose && (1..=12).contains(&h) { match self.part.or(outer) {
            Some(Part::Dawn) => h %= 12,
            Some(Part::Morning) => {}
            Some(Part::Noon) => if h < 6 { h += 12 },
            Some(Part::Evening) => if h < 12 { h += 12 },
            Some(Part::Night) => if h == 12 { h = 0; day = 1 } else if h > 4 { h += 12 } else if self.part.is_none() { day = 1 },
            // Sin más pistas, de 1 a 7 es por la tarde
            None => if h < 8 { h += 12 },
        } }
        let t = h * 60 + self.m;
        let t = if t < 0 { t + 1440 } else { t };
        (h < 24 && t < 1440).then_some((t as u16, day))
    }
}
#[derive(Default, Clone, Copy)]
struct Span { min: i64, days: i64, weeks: i64, months: i64 }

struct Words { low: Vec<String> }
impl Words {
    fn g(&self, i: usize) -> &str { self.low.get(i).map_or("", |s| s.as_str()) }
    fn is(&self, i: usize, l: &[&str]) -> bool { l.iter().enumerate().all(|(k, w)| self.g(i + k) == *w) }
    /// La primera de estas expresiones que empiece en `i`: cuántas palabras ocupa.
    fn any(&self, i: usize, l: &[&str]) -> Option<usize> { l.iter().find_map(|p| { let v: Vec<&str> = p.split(' ').collect(); self.is(i, &v).then_some(v.len()) }) }
    fn num(&self, i: usize) -> Option<(i64, usize)> {
        if let Some(n) = self.any(i, &["un par de", "a couple of"]) { return Some((2, n)) }
        let n = number(self.g(i))?;
        if n >= 30 && n % 10 == 0 && self.g(i + 1) == "y" && self.g(i).parse::<i64>().is_err() { if let Some(u) = number(self.g(i + 2)).filter(|u| (1..10).contains(u)) { return Some((n + u, 3)) } }
        Some((n, 1))
    }
    /// "dos semanas", "hora y media", "1 h y 20 min", "20min"…
    fn span(&self, i: usize) -> Option<(Span, usize)> {
        let mut s = Span::default();
        let mut k = i;
        loop {
            let half = self.any(k, &["media hora", "half an hour"]).map(|n| (30, n)).or_else(|| self.any(k, &["un cuarto de hora"]).map(|n| (15, n))).or_else(|| self.any(k, &["tres cuartos de hora"]).map(|n| (45, n)));
            if let Some((m, n)) = half { s.min += m; k += n } else {
                let w = self.g(k);
                let cut = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
                let (n, unit, used) = if cut > 0 { (w[..cut].parse().ok()?, &w[cut..], 1) } else if let Some((n, u)) = self.num(k) { (n, self.g(k + u), u + 1) } else if w == "hora" { (1, w, 1) } else { return None };
                match unit {
                    "min" | "mins" | "minuto" | "minutos" | "minute" | "minutes" => s.min += n,
                    "h" | "hs" | "hora" | "horas" | "hour" | "hours" => { s.min += n * 60; if let Some(m) = self.any(k + used, &["y media"]).map(|_| 30).or(self.any(k + used, &["y cuarto"]).map(|_| 15)) { s.min += m; k += 2 } }
                    "dia" | "dias" | "day" | "days" => s.days += n,
                    "semana" | "semanas" | "week" | "weeks" => s.weeks += n,
                    "mes" | "meses" | "month" | "months" => { s.months += n; if self.is(k + used, &["y", "medio"]) { s.days += 15; k += 2 } }
                    "ano" | "anos" | "year" | "years" => { s.months += n * 12; if self.is(k + used, &["y", "medio"]) { s.months += 6; k += 2 } }
                    _ => return None,
                }
                k += used;
            }
            // "una semana y dos días"
            if self.g(k) == "y" || self.g(k) == "and" { if let Some((t, u)) = self.span(k + 1) { s.min += t.min; s.days += t.days; s.weeks += t.weeks; s.months += t.months; k += 1 + u } }
            return Some((s, k - i));
        }
    }
    /// Una hora que empieza en `i`. Con `after` ("a las…") basta un número suelto.
    fn clock(&self, i: usize, after: bool) -> Option<(Clock, usize)> {
        let w = self.g(i);
        let (body, mut pm) = if let Some(b) = w.strip_suffix("pm") { (b, Some(true)) } else if let Some(b) = w.strip_suffix("am") { (b, Some(false)) } else { (w, None) };
        let (body, h) = match body.strip_suffix("hs").or(body.strip_suffix('h')) { Some(b) => (b, true), None => (body, false) };
        let two = |s: &str| (!s.is_empty() && s.len() < 3).then(|| s.parse::<i64>().ok()).flatten();
        let (hh, mut mm, sep) = match body.split_once([':', '.', 'h']) {
            Some((a, b)) if b.len() == 2 => (two(a)?, two(b)?, true),
            Some(_) => return None,
            None => (two(body).or_else(|| number(body).filter(|_| pm.is_none() && !h))?, 0, false),
        };
        if hh > 24 || mm > 59 { return None }
        let hh = if hh == 24 { 0 } else { hh };
        let mut n = 1;
        if !sep {
            if self.is(i + n, &["y", "media"]) { mm = 30; n += 2 } else if self.is(i + n, &["y", "cuarto"]) { mm = 15; n += 2 } else if self.is(i + n, &["menos", "cuarto"]) { mm = -15; n += 2 }
            else if matches!(self.g(i + n), "y" | "menos") { if let Some((m, u)) = self.num(i + n + 1).filter(|(m, _)| (5..60).contains(m) && m % 5 == 0) { if self.g(i + n + 1 + u).is_empty() || !matches!(self.g(i + n + 1), x if x.parse::<i64>().is_ok()) { mm = if self.g(i + n) == "y" { m } else { -m }; n += 1 + u } } }
        }
        if let Some(u) = self.any(i + n, &["en punto", "horas", "hs", "h", "o'clock"]) { n += u }
        if pm.is_none() { if let Some(u) = self.any(i + n, &["pm", "p.m"]) { pm = Some(true); n += u } else if let Some(u) = self.any(i + n, &["am", "a.m"]) { pm = Some(false); n += u } }
        let mut p = None;
        if self.is(i + n, &["de", "la"]) || self.is(i + n, &["in", "the"]) || self.is(i + n, &["por", "la"]) { if let Some(q) = part(self.g(i + n + 2)) { p = Some(q); n += 3 } }
        else if self.is(i + n, &["del", "mediodia"]) { p = Some(Part::Noon); n += 2 }
        else if self.is(i + n, &["de", "madrugada"]) { p = Some(Part::Dawn); n += 2 }
        if !after && !sep && !h && pm.is_none() && p.is_none() { return None }
        let digits = body.as_bytes().first().is_some_and(|b| b.is_ascii_digit());
        let zero = body.starts_with('0');
        // "15:00" suelto va en 24 horas; "a las 2:30", no
        Some((Clock { h: hh, m: mm, loose: !zero && !h && (after || !sep || p.is_some()), pm, part: p, clear: sep || h || pm.is_some() || p.is_some() || !digits }, n))
    }
    fn end_of_time(&self, i: usize) -> bool { let w = self.g(i); matches!(w, "" | "de" | "del" | "el" | "la" | "los" | "en" | "hoy" | "manana" | "pasado" | "por" | "dentro" | "cada" | "todos" | "todas" | "este" | "esta" | "para" | "con" | "on" | "tomorrow" | "today") || weekday(w).is_some() }
    /// "de 5 a 7", "de 10:00 a 11:30", "entre las 5 y las 7", "10:00-11:30".
    fn range(&self, i: usize) -> Option<(Clock, Clock, usize)> {
        if let Some((a, b)) = self.g(i).split_once('-') { if a.contains(':') && b.contains(':') { let t = Words { low: vec![a.into()] }.clock(0, false)?.0; return Some((t, Words { low: vec![b.into()] }.clock(0, false)?.0, 1)) } }
        let (join, mut k) = match self.g(i) { "de" | "desde" => (["a", "hasta"], i + 1), "from" => (["to", "until"], i + 1), "entre" => (["y", "a"], i + 1), _ => return None };
        let mut said = false;
        if matches!(self.g(k), "las" | "la") { said = true; k += 1 }
        let (a, n) = self.clock(k, true)?;
        k += n;
        if !join.contains(&self.g(k)) { return None }
        k += 1;
        if matches!(self.g(k), "las" | "la") { said = true; k += 1 }
        let (b, n) = self.clock(k, true)?;
        k += n;
        (said || a.clear && b.clear || self.end_of_time(k)).then_some((a, b, k - i))
    }
}
/// "15/1", "15/01/27", "15-1-2027", "2027-01-15".
fn slashed(w: &str, now: Date) -> Option<Date> {
    let v: Vec<&str> = if w.contains('/') { w.split('/').collect() } else if w.matches('-').count() == 2 { w.split('-').collect() } else { return None };
    let n: Vec<i32> = v.iter().map(|x| x.parse::<i32>().ok().filter(|n| (1..10000).contains(n))).collect::<Option<_>>()?;
    let small = |n: i32| u8::try_from(n).ok();
    let d = match n[..] {
        [d, m] => { let d = Date::new(now.y, small(m)?, small(d)?); if d < now { Date { y: d.y + 1, ..d } } else { d } }
        [y, m, d] if y > 999 => Date::new(y, small(m)?, small(d)?),
        [d, m, y] => Date::new(if y < 100 { y + 2000 } else { y }, small(m)?, small(d)?),
        _ => return None,
    };
    d.valid().then_some(d)
}

pub fn parse_event(s: &str, now: Now) -> Parsed {
    let words: Vec<&str> = s.split_whitespace().collect();
    let w = Words { low: words.iter().map(|w| plain(w.trim_matches([',', ';', '¿', '?', '¡', '!']).trim_end_matches('.'))).collect() };
    let today = now.date;
    let mut used = vec![false; words.len()];
    // Las piezas se recogen en cualquier orden y se juntan al final
    let (mut date, mut wday, mut weeks, mut mday, mut moff) = (None::<Date>, None::<(usize, i64)>, None::<i64>, None::<u8>, None::<i32>);
    let (mut clock, mut end, mut dur, mut outer, mut rep) = (None::<Clock>, None::<Clock>, None::<i64>, None::<Part>, Rep::No);
    let (mut exact, mut same_day) = (None::<u16>, false);
    const NEXT: [&str; 6] = ["que viene", "que entra", "proximo", "proxima", "siguiente", "que vienen"];
    let mut i = 0;
    while i < words.len() {
        let mut take = 0;
        let dated = date.is_some() || wday.is_some() || mday.is_some();
        // ── Repeticiones
        if rep == Rep::No {
            let lead = w.any(i, &["todos los", "todas las", "cada", "every", "los"]);
            if let Some(n) = lead {
                let k = i + n;
                let only_los = w.g(i) == "los";
                if weekday(w.g(k)).is_some() {
                    let (mut m, mut j) = (0u8, k);
                    while let Some(d) = weekday(w.g(j)) { m |= 1 << d; j += 1; if matches!(w.g(j), "y" | "and" | "e") && weekday(w.g(j + 1)).is_some() { j += 1 } }
                    rep = Rep::Days(m); take = j - i;
                } else if !only_los {
                    match w.g(k) {
                        "dia" | "dias" | "day" => { rep = Rep::Every(1); take = n + 1 }
                        "semana" | "semanas" | "week" => { rep = Rep::Every(7); take = n + 1 }
                        "mes" | "meses" | "month" => { rep = Rep::Month(1); take = n + 1 }
                        "ano" | "anos" | "year" => { rep = Rep::Year; take = n + 1 }
                        x if part(x).is_some() => { rep = Rep::Every(1); outer = part(x); take = n + 1 }
                        _ => if let Some((s, u)) = w.span(k).filter(|(s, _)| s.min == 0) {
                            rep = if s.months > 0 && s.months % 12 == 0 && s.months == 12 { Rep::Year } else if s.months > 0 { Rep::Month(s.months.min(999) as u16) } else { Rep::Every((s.days + s.weeks * 7).clamp(1, 9999) as u16) };
                            take = n + u;
                        }
                    }
                }
            } else if let Some(n) = w.any(i, &["entre semana", "de lunes a viernes", "on weekdays"]) { rep = Rep::Days(31); take = n }
            else if let Some(n) = w.any(i, &["los fines de semana"]) { rep = Rep::Days(96); take = n }
            else if let Some(n) = w.any(i, &["diariamente", "a diario", "daily"]) { rep = Rep::Every(1); take = n }
            else if let Some(n) = w.any(i, &["semanalmente", "weekly"]) { rep = Rep::Every(7); take = n }
            else if let Some(n) = w.any(i, &["mensualmente", "monthly"]) { rep = Rep::Month(1); take = n }
            else if let Some(n) = w.any(i, &["anualmente", "yearly"]) { rep = Rep::Year; take = n }
        }
        // ── Tramos y horas
        if take == 0 && clock.is_none() && exact.is_none() {
            if let Some((a, b, n)) = w.range(i) { clock = Some(a); end = Some(b); take = n }
            else if let Some(n) = w.any(i, &["a eso de las", "a eso de la", "a partir de las", "a partir de la", "a las", "a la", "sobre las", "sobre la", "hacia las", "hacia la", "para las", "para la", "desde las", "desde la", "at", "around"]) { if let Some((c, u)) = w.clock(i + n, true) { clock = Some(c); take = n + u } }
            if take == 0 {
                if let Some(n) = w.any(i, &["al mediodia", "a mediodia", "at noon"]) { exact = Some(720); take = n }
                else if let Some(n) = w.any(i, &["a medianoche", "a la medianoche", "at midnight"]) { exact = Some(1440); take = n }
                else if let Some((c, n)) = w.clock(i, false).filter(|_| w.span(i).is_none_or(|_| w.g(i).ends_with('h'))) { clock = Some(c); take = n }
            }
        }
        if take == 0 && dur.is_none() && matches!(w.g(i), "durante" | "for") { if let Some((s, n)) = w.span(i + 1).filter(|(s, _)| s.min > 0 && s.days + s.weeks + s.months == 0) { dur = Some(s.min); take = n + 1 } }
        // ── Dentro de…
        if take == 0 && !dated && weeks.is_none() && moff.is_none() {
            if let Some(n) = w.any(i, &["dentro de", "de aqui a", "en", "in", "within"]) {
                if let Some((s, u)) = w.span(i + n) {
                    if s.min == 0 {
                        if s.months > 0 { date = Some(months(today, s.months.min(1200) as i32).add(s.days + s.weeks * 7)) }
                        else if s.days == 0 { weeks = Some(s.weeks) } else { date = Some(today.add(s.days + s.weeks * 7)) }
                        take = n + u;
                    } else if clock.is_none() && exact.is_none() {
                        let t = now.mins() as i64 + s.min + 1440 * (s.days + s.weeks * 7);
                        date = Some(months(today, s.months.min(1200) as i32).add(t / 1440)); exact = Some((t % 1440) as u16); take = n + u;
                    }
                } else if let (Some((k, u)), true) = (w.num(i + n), true) { if let Some(d) = weekday(w.g(i + n + u)) { wday = Some((d, k.max(1) - 1)); take = n + u + 1 } }
            }
        }
        // ── Semana y mes que vienen (también "el martes de la semana que viene")
        if take == 0 && date.is_none() && weeks.is_none() {
            if let Some(n) = w.any(i, &["de la semana que viene", "la semana que viene", "de la proxima semana", "la proxima semana", "de la semana proxima", "la semana proxima", "semana que viene", "proxima semana", "next week"]) { weeks = Some(1); take = n }
            else if let (Some(n), true) = (w.any(i, &["de esta semana", "this week"]), wday.is_some()) { weeks = Some(0); take = n }
        }
        if take == 0 && date.is_none() && moff.is_none() {
            if let Some(n) = w.any(i, &["del mes que viene", "el mes que viene", "del proximo mes", "el proximo mes", "mes que viene", "proximo mes", "next month"]) { moff = Some(1); take = n }
            else if let (Some(n), true) = (w.any(i, &["de este mes"]), mday.is_some()) { moff = Some(0); take = n }
            else if let (Some(n), true) = (w.any(i, &["de cada mes"]), mday.is_some() && rep == Rep::No) { rep = Rep::Month(1); take = n }
            else if let Some(n) = w.any(i, &["el ano que viene", "el proximo ano", "next year"]) { date = Some(months(today, 12)); take = n }
        }
        // ── Días sueltos
        if take == 0 && date.is_none() && mday.is_none() {
            let num = w.num(i).or(matches!(w.g(i), "primero" | "1o" | "1º").then_some((1, 1))).filter(|(n, _)| (1..=31).contains(n));
            if let Some(n) = w.any(i, &["pasado manana", "the day after tomorrow", "day after tomorrow"]) { date = Some(today.add(2)); take = n }
            else if let Some(n) = w.any(i, &["hoy", "today"]) { date = Some(today); same_day = true; take = n }
            else if matches!(w.g(i), "manana" | "tomorrow") && !(i > 0 && matches!(w.g(i - 1), "la" | "esta")) { date = Some(today.add(1)); take = 1; if let Some(p) = part(w.g(i + 1)).filter(|p| *p != Part::Morning) { outer = Some(p); take = 2 } }
            else if w.g(i) == "tonight" { date = Some(today); outer = Some(Part::Night); take = 1 }
            else if let (true, Some(p)) = (matches!(w.g(i), "esta" | "this"), part(w.g(i + 1))) { date = Some(today); same_day = true; outer = Some(p); take = 2 }
            else if let Some(d) = slashed(w.g(i), today) { date = Some(d); take = 1 }
            else if let Some(n) = w.any(i, &["a finales de", "a final de", "a fin de", "a fines de", "a mediados de", "a principios de", "a primeros de"]) {
                let day = match w.g(i + 1) { "mediados" => 15, "principios" | "primeros" => 1, _ => 31 };
                if let Some(m) = month(w.g(i + n)) { let at = |y| { let f = Date::new(y, m, 1); Date { d: day.min(month_len(f)), ..f } }; date = Some(if at(today.y) < today { at(today.y + 1) } else { at(today.y) }); take = n + 1 }
                else if w.g(i + n) == "mes" { mday = Some(day); take = n + 1; if w.is(i + n + 1, &["que", "viene"]) { moff = Some(1); take += 2 } }
            }
            else if let Some((d, m, n)) = num.and_then(|(d, n)| { let o = (w.g(i + n) == "de" || w.g(i + n) == "of") as usize; month(w.g(i + n + o)).map(|m| (d as u8, m, n + o + 1)) }).or_else(|| { let m = month(w.g(i)).filter(|_| w.g(i).len() > 3)?; let d = w.g(i + 1).trim_end_matches(['t', 'h', 's', 'n', 'd', 'r']).parse::<u8>().ok()?; Some((d, m, 2)) }) {
                let o = matches!(w.g(i + n), "de" | "del") as usize;
                let year = w.g(i + n + o).parse::<i32>().ok().filter(|y| (1970..2200).contains(y));
                let mut dt = Date::new(year.unwrap_or(today.y), m, d);
                if year.is_none() && dt < today { dt.y += 1 }
                // El 29 de febrero espera al próximo bisiesto
                if year.is_none() && m == 2 && d == 29 { while !dt.valid() { dt.y += 1 } }
                if dt.valid() { date = Some(dt); take = n + if year.is_some() { o + 1 } else { 0 } }
            }
            else if let Some((d, n)) = w.any(i, &["el dia", "el", "dia", "on the"]).or((i > 0 && used[i - 1] && weekday(w.g(i - 1)).is_some()).then_some(0)).and_then(|k| w.num(i + k).filter(|(d, _)| (1..=31).contains(d)).map(|(d, n)| (d as u8, n + k))) {
                // "el 15" es un día; "el 5 estrellas" no
                let c = i + n;
                if month(w.g(c + (w.g(c) == "de") as usize)).is_some() {}
                else if w.end_of_time(c) || matches!(w.g(c), "a" | "a las" | "al" | "sobre" | "de" | "at") || w.g(i + 1) == "dia" || w.g(i) == "dia" { mday = Some(d); take = n }
            }
        }
        if take == 0 && date.is_none() && wday.is_none() {
            let lead = w.any(i, &["el proximo", "la proxima", "el", "este", "proximo", "next", "this"]).unwrap_or(0);
            let k = i + lead;
            if let Some(d) = weekday(w.g(k)) { wday = Some((d, 0)); take = lead + 1; take += w.any(k + 1, &NEXT).unwrap_or(0) }
            else if let (Some(n), true) = (w.any(k, &["fin de semana", "finde", "weekend"]), lead > 0) {
                take = lead + n + w.any(k + n, &NEXT).unwrap_or(0);
                if w.g(i) == "este" && today.wd() >= 5 { date = Some(today) } else { wday = Some((5, 0)) }
            }
        }
        if take == 0 && date.is_none() && !dated && weeks.is_none() {
            if let Some(n) = w.any(i, &["en", "por", "para"]) {
                const F: [(&str, u8, u8); 6] = [("nochebuena", 12, 24), ("navidad", 12, 25), ("nochevieja", 12, 31), ("ano nuevo", 1, 1), ("reyes", 1, 6), ("san valentin", 2, 14)];
                if let Some((l, d)) = F.iter().find_map(|(s, m, d)| w.any(i + n, &[s]).map(|l| (l, Date::new(today.y, *m, *d)))) { date = Some(if d < today { Date { y: d.y + 1, ..d } } else { d }); take = n + l }
            }
        }
        // ── Parte del día suelta
        if take == 0 && outer.is_none() {
            if w.is(i, &["por", "la"]) || w.is(i, &["in", "the"]) { if let Some(p) = part(w.g(i + 2)) { outer = Some(p); take = 3 } }
            else if w.is(i, &["de", "madrugada"]) { outer = Some(Part::Dawn); take = 2 }
        }
        if take > 0 {
            for u in used.iter_mut().skip(i).take(take) { *u = true }
            // "para el viernes", "la cena del sábado"
            let mut b = i;
            while b > 0 && !used[b - 1] && matches!(w.g(b - 1), "el" | "on" | "para" | "de" | "del" | "a" | "desde") { b -= 1; used[b] = true }
            i += take;
        } else { i += 1 }
    }
    // ── Juntar
    let mut time = exact.map(|t| (t % 1440, (t == 1440) as i64)).or_else(|| clock.and_then(|c| c.at(outer.or(end.and_then(|e| e.part)))));
    if time.is_none() { time = outer.map(|p| (match p { Part::Dawn => 180, Part::Morning => 540, Part::Noon => 720, Part::Evening => 1020, Part::Night => 1260 }, 0)) }
    let monday = today.add(-(today.wd() as i64));
    let mut day = date.or_else(|| match (wday, weeks) {
        (Some((d, _)), Some(n)) => Some(monday.add(7 * n + d as i64)),
        (Some((d, n)), None) if mday.is_none() => { let a = (d as i64 - today.wd() as i64).rem_euclid(7); Some(today.add(if a == 0 { 7 } else { a } + 7 * n)) }
        (None, Some(n)) if mday.is_none() => Some(today.add(7 * n)),
        _ => mday.map(|d| match moff {
            Some(o) => { let m = today.month_add(o); Date { d: d.min(month_len(m)), ..m } }
            None => (0..12).map(|o| { let m = today.month_add(o); Date { d: if o == 0 || d == 31 { d.min(month_len(m)) } else { d }, ..m } }).find(|x| x.valid() && *x >= today).unwrap_or(today),
        }).or(moff.map(|o| months(today, o))),
    });
    // "hoy a las 9" cuando ya son las tres: a las 21
    if let (Some((t, 0)), true, Some(c)) = (time, same_day, clock) { if c.loose && c.pm.is_none() && c.part.is_none() && outer.is_none() && t < 720 && t <= now.mins() && t + 720 > now.mins() { time = Some((t + 720, 0)) } }
    let late = time.is_some_and(|(t, d)| d == 0 && t <= now.mins());
    if rep != Rep::No {
        let from = day.unwrap_or(if late { today.add(1) } else { today });
        day = Some(if let Rep::Days(_) = rep { (0..7).map(|k| from.add(k)).find(|d| rep.on(from, *d)).unwrap_or(from) } else { from });
    } else if let (None, Some((_, d))) = (day, time) { day = Some(if late { today.add(1) } else { today.add(d) }) }
    else if let (Some(x), Some((_, d))) = (day, time) { day = Some(x.add(d)) }
    let start = time.map(|t| t.0);
    let end = start.and_then(|a| {
        let b = if let Some(d) = dur { a as i64 + d } else {
            let e = end?;
            let mut b = Clock { part: e.part.or(clock.and_then(|c| c.part)), ..e }.at(outer)?.0 as i64;
            if b <= a as i64 && e.loose && b + 720 > a as i64 && b < 720 { b += 720 }
            // "de 9 a 1": la tarde del final no cambia el principio
            b
        };
        (b > a as i64 && b < 1440).then_some(b as u16)
    });
    let mut left: Vec<&str> = words.iter().zip(&used).filter(|(_, u)| !**u).map(|(w, _)| *w).collect();
    if used.iter().any(|u| *u) {
        // Restos sueltos de la frase
        while left.first().is_some_and(|f| matches!(plain(f.trim_end_matches(',')).as_str(), "" | "y" | "que" | "recuerdame" | "recordar" | "recordarme" | "avisame" | "apunta" | "anota" | "tengo" | "hay" | "a" | "-")) { left.remove(0); }
        while left.last().is_some_and(|f| matches!(plain(f).as_str(), "" | "y" | "a" | "el" | "la" | "de" | "en" | "para" | "," | "-")) { left.pop(); }
    }
    let t = left.join(" ");
    let t = t.trim_matches([',', ' ']);
    let title = t.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(t.chars().skip(1)).collect());
    Parsed { title, date: day, time: start, end, rep }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Miércoles 23 de diciembre de 2026, 9:41.
    fn now() -> Now { Now { date: Date::new(2026, 12, 23), h: 9, min: 41, s: 0 } }
    fn p(s: &str) -> (String, Option<(i32, u8, u8)>, Option<u16>) { let p = parse_event(s, now()); (p.title, p.date.map(|d| (d.y, d.m, d.d)), p.time) }
    fn ok(s: &str, t: &str, d: (i32, u8, u8), h: Option<(u16, u16)>) { assert_eq!(p(s), (t.into(), Some(d), h.map(|h| h.0 * 60 + h.1)), "{s}") }
    #[test] fn dentro_de() {
        ok("en dos semanas canto en el karaoke a las 2", "Canto en el karaoke", (2027, 1, 6), Some((14, 0)));
        ok("dentro de 4 dias a las 14:00", "", (2026, 12, 27), Some((14, 0)));
        ok("Dentista dentro de un mes a las 9", "Dentista", (2027, 1, 23), Some((9, 0)));
        ok("Revisar contrato en un par de semanas", "Revisar contrato", (2027, 1, 6), None);
        ok("Pizza en hora y media", "Pizza", (2026, 12, 23), Some((11, 11)));
        ok("Sacar la ropa en media hora", "Sacar la ropa", (2026, 12, 23), Some((10, 11)));
        ok("Llamar en 2 horas y 15 minutos", "Llamar", (2026, 12, 23), Some((11, 56)));
        ok("Viaje de aquí a una semana y dos días", "Viaje", (2027, 1, 1), None);
        ok("ITV en 2 años", "ITV", (2028, 12, 23), None);
        ok("Cena en dos viernes a las nueve de la noche", "Cena", (2027, 1, 1), Some((21, 0)));
        ok("Call mom in three days at 5pm", "Call mom", (2026, 12, 26), Some((17, 0)));
    }
    #[test] fn que_viene() {
        ok("Médico el martes de la semana que viene a las 10 y media", "Médico", (2026, 12, 29), Some((10, 30)));
        ok("La semana que viene comida con Ana", "Comida con Ana", (2026, 12, 30), None);
        ok("Pagar el seguro el 5 del mes que viene", "Pagar el seguro", (2027, 1, 5), None);
        ok("Cine el próximo sábado por la noche", "Cine", (2026, 12, 26), Some((21, 0)));
        ok("Partido el viernes que viene a las 8 de la tarde", "Partido", (2026, 12, 25), Some((20, 0)));
        ok("Barbacoa este finde", "Barbacoa", (2026, 12, 26), None);
        ok("Entregar informe a finales de mes", "Entregar informe", (2026, 12, 31), None);
        ok("Entregar informe a finales de febrero", "Entregar informe", (2027, 2, 28), None);
    }
    #[test] fn horas_dichas() {
        ok("Reunión mañana a las cinco menos cuarto", "Reunión", (2026, 12, 24), Some((16, 45)));
        ok("Merienda mañana a las 5 y veinte", "Merienda", (2026, 12, 24), Some((17, 20)));
        ok("Tren mañana a las 6 de la mañana", "Tren", (2026, 12, 24), Some((6, 0)));
        ok("Vuelo mañana a las 3 de la madrugada", "Vuelo", (2026, 12, 24), Some((3, 0)));
        ok("Fiesta esta noche a las 10", "Fiesta", (2026, 12, 23), Some((22, 0)));
        ok("Brindis hoy a las 12 de la noche", "Brindis", (2026, 12, 24), Some((0, 0)));
        ok("Correr mañana por la mañana", "Correr", (2026, 12, 24), Some((9, 0)));
        ok("Comer pasado mañana al mediodía", "Comer", (2026, 12, 25), Some((12, 0)));
        ok("Cena hoy a las 9", "Cena", (2026, 12, 23), Some((21, 0)));
        ok("Recuérdame llamar a Ana mañana a las 02:30", "Llamar a Ana", (2026, 12, 24), Some((2, 30)));
    }
    #[test] fn fechas_escritas() {
        ok("Boda el 15 de mayo de 2027 a las 12:30", "Boda", (2027, 5, 15), Some((12, 30)));
        ok("Renta el día 7", "Renta", (2027, 1, 7), None);
        ok("Examen 15/01/27 9:00", "Examen", (2027, 1, 15), Some((9, 0)));
        ok("Concierto el viernes 15 de enero", "Concierto", (2027, 1, 15), None);
        ok("Teatro el viernes 15 a las 20:30", "Teatro", (2027, 1, 15), Some((20, 30)));
        ok("Notario el 31 a las 12", "Notario", (2026, 12, 31), Some((12, 0)));
        ok("Comida en Navidad", "Comida", (2026, 12, 25), None);
        ok("Año bisiesto 29 de febrero", "Año bisiesto", (2028, 2, 29), None);
    }
    #[test] fn tramos() {
        let e = |s| { let p = parse_event(s, now()); (p.title, p.time, p.end) };
        assert_eq!(e("Taller mañana de 5 a 7"), ("Taller".into(), Some(1020), Some(1140)));
        assert_eq!(e("Clase el lunes de 10:00 a 11:30"), ("Clase".into(), Some(600), Some(690)));
        assert_eq!(e("Turno mañana de 9 a 5"), ("Turno".into(), Some(540), Some(1020)));
        assert_eq!(e("Reunión mañana a las 10 durante una hora y media"), ("Reunión".into(), Some(600), Some(690)));
        assert_eq!(e("Mesa de 5 a 7 personas mañana").2, None);
    }
    #[test] fn repeticiones() {
        let e = |s| { let p = parse_event(s, now()); (p.title, p.rep, p.date.map(|d| (d.m, d.d)), p.time) };
        assert_eq!(e("Gimnasio todos los lunes y miércoles a las 7"), ("Gimnasio".into(), Rep::Days(5), Some((12, 23)), Some(1140)));
        assert_eq!(e("Pastilla cada día a las 8 de la mañana"), ("Pastilla".into(), Rep::Every(1), Some((12, 24)), Some(480)));
        assert_eq!(e("Alquiler el 1 de cada mes"), ("Alquiler".into(), Rep::Month(1), Some((1, 1)), None));
        assert_eq!(e("Terapia cada dos semanas el jueves a las 18:00"), ("Terapia".into(), Rep::Every(14), Some((12, 24)), Some(1080)));
        assert_eq!(e("Inglés de lunes a viernes a las 9:00"), ("Inglés".into(), Rep::Days(31), Some((12, 24)), Some(540)));
        assert_eq!(e("Cumple de Ana 5 de mayo cada año"), ("Cumple de Ana".into(), Rep::Year, Some((5, 5)), None));
        let d = |m, d| Date::new(2027, m, d);
        assert!(Rep::Month(1).on(d(1, 31), d(2, 28)) && !Rep::Month(1).on(d(1, 31), d(3, 30)) && Rep::Every(14).on(d(1, 1), d(1, 15)) && !Rep::Days(5).on(d(1, 1), d(1, 5)));
    }
    #[test] fn lo_que_no_es_fecha_se_queda() {
        for s in ["Comprar 3 manzanas", "Leer un libro en la cama", "Quedar con los vecinos", "Ver la 2", "Ruta de 5 a 7 amigos", "Llamar a la tía", "Hotel el 5 estrellas", "Comprar pan para la cena"] { assert_eq!(p(s), (s.into(), None, None), "{s}") }
    }
    #[test] fn nada_la_rompe() {
        for s in ["", "a las", "en", "en 9999 años", "en 9999 semanas", "el 31 de", "de a", "cada", "todos los", "99:99", "a las 24", "a las 25", "de 5 a", "0/0", "15/15/15", "ñ-ñ-ñ", "en 1h2", "€h", "2€", "dentro de dentro de", "el el el 31", "a las 0", "a las 0 menos cuarto", "12pm", "0am", "13pm"] { let _ = parse_event(s, now()); }
    }
}
