//! El menú de Ajustes y sus secciones. Lo que es de aspecto está en su propio panel.
use crate::gfx::*;
use crate::icons as ic;
use crate::ollama::{Prueba, SUGIERE};
use crate::panels::{chips, ink_row, segs, titulo};
use crate::state::*;
use crate::ui::*;

const PAD: f32 = 12.0;
const FILA: f32 = 47.0;
const SEG: f32 = 78.0;
pub fn size(p: P) -> (f32, f32) { (380.0, match p { P::Ajustes => 54.0 + 8.0 * 58.0 + 52.0, P::AjBarra => 54.0 + 3.0 * SEG + 3.0 * FILA + 8.0, P::AjVentanas => 54.0 + 26.0 + 6.0 * FILA + 8.0 + SEG, P::AjTeclas => 54.0 + 4.0 * FILA + 8.0, _ => 640.0 }) }

/// Una fila con su interruptor.
fn sw(u: &mut Ui, y: &mut f32, iw: f32, s: &str, on: bool, a: A) {
    let q = r(PAD, *y, iw, 42.0);
    u.card(q);
    u.g.text(s, r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.cy(), on, a);
    *y += FILA;
}
/// Con qué se está pensando, en una línea.
fn quien(st: &State) -> String {
    let c = &st.cfg;
    if !c.ia { return if c.voice { "Win + J, sin Claude" } else { "Apagado" }.into() }
    let m = if st.ollama() { c.ia_ollama.clone() } else { crate::ia::MODELS.iter().find(|m| m.0 == c.ia_modelo).map_or(c.ia_modelo.clone(), |m| m.1.into()) };
    format!("{m} · permisos {}", ["normales", "turbo", "YOLO"][c.pide() as usize])
}
pub fn menu(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    let c = &st.cfg;
    u.head("Ajustes");
    let iw = w - 2.0 * PAD;
    let wall = if c.wall.on == 0 { "El de Windows".to_string() } else { crate::walls::NAMES[(c.wall.on as usize - 1) % crate::walls::N].into() };
    let upd = match &st.upd.rel { Some(l) => format!("Lista la {}", l.ver), None => format!("Tienes la {}", crate::actualiza::VER) };
    let rows: [(&'static [&'static str], &str, String, A); 8] = [
        (ic::PALETTE, "Aspecto", "Diseños, colores, marcos y música".into(), A::Open(P::Look)),
        (ic::IMAGE, "Fondos de pantalla", wall, A::Open(P::Walls)),
        (ic::LAYOUT_PANEL_TOP, "Barra y avisos", "Posición, pantallas, avisos e inicio".into(), A::Open(P::AjBarra)),
        (ic::APP_WINDOW, "Ventanas", "Efectos y Alt + Tab".into(), A::Open(P::AjVentanas)),
        (ic::KEYBOARD, "Teclado y portapapeles", "Tecla Windows, atajos y lo que copias".into(), A::Open(P::AjTeclas)),
        (ic::SPARKLES, "Claude y voz", quien(st), A::Open(P::AjClaude)),
        (ic::REFRESH_CW, "Actualizaciones", upd, A::Open(P::Update)),
        (ic::SETTINGS, "Configuración de Windows", "Se abre en su ventana".into(), A::Settings),
    ];
    let mut y = 54.0;
    for (i, n, s, a) in rows {
        let q = r(PAD, y, iw, 53.0);
        u.btn(q, 18.0, CARD, a);
        g.disc(q.x + 29.0, q.cy(), 16.0, wa(0.09));
        g.icon(i, q.x + 29.0, q.cy(), 15.0, WHITE);
        g.text(n, r(q.x + 56.0, q.y + 7.0, iw - 96.0, 20.0), 13.5, 600, WHITE, 0);
        g.text(&s, r(q.x + 56.0, q.y + 26.0, iw - 96.0, 18.0), 12.0, 500, if a == A::Open(P::Update) && st.upd.rel.is_some() { u.acc } else { DIM }, 0);
        g.icon(if a == A::Settings { ic::ARROW_UP_RIGHT } else { ic::CHEVRON_RIGHT }, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
        y += 58.0;
    }
    let q = r(PAD, y + 2.0, iw, 40.0);
    u.btn(q, 20.0, CARD, A::Quit);
    g.text("Cerrar Rustydows y volver a la barra de Windows", q, 13.0, 600, RED, 1);
}
pub fn barra(u: &mut Ui, w: f32) {
    let c = &u.st.cfg;
    u.head("Barra y avisos");
    let (iw, mut y) = (w - 2.0 * PAD, 54.0);
    segs(u, "Posición", &[("Abajo", A::Top(false), !c.top), ("Arriba", A::Top(true), c.top)], y, iw); y += SEG;
    segs(u, "Animación de la barra", &[("Elástica", A::Anim(0), c.anim == 0), ("Suave", A::Anim(1), c.anim == 1), ("Ninguna", A::Anim(2), c.anim == 2)], y, iw); y += SEG;
    let e = |k: u8| (["↖", "↗", "↙", "↘", "No"][k as usize], A::Bub([1, 0, 3, 2, 4][k as usize]), c.bub == [1, 0, 3, 2, 4][k as usize]);
    segs(u, "Burbuja de avisos en los juegos", &[e(0), e(1), e(2), e(3), e(4)], y, iw); y += SEG;
    let auto = u.st.autostart;
    sw(u, &mut y, iw, "Avisos en la barra", c.popups, A::Popups);
    sw(u, &mut y, iw, "Una barra en cada pantalla", c.all_monitors, A::Monitors);
    sw(u, &mut y, iw, "Abrir al iniciar Windows", auto, A::Autostart);
}
pub fn ventanas(u: &mut Ui, w: f32) {
    let g = u.g;
    let c = &u.st.cfg;
    u.head("Ventanas");
    let (iw, mut y) = (w - 2.0 * PAD, 54.0);
    titulo(g, "Efectos de las ventanas", y);
    y += 26.0;
    for k in 0..5u8 {
        let all = k == 0;
        let q = r(PAD, y, iw, 42.0);
        u.card(q);
        let v = c.fx[k.max(1) as usize - 1];
        let same = c.fx.iter().all(|f| *f == c.fx[0]);
        g.text(if all { "Todos" } else { crate::fx::ACTS[k as usize - 1] }, r(q.x + 16.0, q.y, 120.0, 42.0), 13.0, 600, WHITE, 0);
        u.ghost(q.x + iw - 218.0, q.cy(), 15.0, ic::CHEVRON_LEFT, WHITE, if all { A::FxAll(0) } else { A::FxStep(k - 1, -1) });
        g.text(if all && !same { "A tu gusto" } else { crate::fx::NAMES[v as usize % crate::fx::NAMES.len()] }, r(q.x + iw - 204.0, q.y, 130.0, 42.0), 13.0, 600, if v == 0 && (!all || same) { DIM } else { u.acc }, 1);
        u.ghost(q.x + iw - 62.0, q.cy(), 15.0, ic::CHEVRON_RIGHT, WHITE, if all { A::FxAll(1) } else { A::FxStep(k - 1, 1) });
        if !all && v != 0 { let h = u.hit(r(q.x + iw - 40.0, q.y + 6.0, 30.0, 30.0), A::FxTry(k - 1)); g.disc(q.x + iw - 25.0, q.cy(), 13.0, wa(0.08 + 0.12 * h)); g.poly(&[(q.x + iw - 28.0, q.cy() - 4.5), (q.x + iw - 20.0, q.cy()), (q.x + iw - 28.0, q.cy() + 4.5)], WHITE) }
        y += FILA;
    }
    ink_row(u, r(PAD, y, iw, 42.0), "Color de los efectos", &c.fxink, A::InkOpen(1));
    y += FILA + 8.0;
    let e = |k: u8| (["Carrusel", "Cinta", "Lista", "Windows"][k as usize], A::AltTab(k), c.alt == k);
    segs(u, "Alt + Tab", &[e(0), e(1), e(2), e(3)], y, iw);
}
pub fn teclas(u: &mut Ui, w: f32) {
    let g = u.g;
    let c = &u.st.cfg;
    u.head("Teclado y portapapeles");
    let (iw, mut y) = (w - 2.0 * PAD, 54.0);
    sw(u, &mut y, iw, "La tecla Windows abre el lanzador", c.win_key, A::WinKey);
    sw(u, &mut y, iw, "Win + N, A, S, Q, H, B y W abren Rustydows", c.win_panels, A::WinPanels);
    sw(u, &mut y, iw, "Guardar lo que copias en Win + Q", c.clips, A::Clips);
    let q = r(PAD, y, iw, 42.0);
    u.btn(q, 18.0, CARD, A::Keys);
    g.text("Ver todos los atajos", r(q.x + 16.0, q.y, iw - 60.0, 42.0), 13.0, 600, WHITE, 0);
    g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
}
/// Un campo para escribir.
fn campo(u: &mut Ui, q: R, f: Field, hint: &str) {
    u.g.rect(q, 14.0, wa(CARD));
    if u.st.focus == Some(f) { u.g.stroke(q.inset(0.75), 13.0, 1.5, u.acc.a(0.8)) }
    u.field(r(q.x + 16.0, q.y, q.w - 32.0, q.h), f, hint, 13.5, 500);
}
pub fn claude(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let c = &st.cfg;
    u.head("Claude y voz");
    let iw = w - 2.0 * PAD;
    let area = r(0.0, 54.0, w, h - 60.0);
    let content = u.i.scroll.get(&P::AjClaude).map_or(1e4, |s| s.2 + area.h);
    let dy = u.scroll(P::AjClaude, area, content);
    let mut y = 54.0 - dy;
    let note = |s: &str, y: &mut f32, col: Col| { g.para(s, PAD + 8.0, *y, iw - 16.0, 12.0, 500, col); *y += g.para_h(s, iw - 16.0, 12.0, 500) + 12.0 };
    sw(u, &mut y, iw, "Hablarle con Win + J", c.voice, A::Voice);
    sw(u, &mut y, iw, "Lo que no entienda, pedírselo a la IA", c.ia, A::Ia);
    {
        let q = r(PAD, y, iw, 53.0);
        u.btn(q, 18.0, CARD, A::Open(P::AjIa));
        let bad = c.ia && !st.prep.mirando() && !st.prep.lista();
        g.text("Preparar la IA", r(q.x + 16.0, q.y + 7.0, iw - 60.0, 20.0), 13.0, 600, WHITE, 0);
        g.text(&crate::prepara::resumen(&st.prep), r(q.x + 16.0, q.y + 26.0, iw - 60.0, 18.0), 12.0, 500, if bad { ORANGE } else { DIM }, 0);
        g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
        y += 58.0;
    }
    if c.ia {
        y += 6.0;
        let ol = c.ia_fuente == 1;
        segs(u, "De dónde salen los modelos", &[("Claude", A::IaFuente(0), !ol), ("Ollama", A::IaFuente(1), ol)], y, iw); y += SEG;
        if !ol {
            let m = crate::ia::MODELS.iter().position(|m| m.0 == c.ia_modelo);
            let t = format!("Modelo · {}", m.map_or(c.ia_modelo.as_str(), |k| crate::ia::MODELS[k].2));
            let o: Vec<(&str, A, bool)> = crate::ia::MODELS.iter().enumerate().map(|(k, x)| (x.1, A::IaModel(k as u8), m == Some(k))).collect();
            segs(u, &t, &o, y, iw); y += SEG;
        } else {
            titulo(g, "Modelo", y);
            campo(u, r(PAD, y + 26.0, iw, 40.0), Field::OlMod, "Su nombre exacto, como sale en ollama.com");
            y += 71.0;
            let now = st.ol_mod_ed.text.trim();
            let o: Vec<(&str, A, bool)> = SUGIERE.iter().enumerate().map(|(k, m)| (*m, A::OlSug(k as u8), now == *m)).collect();
            chips(u, r(PAD, y, iw, 0.0), 2, &o); y += 88.0;
            titulo(g, "Clave API", y);
            y += 26.0;
            if st.ol_key {
                let q = r(PAD, y, iw, 42.0);
                u.card(q);
                g.icon(ic::LOCK, q.x + 24.0, q.cy(), 14.0, GREEN);
                g.text("Guardada y cifrada en este PC", r(q.x + 42.0, q.y, iw - 90.0, 42.0), 13.0, 600, WHITE, 0);
                u.ghost(q.x + iw - 26.0, q.cy(), 15.0, ic::TRASH, WHITE, A::OlForget);
                y += FILA;
            } else {
                campo(u, r(PAD, y, iw, 40.0), Field::OlKey, "Pégala aquí con Ctrl + V");
                y += 45.0;
                let q = r(PAD, y, iw, 36.0);
                u.label_btn(q, "Crear una en ollama.com", A::OlSite);
                y += 41.0;
            }
            let ready = !now.is_empty() && (st.ol_key || st.ol_key_ed.text.trim().len() > 7);
            let q = r(PAD, y, iw, 38.0);
            let hv = if ready && st.ol_test != Prueba::Va { u.hit(q, A::OlTest) } else { 0.0 };
            g.rect(q, 19.0, if ready { u.acc.mix(WHITE, 0.15 * hv) } else { wa(0.06) });
            g.text(match st.ol_test { Prueba::Va => "Probando…", _ if !st.ol_key_ed.text.trim().is_empty() => "Guardar y probar", _ => "Probar y medir lo que tarda" }, q, 13.5, 600, if !ready { DIM } else if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
            y += 46.0;
            let secs = |ms: &u32| format!("{:.1} s", *ms as f32 / 1000.0).replace('.', ",");
            let (s, col) = match &st.ol_test {
                Prueba::Bien(ms) => (format!("Funciona. Tarda {} en pedir la primera acción; con Haiku son alrededor de 1,2 s", secs(ms)), GREEN),
                Prueba::Sin => ("Contesta, pero no usa las funciones de la barra: con ese modelo no podrá hacer nada. Prueba otro".into(), ORANGE),
                Prueba::Mal(e) => (e.clone(), RED),
                Prueba::Va => ("Le pido tres veces que baje el volumen, sin tocarlo de verdad".into(), DIM),
                Prueba::Nada if st.ollama() => ("Lo que pidas, y lo que haya en la ventana que mire, va a Ollama. Tu voz la sigue pasando a texto Claude Code".into(), DIM),
                Prueba::Nada => ("Mientras falte el modelo o la clave, sigue contestando Claude".into(), DIM),
            };
            note(&s, &mut y, col);
        }
        let l = c.pide();
        segs(u, ["Permisos · pregunta lo delicado", "Permisos · pregunta solo lo grave", "Permisos · no pregunta nada"][l as usize], &[("Normal", A::IaPide(0), l == 0), ("Turbo", A::IaPide(1), l == 1), ("YOLO", A::IaPide(2), l == 2)], y, iw); y += SEG;
        if c.voice {
            let v = [("No", A::IaVivo(0), c.ia_vivo == 0), ("Rápida", A::IaVivo(1), c.ia_vivo == 1), ("Con tu modelo", A::IaVivo(2), c.ia_vivo > 1)];
            if ol { segs(u, "Conversación: actúa mientras hablas", &[("No", A::IaVivo(0), c.ia_vivo == 0), ("Sí", A::IaVivo(2), c.ia_vivo > 0)], y, iw) } else { segs(u, "Conversación: actúa mientras hablas", &v, y, iw) }
            y += SEG;
            if c.ia_vivo > 0 {
                sw(u, &mut y, iw, "Adelantarse mientras hablas", c.ia_ayuda, A::IaAyuda);
                if crate::laya::here() {
                    sw(u, &mut y, iw, "Laya: decidir lo sencillo en tu gráfica", c.ia_laya, A::IaLaya);
                    use crate::prepara::{Est, Paso};
                    if c.ia_laya { match st.prep.es(Paso::Laya) { Est::Bien(t) if t.starts_with("Funciona") => note(t, &mut y, DIM), Est::Bien(t) => note(&format!("{t}. Se prueba en Preparar la IA"), &mut y, DIM), Est::Ojo(t) | Est::Mal(t) => note(&format!("{t}. Se prueba en Preparar la IA"), &mut y, ORANGE), _ => {} } }
                } else { note("Laya, que decide lo sencillo en tu gráfica, no está descargada. Está en Preparar la IA", &mut y, DIM) }
            }
        }
        if c.voice {
            let mut v = vec![("No", A::IaAprende(0), !c.ia_aprende), ("Sí", A::IaAprende(1), c.ia_aprende)];
            if !c.apodos.is_empty() { v.push(("Olvidar", A::IaAprende(2), false)) }
            segs(u, "Aprender cuando le corrijo", &v, y, iw); y += SEG;
            if c.ia_aprende && !c.apodos.is_empty() {
                let mas = c.apodos.len().saturating_sub(4);
                let t = c.apodos.iter().rev().take(4).map(|a| format!("«{}» es {}", a.dicho, a.app)).collect::<Vec<_>>().join(" · ");
                note(&if mas > 0 { format!("{t} · y {mas} más") } else { t }, &mut y, DIM)
            }
        }
        sw(u, &mut y, iw, "Modo libre: que maneje el PC por ti", c.ia_libre, A::IaFree);
    }
    u.scroll_len(P::AjClaude, area, y + 8.0 + dy - area.y);
    u.scroll_end();
}
