//! Datos inventados y capturas fuera de pantalla: `rustydows --shot carpeta`. No toca el escritorio.
use crate::gfx::*;
use crate::state::*;
use crate::ui::*;
use crate::actualiza::Step;
use std::time::{Duration, Instant};

pub fn state() -> State {
    let mut s = State::new(Cfg::default());
    let d = Date::new(2026, 12, 23);
    s.now = Now { date: d, h: 9, min: 41, s: 0 };
    s.cal_day = d; s.cal_month = Date::new(2026, 12, 1);
    for (n, p) in [("Explorador de archivos", r"C:\Windows\explorer.exe"), ("Bloc de notas", r"C:\Windows\System32\notepad.exe"), ("Símbolo del sistema", r"C:\Windows\System32\cmd.exe"), ("Paint", r"C:\Windows\System32\mspaint.exe"), ("Panel de control", r"C:\Windows\System32\control.exe"), ("Editor del registro", r"C:\Windows\regedit.exe")] {
        s.apps.push(AppItem { key: n.into(), name: n.into(), icon: p.into(), launch: p.into(), pinned: true, ..Default::default() });
        s.all_apps.push(Entry { name: n.into(), kind: "App", icon: p.into(), launch: p.into() });
    }
    s.apps[0].wins = vec![(1, "Documentos".into()), (2, "Descargas".into())];
    s.apps[2].wins = vec![(3, "cargo build".into())];
    s.active = 3;
    s.media = Some(Media { title: "Marea alta".into(), artist: "Canción de prueba".into(), app: "Spotify".into(), playing: true, pos: 92.0, dur: 213.0, at: None, can_seek: true, ..Default::default() });
    s.levels = [0.9, 0.7, 0.35, 0.3]; s.vol = 0.62; s.out_name = "Altavoces".into();
    s.sys = Sys { mem: 0.38, mem_gb: 12.0, cpu: 0.07, disks: vec![Disk { c: 'C', free: 199.0, used: 0.62 }, Disk { c: 'D', free: 1240.0, used: 0.33 }], bat: None, net: "Estudio".into(), wifi: true, online: true, wifi_on: Some(true), bt_on: Some(true), bright: Some(0.7) };
    let t = |s: &str, d| Todo { text: s.into(), done: d };
    s.cfg.todos = vec![t("Enviar la factura", true), t("Llamar al estudio", false), t("Recoger las copias", false)];
    for (k, (n, d, h)) in [("Películas", 23, None), ("Revisión del equipo", 23, Some(570)), ("Llamada con Ana", 23, Some(600)), ("Dentista", 23, Some(960)), ("Cena", 25, Some(1260))].into_iter().enumerate() { s.cfg.events.push(Event { id: k as u64, title: n.into(), date: Date::new(2026, 12, d), time: h, done: k == 1, rang: false, end: (k == 1).then_some(660), rep: if k == 2 { crate::state::Rep::Days(4) } else { crate::state::Rep::No }, ticks: vec![], seen: None }) }
    s.notifs = vec![Notif { id: 1, app: "WhatsApp".into(), title: "Maya".into(), body: "Mesa para seis, junto a la ventana".into(), time: "Ahora".into(), ..Default::default() }, Notif { id: 2, app: "Correo".into(), title: "Biblioteca".into(), body: "Tu reserva está lista para recoger".into(), time: "9:12".into(), ..Default::default() }];
    s.notes = vec![Note { text: "Mudanza del estudio\nViernes a las 9. Dos cajas quedan arriba.".into(), ..Default::default() }, Note { text: "Libros por leer\nEl de los faros".into(), ..Default::default() }];
    s.note_ed.set("Mudanza del estudio\nViernes a las 9. Dos cajas quedan arriba.");
    s.tape = vec![("200 + 10%".into(), "220".into()), ("249 × 15%".into(), "37,35".into())]; s.calc = "37,35 − 7,5".into();
    s
}

fn wallpaper(g: &Gfx, w: f32, h: f32) {
    g.grad(r(0.0, 0.0, w, h), 0.0, (0.0, 0.0), (w * 0.4, h), &[(0.0, Col::hex(0x1D1433)), (0.45, Col::hex(0x8A2F3A)), (0.8, Col::hex(0xE8703A)), (1.0, Col::hex(0xFFC27A))]);
}

pub fn shots(dir: &str) -> windows::core::Result<()> {
    let g = Gfx::new()?;
    let mut a = Assets::default();
    let mut px = vec![0u8; 256 * 256 * 4];
    for y in 0..256usize { for x in 0..256usize {
        let wave = |k: f32, o: f32| 128.0 + o + (x as f32 / 40.0 * k + o).sin() * 26.0;
        let (b, gg, rr) = if (y as f32) < wave(0.7, -50.0) { (70, 40, 60) } else if (y as f32) < wave(1.0, -5.0) { (50, 110, 225) } else if (y as f32) < wave(0.8, 45.0) { (40, 85, 190) } else { (25, 45, 110) };
        let i = (y * 256 + x) * 4;
        px[i..i + 4].copy_from_slice(&[b, gg, rr, 255]);
    } }
    a.art = g.bitmap(256, 256, &px);
    a.icons.insert("clip:2".into(), g.bitmap(256, 256, &px));
    let mut base = state();
    base.art_col = crate::media::art_color(256, 256, &px);
    { let k = crate::ia::badge(); let i = crate::shell::load_icon(k).and_then(|(w, h, p)| g.bitmap(w, h, &p)); a.icons.insert(k.into(), i); }
    for app in &base.apps { let i = crate::shell::load_icon(&app.icon).and_then(|(w, h, p)| g.bitmap(w, h, &p)); a.icons.insert(app.icon.clone(), i); }
    let (w, h, dpi) = (1100.0f32, 720.0f32, 144.0f32);
    let snap = |name: &str, st: &State, panel: Option<P>, mouse: (f32, f32), from: Option<f32>| {
        let mut bar = Bar::new(w, h);
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { bar.draw(&g, st, &a, 0.016); });
        bar.i.mouse = mouse;
        bar.panel = panel;
        let run = |bar: &mut Bar, t: f32| { let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { let mut k = 0.0; while k < t { bar.draw(&g, st, &a, 0.016); k += 0.016 } }); };
        run(&mut bar, from.unwrap_or(1.6));
        if from.is_none() && mouse.0 > 0.0 { std::thread::sleep(Duration::from_millis(300)); run(&mut bar, 0.5) }
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/{name}.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, st, &a, 0.0); })
    };
    let no = (-1.0, -1.0);
    // Que nada se quede animando en reposo, y lo que cuesta un fotograma de cada panel
    #[cfg(debug_assertions)]
    if std::env::var("RUSTY_REPOSO").is_ok() {
        let Some(t) = g.canvas(1760 * 3 / 2, 760 * 3 / 2) else { return Ok(()) };
        for p in P::ALL.into_iter().map(Some).chain([None]) {
            let mut s = state(); s.menu_app = "Explorador de archivos".into(); s.cfg.glass = true; s.cfg.opacity = 0.8; s.cfg.edge = 1;
            let mut bar = Bar::new(1760.0, 760.0); bar.panel = p; bar.i.mouse = (900.0, 500.0);
            let mut one = |n: u32| { let t0 = Instant::now(); let mut m = false; for _ in 0..n { g.begin(&t, 144.0); m = bar.draw(&g, &s, &a, 0.016); let _ = g.end(); } (m, t0.elapsed().as_micros() as u32 / n) };
            one(250); std::thread::sleep(Duration::from_millis(500)); one(60);
            let (m, us) = one(60);
            println!("{p:?}: sigue animando={m}  {us} us por fotograma");
        }
        // La isla mientras se habla y mientras Claude trabaja: esto sí se mueve
        for k in 0..5 {
            let mut s = state(); let t0 = Instant::now();
            if k > 0 && k < 3 { let mut z = crate::voz::Voz { lvl: 0.6, quiet: k == 2, ..Default::default() }; crate::vida::hear(&mut z.words, "abre discord y spotify en mosaico en la pantalla dos", |w| vec![true; w.len()]); s.voz = Some(z) }
            if k > 2 { let mut c = crate::ia::Charla::new(1, "Haz un whoami"); c.step("o_orden", "whoami"); if k == 4 { c.show("uno\ndos\ntres"); } s.ia = Some(c) }
            let mut bar = Bar::new(1760.0, 760.0);
            let mut one = |n: u32| { let t0 = Instant::now(); let mut m = false; for _ in 0..n { g.begin(&t, 144.0); m = bar.draw(&g, &s, &a, 0.016); let _ = g.end(); } (m, t0.elapsed().as_micros() as u32 / n) };
            one(250); while t0.elapsed().as_millis() < 700 { std::thread::sleep(Duration::from_millis(50)) } one(60);
            let (m, us) = one(200);
            println!("{}: sigue animando={m}  {us} us por fotograma", ["nada", "oyendo", "pensando", "haciendo", "con resultado"][k]);
        }
        return Ok(());
    }
    crate::instala::shots(&g, dir, &|w, h| wallpaper(&g, w, h))?;
    snap("0_barra", &base, None, no, None)?;
    let bh = h - 28.0;
    snap("0_hover_app", &base, None, (330.0, bh), None)?;
    snap("0_hover_media", &base, None, (600.0, bh), None)?;
    for (k, t) in [0.05, 0.10, 0.16, 0.24].into_iter().enumerate() { snap(&format!("1_abre_{k}"), &base, Some(P::Dash), no, Some(t))? }
    for p in P::ALL {
        let mut s = state(); s.art_col = base.art_col; s.menu_app = "Explorador de archivos".into(); s.focus = match p { P::Notes => Some(Field::Note), _ => None };
        s.tray = (0..8).map(|_| TrayIcon { icon: base.apps[1].icon.clone(), ..Default::default() }).collect();
        if p == P::ZoneEdit { s.zed = Some((Some(1), s.cfg.layouts[1].tree.clone())); s.zone_ed.set("Principal y dos") }
        if matches!(p, P::Modos | P::ModoEdit | P::ModoWeb | P::ModoAuto | P::Dash) { s.cfg.modo = Some(1); let m = &mut s.cfg.modos[1]; m.set.gx = Some("Directo".into()); m.lista = Some(("spotify:playlist:x".into(), "Para el directo".into())); m.cuando = crate::rutinas::Cuando { hora: Some(17 * 60 + 30), dias: 31, llamada: true, apps: vec![crate::rutinas::Abre { name: base.apps[2].name.clone(), exe: base.apps[2].exe.clone(), icon: base.apps[2].icon.clone() }] }; m.set.wall = Some(4); m.layout = Some(1); m.apps = base.apps.iter().take(3).map(|a| Placed { name: a.name.clone(), launch: a.launch.clone(), exe: a.launch.clone(), aumid: String::new(), rect: [0; 4], max: false, ..Default::default() }).collect(); for (j, (t, v)) in [("Lo-fi para estudiar - YouTube", vec!["https://www.youtube.com/watch?v=jfKfPfyJRdk", "https://docs.rs/windows/latest/windows/"]), ("", vec![])].into_iter().enumerate() { m.apps[j].exe = r"C:\opera.exe".into(); m.apps[j].title = t.into(); m.apps[j].pages = v.into_iter().map(String::from).collect() } if p == P::ModoWeb { s.web_at = Some((1, 0)); s.web_ed.set("twitch.tv"); s.focus = Some(Field::Web) } s.med = Some(1); s.modo_ed.set("Directo") }
        if matches!(p, P::Zones | P::ModoEdit | P::Modos) { s.screens = [("2", 0usize, 1.85f32), ("1", 1, 1.83)].map(|(n, zone, aspect)| Screen { name: n.into(), n: n.into(), main: n == "1", zone, aspect, ..Default::default() }).to_vec(); s.zone_to = Some(1); s.cfg.modos[1].on.insert("2".into(), 0); }
        if p == P::Calendar { s.cal_ed.set("Gimnasio todos los lunes de 7 a 8") }
        snap(&format!("2_{p:?}"), &s, Some(p), no, None)?;
    }
    let mut s = state(); s.search.set("15% de 249"); s.focus = Some(Field::Search); s.run_search(); snap("3_busca_cuenta", &s, Some(P::Launcher), no, None)?;
    s.search.set("pa"); s.run_search(); snap("3_busca", &s, Some(P::Launcher), no, None)?;
    {
        use crate::centro::{scene, size, Face};
        for (name, face, text, mode, glass) in [("c_vacio", Face::Find, "", 0u8, false), ("c_busca", Face::Find, "pa", 0, true), ("c_web", Face::Find, "faro de noche", 4, false), ("c_archivos", Face::Find, "", 3, false), ("c_atajos", Face::Keys, "", 0, false), ("c_ia", Face::Find, "ponme algo para estudiar", 0, false), ("c_orden", Face::Find, "apagar en 30 min", 0, false), ("c_pista", Face::Find, "apa", 0, false), ("c_modo", Face::Find, "jug", 0, false), ("c_porta", Face::Find, "", 5, false), ("c_porta0", Face::Find, "zzz", 5, true), ("c_atajos2", Face::Keys, "", 0, true)] {
            let mut s = state(); s.search.set(text); s.focus = Some(Field::Search); s.mode = mode; s.cfg.ia = name == "c_ia";
            if glass { s.cfg.glass = true; s.cfg.opacity = 0.8; s.cfg.only_ours = true }
            s.found = if text == "pa" { [(r"C:\Yo\Documentos\Pagos 2026.pdf", "Archivo"), (r"D:\Fotos\Paris", "Carpeta")].into_iter().map(|(p, k)| Entry { name: p.rsplit('\\').next().unwrap().into(), kind: k, icon: base.apps[1].icon.clone(), launch: p.into() }).collect() } else { vec![] };
            let c = |id: u64, t: &str, size, app: &str, pin, ago: u64| crate::porta::Clip { id, text: t.into(), size, hash: id, when: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - ago, app: app.into(), pin };
            s.clips = vec![c(1, "https://es.wikipedia.org/wiki/Faro", (0, 0), "chrome", false, 20), c(2, "", (1920, 1080), "SnippingTool", false, 300), c(3, "fn main() {\n    println!(\"hola\");\n}", (0, 0), "Code", false, 7300), c(4, "Calle del Faro 12, 3.º B, 28001 Madrid", (0, 0), "notepad", true, 200_000)];
            s.find(false); s.sel = if text == "pa" { 1 } else { 0 };
            let (cw, ch) = size(face, &s);
            let mut i = Inter { mouse: (-1.0, -1.0), blink: true, ..Default::default() };
            let q = r(20.0, 20.0, cw, ch);
            let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..60 { scene(&g, &s, &a, &mut i, face, q, 0.016, 1.0); });
            g.shot(((cw + 40.0) * 1.5) as u32, ((ch + 40.0) * 1.5) as u32, dpi, &format!("{dir}/{name}.bmp"), || { wallpaper(&g, cw + 40.0, ch + 40.0); scene(&g, &s, &a, &mut i, face, q, 0.0, 1.0); })?;
        }
    }
    // Menú del clic derecho: lista de apps, resultados y ventana del centro
    {
        use crate::menu::*;
        let cx = |s: &State, at, pinned| { let e = Entry { kind: "App", ..s.all_apps.first().cloned().unwrap_or_default() }; let info = Info { target: r"C:\P\x.exe".into(), ..Default::default() }; Some(Ctx { rows: rows(&e, &info, pinned), e, info, at, sel: None }) };
        let mut s = state(); s.art_col = base.art_col; s.cfg.modo = Some(1); s.modo_open = true; snap("k_modos", &s, Some(P::Dash), (550.0, 330.0), None)?;
        { let mut s = state(); s.upd.rel = Some(crate::actualiza::sample()); snap("k_act_centro", &s, Some(P::Control), no, None)?; }
        for (n, step) in [("nueva", Step::Found), ("baja", Step::Down(0.42)), ("aldia", Step::Latest), ("falla", Step::Fail("No hay conexión con GitHub.".into()))] {
            let mut s = state(); s.art_col = base.art_col;
            if n == "nueva" || n == "baja" { s.upd.rel = Some(crate::actualiza::sample()) }
            s.upd.step = step; snap(&format!("k_act_{n}"), &s, Some(P::Update), no, None)?;
        }
        // Llamada de Discord: sin conectar, conectada y los pasos; y la barra escuchando
        {
            use crate::{discord::{Link, Persona, Sala}, llamada::{Call, Eco}, voz::Voz};
            let mut c = Call::new(); c.since = Instant::now().checked_sub(Duration::from_secs(1512)).unwrap_or_else(Instant::now); c.eco = Eco { vol: 0.8, me: 0.3, them: 0.5 };
            let p = |id: &str, n: &str, talking, mic_off, me| Persona { id: id.into(), name: n.into(), vol: 100.0, talking, mic_off, me, ..Default::default() };
            let sala = Sala { id: "1".into(), name: "Partidita".into(), people: vec![p("11", "Nora", true, false, false), p("27", "Leo", false, true, false), p("35", "Tú", false, false, true), p("48", "Iris", false, false, false)], ..Default::default() };
            {
                use crate::encargos::Encargo;
                let mut s = state(); s.art_col = base.art_col; s.cfg.order.insert(2, Isl::Enc);
                s.encargos = vec![Encargo::sample("Vuelos baratos a Lisboa en marzo", "", 9, 142, Some((true, "El más barato sale el martes 9 por la mañana, desde 38 €".into(), Some("x".into())))), Encargo::sample("Comparar tres monitores de 27 pulgadas para jugar y dejarlo en una nota", "Leyendo rtings.com", 6, 48, None), Encargo::sample("Resumen de las novedades de Rust", "", 2, 12, Some((false, "Claude no contesta. Mira la conexión a internet".into(), None)))];
                snap("e_barra", &s, None, no, None)?; snap("e_panel", &s, Some(P::Encargos), no, None)?;
            }
            let mut s = state(); s.art_col = base.art_col; s.cfg.order.insert(2, Isl::Call); s.call = Some(c.clone());
            snap("l_barra1", &s, None, no, None)?; snap("l_panel1", &s, Some(P::Call), no, None)?;
            s.focus = Some(Field::Cid); s.cid_ed.set("1234567890123456789"); s.sec_ed.set("abcdefghijklmnopqrstuvwxyz"); snap("l_conectar", &s, Some(P::CallLink), no, None)?;
            s.focus = None; c.sala = Some(sala); c.mic_off = true; s.call = Some(c); s.link = Link::On("Tú".into());
            snap("l_barra2", &s, None, no, None)?; snap("l_panel2", &s, Some(P::Call), no, None)?; snap("l_conectada", &s, Some(P::CallLink), no, None)?;
            // En un servidor, con sus canales; y una llamada directa: sin permiso para el chat, con él y con un fallo al enviar
            {
                use crate::discord::{Canal, Mensaje};
                let k = |id: &str, n: &str, limit, people| Canal { id: id.into(), name: n.into(), pos: 0, limit, people };
                let base = s.call.clone().unwrap(); let sala = base.sala.clone().unwrap();
                let mut c = base.clone(); let q = c.sala.as_mut().unwrap(); q.server = "La Cueva".into(); q.guild = "9".into();
                q.canales = vec![k("0", "General", 0, vec![p("51", "Bruno", false, false, false), p("52", "Alma", false, false, false)]), k("1", "Partidita", 5, vec![]), k("2", "Dúos", 2, vec![p("53", "Iker", false, false, false), p("54", "Vera", false, false, false)]), k("3", "Música", 0, vec![]), k("4", "Trabajo en silencio con nombre larguísimo", 0, vec![]), k("5", "Ausentes", 0, vec![])];
                s.call = Some(c.clone()); snap("l_canales", &s, Some(P::Call), no, None)?; snap("l_canales2", &s, Some(P::Call), (190.0, 100.0), None)?;
                c.sala.as_mut().unwrap().people.truncate(1); c.sala.as_mut().unwrap().people[0].me = true; s.call = Some(c); snap("l_canales3", &s, Some(P::Call), no, None)?;
                let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 - 1_420_070_400_000;
                let t = |ago: u64, who: &str, n: &str, t: &str, f: &str| Mensaje { id: (ms - ago * 60_000) << 22, who: who.into(), name: n.into(), pic: String::new(), me: who == "35", text: t.into(), file: f.into() };
                let mut c = base; c.mic_off = false; let q = c.sala.as_mut().unwrap(); *q = Sala { id: "d".into(), direct: true, people: vec![sala.people[2].clone(), sala.people[0].clone()], ..Default::default() };
                s.call = Some(c.clone()); snap("l_directa1", &s, Some(P::Call), no, None)?;
                s.chat.wait = true; snap("l_directa2", &s, Some(P::Call), no, None)?; s.chat.wait = false;
                c.sala.as_mut().unwrap().chat = Some(vec![t(40, "11", "Nora", "¿Echamos una?", ""), t(22, "35", "Tú", "Dame cinco minutos que termino una cosa y me conecto, que hoy sí que toca ganar", ""), t(21, "35", "Tú", "ya", ""), t(12, "11", "Nora", "Mira esto 😂", "captura.png"), t(3, "11", "Nora", "https://es.wikipedia.org/wiki/Faro", ""), t(1, "35", "Tú", "jajaja", "")]);
                s.call = Some(c); s.focus = Some(Field::Dm); s.dm_ed.set("voy para allá"); snap("l_directa3", &s, Some(P::Call), no, None)?;
                s.chat.note = "No sé si ha salido: míralo en Discord".into(); snap("l_directa4", &s, Some(P::Call), no, None)?; s.chat.note.clear(); s.focus = None;
            }
            s.voz = Some(Voz { espera: Some(Instant::now() + Duration::from_secs(5)), ..Default::default() }); snap("l_voz7", &s, None, no, None)?;
            for (n, t, w, end) in [("l_voz1", "", [0.4, 0.8, 1.0, 0.7, 0.3], None), ("l_voz2", "abre discord y spotify en mosaico en la pantalla dos", [0.3, 0.6, 0.9, 0.8, 0.5], None), ("l_voz3", "Abre discord y spotify en mosaico en la pantalla dos", [0.0; 5], Some(true)), ("l_voz4", "No te he entendido", [0.0; 5], Some(false))] {
let ago = |ms: u64| Instant::now().checked_sub(Duration::from_millis(ms)).unwrap_or_else(Instant::now);
                let n_w = t.split(' ').count() as u64;
                let words = if end.is_some() { vec![] } else { t.split_whitespace().enumerate().map(|(k, w)| crate::vida::Palabra { t: w.into(), at: ago((n_w - k as u64) * 200 - 90), lit: ["abre", "discord", "spotify", "mosaico", "pantalla"].contains(&w).then(|| ago((n_w - k as u64) * 200 - 90)) }).collect() };
                s.voz = Some(Voz { text: t.into(), words, lvl: w[2], since: ago(9000), end: end.map(|b| (b, Instant::now() + Duration::from_secs(9))), ..Default::default() }); snap(n, &s, None, no, None)?;
                if n == "l_voz2" { let z = s.voz.as_mut().unwrap(); z.quiet = true; snap("l_voz5", &s, None, no, None)?; let z = s.voz.as_mut().unwrap(); z.quiet = false; for k in 0..12 { let w = z.words[k % 9].clone(); z.words.push(w) } snap("l_voz6", &s, None, no, None)?; }
            }
        }
        // Claude: pensando, a medias, preguntando, con la respuesta y sin poder
        {
            use crate::ia::{Charla, De, Paso, Pregunta};
            let ago = |ms: u64| Instant::now().checked_sub(Duration::from_millis(ms)).unwrap_or_else(Instant::now);
            let st = |i: &str, t: &str, ok| Paso { de: Some(De::Claude), icon: i.into(), text: t.into(), ok, at: ago(9000), done: ago(9000) };
            let (ex, nt) = (r"C:\Windows\explorer.exe", r"C:\Windows\System32\notepad.exe");
            for (n, ask, pasos, say, q, end) in [
                ("i_piensa", "Prepárame la pantalla pequeña para estudiar y pon algo tranquilo", vec![], "", false, None),
                ("i_pasos", "Prepárame la pantalla pequeña para estudiar y pon algo tranquilo", vec![st("web", "Buscar «música tranquila para estudiar»", Some(true)), st(nt, "Abrir Bloc de notas · en la pantalla izquierda", Some(true)), st("reloj", "Temporizador de 25 min", None)], "", false, None),
                ("i_pregunta", "Cierra todo lo del trabajo", vec![st("o_open", "Mirando las ventanas", Some(true))], "", true, None),
                ("i_fin", "Prepárame la pantalla pequeña para estudiar y pon algo tranquilo", vec![st("web", "Buscar «música tranquila para estudiar»", Some(true)), st(nt, "Abrir Bloc de notas · en la pantalla izquierda", Some(true)), st("reloj", "Temporizador de 25 min", Some(true)), st(ex, "Traer Explorador de archivos", Some(true))], "Tienes las notas y los apuntes en la pantalla pequeña, música tranquila en YouTube y 25 minutos en marcha.", false, Some(true)),
                ("i_barra", "Abre el Bloc de notas", vec![st(nt, "Abrir Bloc de notas", Some(true))], "", false, Some(true)),
                ("i_quien", "Baja un poco esto, pasa de canción y prepárame lo de estudiar", vec![st("o_vol", "Volumen al 30 %", Some(true)), st("o_vol", "Bajar el volumen", Some(true)), st("o_vol", "Siguiente canción", Some(true)), st(nt, "Abrir Bloc de notas · en la pantalla izquierda y ocupando la mitad", None)], "Lo tienes todo listo: música bajita y las notas a la izquierda.", false, None),
                ("i_mal", "Mándale un mensaje a Leo", vec![], "No puedo enviar mensajes; puedo abrirte Discord para que se lo escribas.", false, Some(true)),
                ("i_falla", "Abre lo de ayer", vec![], "Has llegado al límite de tu plan de Claude. Prueba más tarde", false, Some(false)),
            ] {
                let mut s = state(); s.art_col = base.art_col;
                let mut c = Charla::new(1, ask); if !n.ends_with("_si") && !n.starts_with("i_barra") { c.claude = Some(ago(9000)) } c.pasos = pasos; c.dice = (n != "i_barra" && n != "i_falla" && !say.is_empty()).then_some(De::Claude); if n == "i_barra" { c.pasos[0].de = Some(De::Barra) } if n == "i_quien" { for (p, d) in c.pasos.iter_mut().zip([De::Barra, De::Laya, De::Ayuda, De::Claude]) { p.de = Some(d) } } c.say = say.into(); c.told = ago(9000); c.end = end.map(|b| (b, Instant::now() + Duration::from_secs(9)));
                if q { c.q = Some(Pregunta { text: "¿Cierro Explorador de archivos, Bloc de notas, Paint?".into(), opts: vec!["Sí".into(), "No".into()], tx: std::sync::mpsc::channel().0, at: Instant::now(), then: None }) }
                s.ia = Some(c); snap(n, &s, None, no, None)?;
            }
            // Órdenes sin ventana, y la respuesta a medio escribir
            for (n, ask, cmd, out, more, say, told, done) in [
                ("i_orden", "Haz un whoami", "whoami", vec!["mi-pc\\ana"], 0, "Tu usuario es ana, en el equipo mi-pc.", 9000, true),
                ("i_orden_larga", "Qué está comiendo más memoria", "Get-Process | sort WS -Descending | select -First 20", vec!["Name             WS(M)", "opera              812", "Discord            644", "explorer           231", "Spotify            220", "SearchHost         180"], 14, "", 9000, false),
                ("i_escribe", "Qué es un aeroplano", "", vec![], 0, "Un aeroplano es un avión: una máquina más pesada que el aire que se sostiene gracias a las alas y avanza empujada por uno o varios motores. Lo de «aeroplano» es como se le llamaba al principio.", 0, true),
            ] {
                let mut s = state(); s.art_col = base.art_col;
                let mut c = Charla::new(1, ask); c.claude = Some(ago(9000)); if !cmd.is_empty() { c.pasos = vec![st("o_orden", cmd, done.then_some(true))] }
                c.out = out.into_iter().map(String::from).collect(); c.more = more; c.out_at = ago(9000); c.say = say.into(); c.told = ago(told); c.end = done.then(|| (true, Instant::now() + Duration::from_secs(9)));
                s.ia = Some(c); snap(n, &s, None, no, None)?;
            }
            // Una pregunta larguísima: el texto entero, o con rueda, y los botones siempre a la vista
            const SUDOKU: &str = "Rellenar este sudoku exige resolver un tablero de 9x9 con muchas casillas vacías y después escribir cada número con clics. Lo voy a hacer en el orden habitual, pero antes de tocar nada preferiría no equivocarme con la solución. Puedo usar el botón «Solución» del propio juego, que lo resuelve directamente.\n¿Quieres que pulse «Solución» para que el juego complete el tablero?";
            let enorme = [SUDOKU; 4].join("\n");
            #[allow(non_snake_case)] let ENORME = &enorme;
            { let mut s = state(); s.art_col = base.art_col; let mut c = Charla::new(1, "Completa el sudoku que hay en pantalla"); c.say = enorme.clone(); c.claude = Some(ago(9000)); c.told = ago(9000); c.roll.set((150.0, 150.0, 900.0)); c.end = Some((true, Instant::now() + Duration::from_secs(9))); s.ia = Some(c); snap("i_largo_bajado", &s, None, no, None)?; }
            // Modo libre: a medias, preguntando antes de comprar y al encenderlo
            for (n, ask, pasos, q, opts) in [
                ("i_libre", "Busca en YouTube cómo hacer pan y pon el primer vídeo", vec![st("web", "youtube.com", Some(true)), st("o_ojo", "Mirando la ventana", Some(true)), st("o_tecla", "Escribir «cómo hacer pan»", Some(true)), st("o_dedo", "Pulsar «Pan casero fácil, paso a paso»", None)], "", vec![]),
                ("i_libre_duda", "Compra la camiseta de la tienda", vec![st("o_ojo", "Mirando la ventana", Some(true))], "¿Pulso «Comprar ahora» en Opera?", vec!["Sí", "No"]),
                ("i_terminal", "Haz un hola mundo en bash", vec![st("o_open", "Abrir Terminal", Some(true))], "¿Ejecuto «echo 'echo hola' > hola.sh && bash hola.sh» en Terminal?", vec!["Sí", crate::ia::TODO, "No"]),
                ("i_terminal_seria", "Limpia la carpeta de pruebas", vec![st("o_open", "Abrir Terminal", Some(true))], "Puede borrar cosas. ¿Ejecuto «rm -rf pruebas» en Terminal?", vec!["Sí", "No"]),
                ("i_libre_spoti", "Pon mi lista de correr", vec![st("o_nota", "Correr, tu lista", Some(true))], "", vec![]),
                ("i_libre_si", "Modo libre", vec![], crate::app::LIBRE_AVISO, vec!["Encenderlo", "Ahora no"]),
                ("i_sudoku", "Completa el sudoku que hay en pantalla", vec![st("o_ojo", "Mirando la ventana", Some(true))], SUDOKU, vec!["Sí", "No"]),
                ("i_sudoku_enorme", "Completa el sudoku que hay en pantalla", vec![st("o_ojo", "Mirando la ventana", Some(true))], ENORME.as_str(), vec!["Sí", "No"]),
                ("i_yolo_si", "Modo YOLO", vec![], crate::app::YOLO_AVISO, vec!["Encenderlo", "Ahora no"]),
                ("i_yolo", "Rellena el formulario con mis datos de siempre y envíalo", vec![st("o_dedo", "Pulsar «Enviar»", None)], "", vec![]),
                ("i_turbo_si", "Modo turbo", vec![], crate::app::TURBO_AVISO, vec!["Encenderlo", "Ahora no"]),
                ("i_turbo", "Rellena el formulario con mis datos de siempre y envíalo", vec![st("o_tecla", "Escribir «Ana»", Some(true)), st("o_dedo", "Pulsar «Acepto las normas»", Some(true)), st("o_dedo", "Pulsar «Enviar»", None)], "", vec![]),
            ] {
                let mut s = state(); s.art_col = base.art_col; s.cfg.ia_turbo = n == "i_turbo"; s.cfg.ia_yolo = n == "i_yolo";
                let mut c = Charla::new(1, ask); if !n.ends_with("_si") && !n.starts_with("i_barra") { c.claude = Some(ago(9000)) } c.pasos = pasos;
                if !q.is_empty() { c.q = Some(Pregunta { text: q.into(), opts: opts.iter().map(|o| o.to_string()).collect(), tx: std::sync::mpsc::channel().0, at: Instant::now(), then: None }) }
                s.ia = Some(c); snap(n, &s, None, no, None)?;
            }
            let mut s = state(); s.cfg.ia = true; s.cfg.ia_libre = true; s.cfg.ia_turbo = true; s.cfg.ia_modelo = "claude-sonnet-5-6".into(); s.cfg.voice = true; let mut bar = Bar::new(w, h); bar.panel = Some(P::AjClaude);
            for _ in 0..2 { let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..120 { bar.draw(&g, &s, &a, 0.016); }); }
            g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/i_libre_ajuste.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
            {
                use crate::guia::Cartel;
                let c = |t: &str, p: &str, q: Option<[i32; 4]>, zona: (f32, f32)| Cartel { texto: t.into(), para: p.into(), q, zona, ..Default::default() };
                let bot = |g: &Gfx, q: [i32; 4], t: &str| { let q = r(q[0] as f32, q[1] as f32, (q[2] - q[0]) as f32, (q[3] - q[1]) as f32); g.rect(q, 6.0, Col::hex(0x3A3F4B)); g.text(t, q, 13.0, 500, WHITE, 1) };
                let (q1, q2, q3) = ([300, 120, 420, 152], [60, 330, 180, 362], [760, 200, 880, 232]);
                g.shot(1440, 810, dpi, &format!("{dir}/g_guia.bmp"), || { wallpaper(&g, 960.0, 540.0); g.rect(r(40.0, 40.0, 880.0, 420.0), 10.0, Col::hex(0x23262E)); bot(&g, q1, "Ajustes de voz"); crate::guia::muestra(&g, ACCENTS[0], 960.0, 540.0, &[c("Pulsa «Ajustes de voz»", "Ahí se elige el micro con el que te oyen los demás.", Some(q1), (0.0, 0.0))]) })?;
                g.shot(1440, 810, dpi, &format!("{dir}/g_varias.bmp"), || { wallpaper(&g, 960.0, 540.0); g.rect(r(40.0, 40.0, 880.0, 420.0), 10.0, Col::hex(0x23262E)); bot(&g, q1, "Micrófono"); bot(&g, q2, "Volumen"); bot(&g, q3, "Guardar"); crate::guia::muestra(&g, ACCENTS[1], 960.0, 540.0, &[c("Elige tu micro", "", Some(q1), (0.0, 0.0)), c("Sube el volumen", "Solo si te oyen flojito.", Some(q2), (0.0, 0.0)), c("Guarda los cambios", "", Some(q3), (0.0, 0.0)), c("Saca la pizza a las nueve", "", None, (1.0, 0.0))]) })?;
            }
            g.shot(900, 260, dpi, &format!("{dir}/i_dedo.bmp"), || { wallpaper(&g, 600.0, 174.0); for (k, t) in [0.2f32, 0.36, 0.5, 1.2].into_iter().enumerate() { let q = r(30.0 + 145.0 * k as f32, 60.0, 100.0, 34.0); g.rect(q, 6.0, WHITE.a(0.9)); crate::overlay::paint(&g, ACCENTS[0], (q.cx() - 60.0 * (1.0 - (t / 0.34).min(1.0)), q.cy()), q, t, 0.34, 1.0) } })?;
        }
        let mut s = state(); s.ctx = cx(&s, (760.0, 420.0), false); snap("k_lista", &s, Some(P::Launcher), (800.0, 470.0), None)?;
        s.search.set("pa"); s.run_search(); s.ctx = cx(&s, (1200.0, 720.0), true); snap("k_busca", &s, Some(P::Launcher), no, None)?;
        let mut s = state(); s.search.set("pa"); s.find(false); s.ctx = cx(&s, (300.0, 200.0), false);
        let (cw, ch) = crate::centro::size(crate::centro::Face::Find, &s);
        let mut i = Inter { mouse: (330.0, 262.0), blink: true, ..Default::default() };
        g.shot(((cw + 40.0) * 1.5) as u32, ((ch + 40.0) * 1.5) as u32, dpi, &format!("{dir}/k_centro.bmp"), || { wallpaper(&g, cw + 40.0, ch + 40.0); for _ in 0..12 { crate::centro::scene(&g, &s, &a, &mut i, crate::centro::Face::Find, r(20.0, 20.0, cw, ch), 0.05, 1.0); } })?;
    }
    // GoXLR: con aparato y sin él; y una app levantada en la barra, a medio camino
    {
        let mut on = [[false; 6]; 8];
        for (i, row) in on.iter_mut().enumerate() { row[0] = true; row[1] = i % 3 == 0; row[4] = i == 2 }
        let gx = crate::goxlr::Gx { serial: "S0".into(), profile: "Default".into(), profiles: vec!["Default".into(), "Juego".into()], outs: vec![(0, "Auriculares"), (1, "Stream Mix"), (3, "Chat Mic"), (4, "Sampler"), (5, "Line Out")], on };
        for (name, x, dirty, glass, p) in [("g_routing", Some(gx.clone()), false, false, P::Goxlr), ("g_routing2", Some(gx.clone()), true, true, P::Goxlr), ("g_nada", None, false, false, P::Goxlr), ("g_menu", Some(gx), false, false, P::Tools)] {
            let mut s = state(); s.gx = x; s.gx_dirty = dirty; if glass { s.cfg.glass = true; s.cfg.opacity = 0.8 }
            snap(name, &s, Some(p), (550.0, 540.0), None)?;
        }
        for (name, hold, lift) in [("m_espera", 1.8f32, false), ("m_mover", 0.0, true)] {
            let s = state();
            let mut bar = Bar::new(w, h);
            let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..60 { bar.draw(&g, &s, &a, 0.016); });
            let key = s.apps[1].key.clone();
            if lift { bar.i.lift = Some((key, APPS_X + 60.0)) } else { bar.i.hold = Instant::now().checked_sub(Duration::from_secs_f32(hold)).map(|t| (key, t)) }
            g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/{name}.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
        }
    }
    // Lo que cuesta cada dibujo de la ventana del centro, con y sin efecto de reposo
    for air in [0u8, 5] { for face in [crate::centro::Face::Find, crate::centro::Face::Keys] {
        let mut s = state(); s.cfg.air = air; s.search.set("pa"); s.find(false);
        let (cw, ch) = crate::centro::size(face, &s);
        let mut i = Inter { mouse: (-1.0, -1.0), ..Default::default() };
        let cv = g.canvas((cw * 1.5) as u32, (ch * 1.5) as u32).unwrap();
        for part in ["todo", "fondo"] {
            let t = Instant::now();
            for _ in 0..60 { g.begin(&cv, dpi); if part == "todo" { crate::centro::scene(&g, &s, &a, &mut i, face, r(0.0, 0.0, cw, ch), 0.016, 1.0); } else { crate::ui::base(&g, &s.cfg, r(0.0, 0.0, cw, ch), 26.0) } g.end()?; }
            println!("centro {face:?} reposo {air} {part}: {} us", t.elapsed().as_micros() / 60);
        }
    } }
    for d in 1..6 { let mut s = state(); s.cfg.design = d; s.cfg.accent = [0, 5, 3, 0, 4, 2][d as usize]; snap(&format!("4_diseno{d}"), &s, Some(P::Control), no, None)? }
    for (d, p) in [(1, P::Dash), (2, P::Dash), (3, P::Dash), (4, P::Dash), (5, P::Dash), (3, P::Tools), (5, P::Notifs), (4, P::Calendar), (1, P::Music), (2, P::Music), (3, P::Music), (4, P::Music), (5, P::Music), (2, P::Tools)] { let mut s = state(); for f in crate::panels::FAMS { s.cfg.set_look(f.0, d) } snap(&format!("4_{p:?}_{d}"), &s, Some(p), no, None)? }
    for (k, d) in [(0, 3), (1, 1), (4, 5), (10, 2)] { let mut s = state(); s.look = k; s.cfg.set_look(crate::panels::FAMS[k].0, d); snap(&format!("4_aspecto{k}"), &s, Some(P::Look), no, None)? }
    for (k, kind) in [ToastKind::Code, ToastKind::Resume, ToastKind::Notif, ToastKind::Update].into_iter().enumerate() {
        let mut s = state();
        s.toast = Some(Toast { kind, icon: s.apps[3].icon.clone(), app: "GitHub".into(), title: ["731046", "¿Seguir donde lo dejaste?", "Maya", "Versión 1.2.0 lista"][k].into(), body: "¿Seguimos quedando a las 12:30?".into(), more: 0.0, copied: false, until: Instant::now() + Duration::from_secs(60) });
        s.timer.end = Some(Instant::now() + Duration::from_secs(1497));
        snap(&format!("5_aviso{k}"), &s, None, no, None)?;
    }
    let mut s = state(); s.osd = Osd { icon: Some(s.apps[3].icon.clone()), value: 0.36, until: Some(Instant::now()), ..Default::default() }; snap("6_osd", &s, None, no, None)?;
    let mut s = state(); s.media = None; s.cfg.top = true; snap("7_arriba_sin_musica", &s, Some(P::Dash), no, None)?;
    {
        let mut bar = Bar::new(w, h); bar.zones = true; bar.i.mouse = (420.0, h - 60.0);
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { for _ in 0..120 { bar.draw(&g, &base, &a, 0.016); } });
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/8_soltar.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &base, &a, 0.0); })?;
        let mut bar = Bar::new(w, h); let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { bar.draw(&g, &base, &a, 0.016); });
        if let Some(q) = bar.i.hits.iter().find(|q| q.1 == A::App(0)).map(|q| q.0) { bar.i.mouse = (q.cx(), q.cy()) }
        for _ in 0..2 { let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { for _ in 0..40 { bar.draw(&g, &base, &a, 0.016); } }); std::thread::sleep(Duration::from_millis(350)) }
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/8_miniaturas.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &base, &a, 0.0); })?;
    }
    // Ajustes: Claude y voz con cada fuente, y la prueba de Ollama
    {
        use crate::ollama::Prueba;
        for (k, (fuente, key, model, p)) in [(0, false, "", Prueba::Nada), (1, false, "", Prueba::Nada), (1, false, "glm-5.3-flash", Prueba::Nada), (1, true, "glm-5.3-flash", Prueba::Bien(840)), (1, true, "otro", Prueba::Mal(crate::ollama::why("404"))), (1, true, "mimo-v2.6-flash", Prueba::Sin)].into_iter().enumerate() {
            let mut s = state(); s.cfg.ia = true; s.cfg.voice = true; s.cfg.ia_fuente = fuente; s.cfg.ia_ollama = model.into(); s.ol_mod_ed.set(model); s.ol_key = key; s.ol_test = p;
            { use crate::{laya::Sabe, prepara::{va_laya, Est}}; for e in &mut s.prep.est { *e = Est::Bien(String::new()) } s.prep.est[3] = va_laya([Sabe::Bien(5), Sabe::Nada, Sabe::Mal("sin memoria".into()), Sabe::Lenta(212), Sabe::Nada, Sabe::Nada][k].clone()); }
            if k == 2 { s.ol_key_ed.set("0123456789abcdef0123456789"); s.focus = Some(Field::OlKey) }
            s.cfg.apodos = [("discord", "Discord Canary"), ("navegador", "Opera GX")].map(|(d, a)| crate::apodos::Apodo { dicho: d.into(), app: a.into(), launch: String::new() }).to_vec();
            snap(&format!("aj_claude{k}"), &s, Some(P::AjClaude), no, None)?;
            if k == 3 {
                let mut bar = Bar::new(w, h); bar.panel = Some(P::AjClaude);
                for _ in 0..2 { let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for k in 0..120 { if k == 60 { let m = bar.i.scroll.get(&P::AjClaude).map_or(0.0, |s| s.2); bar.i.scroll.insert(P::AjClaude, (m, m, m)); } bar.draw(&g, &s, &a, 0.016); }); }
                g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/aj_claude3_fin.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
                s.menu_app = s.apps[0].key.clone(); snap("aj_menu_ollama", &s, Some(P::Ajustes), no, None)?;
            }
        }
    }
    // Preparar la IA: sin nada, a medias, esperando a la persona, y todo listo
    {
        use crate::prepara::{Est, Prep};
        let (b, f, m) = (|t: &str| Est::Bien(t.into()), |t: &str| Est::Falta(t.into()), |t: &str| Est::Mal(t.into()));
        let none = [f("Es quien entiende y quien te oye. Se descarga de Anthropic: unos 330 MB"), f(crate::prepara::ENTRA), f(crate::prepara::FIATE), f("Opcional. Hace lo sencillo al instante, sin salir de tu PC. 411 MB"), f("Para contestar «sí» o «no» y para cuando no haya internet. Windows te pedirá permiso"), f("Se usará Microphone. Pulsa y di algo para ver si te oye")];
        let mut v = vec![none.clone(), none.clone(), none.clone(), none];
        v[1][0] = Est::Va("Descargando la 2.1.356… 42 %".into(), Some(0.42)); v[1][3] = Est::Va("Descargando… 17 %".into(), Some(0.17)); v[1][5] = m("Windows no deja usar el micrófono a las aplicaciones. Actívalo en sus ajustes, también «Permitir que las aplicaciones de escritorio accedan»");
        v[2][0] = b("Versión 2.1.356"); v[2][1] = b("Has entrado con tu cuenta"); v[2][2] = Est::Va(crate::prepara::NEGRA.into(), None); v[2][3] = b("Funciona: en tu gráfica decide en 12 ms");
        v[3] = [b("Versión 2.1.356"), b("Has entrado con tu cuenta"), b("Aceptada"), crate::prepara::va_laya(crate::laya::Sabe::Lenta(212)), b("Instalada"), b("Te oigo bien por Microphone")];
        for (k, est) in v.into_iter().enumerate() { let mut s = state(); s.cfg.ia = k == 3; s.cfg.voice = true; s.prep = Prep { est, ..Default::default() }; snap(&format!("aj_prepara{k}"), &s, Some(P::AjIa), no, None)?; }
        // Los avisos de la barra se leen enteros
        for (k, t) in ["Pulsa Win + J y habla. Tu voz y lo que pidas van a Anthropic con tu cuenta de Claude", "No hago caso de lo que suena por ellos. Mientras me hablas, baja el volumen o usa auriculares: te entenderé mejor", "Corto"].into_iter().enumerate() {
            let mut s = state(); s.toast = Some(Toast { kind: ToastKind::Info, icon: "o_ia".into(), app: "Claude".into(), title: "Ya puedes pedirle lo que quieras".into(), body: t.into(), more: (g.para_h(t, crate::ui::TOAST_W, 12.5, 400) - 18.0).max(0.0).ceil(), copied: false, until: Instant::now() + Duration::from_secs(60) });
            snap(&format!("aviso_largo{k}"), &s, None, no, None)?;
        }
    }
    // Aspecto por tramos, estilos de la barra y efectos de ventana fotograma a fotograma
    for (k, at) in [330.0, 640.0, 1000.0].into_iter().enumerate() {
        let mut s = state(); s.cfg.fx = [3, 1, 4, 6]; s.cfg.tone = 3;
        let mut bar = Bar::new(w, h); bar.panel = Some(P::Look); bar.i.scroll.insert(P::Look, (at, at, 2000.0));
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || { for _ in 0..120 { bar.i.scroll.insert(P::Look, (at, at, 2000.0)); bar.draw(&g, &s, &a, 0.016); } });
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/9_aspecto{k}.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
    }
    for (k, (tone, glass, edge, acc)) in [(2, false, 1, 0), (0, false, 2, 0), (3, false, 3, 5), (5, false, 4, 1), (0, true, 0, 0), (2, true, 3, 0)].into_iter().enumerate() {
        let mut s = state(); s.cfg.tone = tone; s.cfg.glass = glass; s.cfg.edge = edge; s.cfg.accent = acc; if glass { s.cfg.opacity = 0.8 }
        snap(&format!("9_estilo{k}"), &s, Some(P::Dash), no, None)?;
    }
    // Fondos: cada escena con su paleta y en dos momentos
    for k in 1..=crate::walls::N {
        for (j, t) in [30.0, 60.0].into_iter().enumerate() {
            let b = crate::walls::still(&g, k, &crate::walls::first(k as u8), 1280, 720, t)?;
            g.shot(1280, 720, 96.0, &format!("{dir}/f_{k}{j}.bmp"), || g.image(&b, r(0.0, 0.0, 1280.0, 720.0), 0.0, 1.0))?;
        }
    }
    // Con la música: cada estilo en un golpe de graves, y lo que cuesta
    for k in 1..6u8 {
        let mut s = state(); s.cfg.beat = k; s.cfg.beat_art = k != 5; if let Some(v) = std::env::var("FUERZA").ok().and_then(|v| v.parse().ok()) { s.cfg.beat_amt = v }
        // Se ensaya con el espectro apuntado de una canción (PISTA) o con uno inventado a 120 golpes por minuto
        let song: Vec<[f32; crate::musica::N]> = match std::env::var("PISTA").ok().and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(t) => t.lines().filter_map(|l| l.split(' ').map(|v| v.parse().unwrap_or(0.0)).collect::<Vec<f32>>().try_into().ok()).collect(),
            None => (0..300).map(|f| { let b = (f as f32 * 0.016 * 2.0).fract(); std::array::from_fn(|j| if j < 5 { (1.0 - b * 2.5).max(0.1) } else { 0.15 + 0.3 * (j as f32 * 1.9 + f as f32 * 0.09).sin().abs() }) }).collect(),
        };
        let mut n = crate::musica::Beat { art: Some(base.art_col), ..Default::default() };
        let film = std::env::var("PISTA").is_ok();
        let mut tape = Bar::new(w, h);
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..60 { tape.draw(&g, &s, &a, 0.016); });
        for (f, b) in song.iter().enumerate() {
            crate::musica::advance(&mut n, b, true, 0.016, k); crate::musica::set(n);
            if film && f >= 200 && f < 260 && f % 2 == 0 { g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/v{k}_{:02}.bmp", (f - 200) / 2), || tape.draw_back(&g, &s.cfg))? }
        }
        snap(&format!("b_{k}"), &s, None, no, None)?;
        let mut bar = Bar::new(w, h);
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..60 { bar.draw(&g, &s, &a, 0.016); });
        let cv = g.canvas((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..60 { g.begin(&cv, dpi); bar.draw_back(&g, &s.cfg); g.end()?; }
        println!("golpes {} en {} imágenes", n.turn, song.len());
        println!("música {}: {} us", crate::musica::NAMES[k as usize], t.elapsed().as_micros() / 60);
        if k == 1 { snap("b_panel", &s, Some(P::Dash), no, None)? }
        crate::musica::set(Default::default());
    }
    let mut a = a;
    a.walls = (1..=crate::walls::N).map(|k| crate::walls::still(&g, k, &crate::walls::first(k as u8), crate::walls::TW, crate::walls::TH, 40.0).ok()).collect();
    for (n, p, at, ink) in [("fondos", P::Walls, 0.0, 0u8), ("fondos2", P::Walls, 900.0, 0), ("color", P::Ink, 0.0, 0), ("color2", P::Ink, 0.0, 1), ("color3", P::Ink, 0.0, 2), ("colorf", P::InkW, 0.0, 4), ("asp1", P::Look, 340.0, 0), ("asp2", P::Look, 800.0, 0), ("asp9", P::Look, 9000.0, 0), ("control", P::Control, 0.0, 0)] {
        let mut s = state();
        s.cfg.wall.on = 1; s.ink = ink; s.cfg.edge = 1; s.cfg.air = 1;
        if ink == 2 { s.cfg.air = 3; s.cfg.airink.own = true; s.cfg.edge = 5 }
        let mut bar = Bar::new(w, h); bar.panel = Some(p);
        for _ in 0..2 { let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for k in 0..120 { if at < 9000.0 || k == 0 { bar.i.scroll.insert(p, (at, at, 3000.0)); } bar.draw(&g, &s, &a, 0.016); }); }
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/p_{n}.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
    }
    // Efectos de reposo sobre la barra cerrada
    for k in 1..8u8 {
        let mut s = state();
        s.cfg.air = k; s.cfg.airink.own = k % 2 == 0; s.cfg.airink.h = 0.75;
        let mut bar = Bar::new(w, h);
        let _ = g.shot(8, 8, dpi, &format!("{dir}/_.bmp"), || for _ in 0..60 { bar.draw(&g, &s, &a, 0.016); });
        std::thread::sleep(std::time::Duration::from_millis(150));
        for what in [k, 0] {
            s.cfg.air = what;
            let cv = g.canvas((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32).unwrap();
            let t = std::time::Instant::now();
            for _ in 0..60 { g.begin(&cv, dpi); bar.draw_back(&g, &s.cfg); g.end()?; }
            if what == 0 && k > 1 { continue }
            println!("reposo {}: {} us", crate::ambient::NAMES[what as usize], t.elapsed().as_micros() / 60);
        }
        s.cfg.air = k;
        g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, dpi, &format!("{dir}/r_{k}.bmp"), || { wallpaper(&g, w, h); bar.draw(&g, &s, &a, 0.0); })?;
    }
    // Cambio de aspecto: de tinta azul a ciruela, fotograma a fotograma
    for style in 1..4u8 {
        let (mut s0, mut s1) = (state(), state());
        s0.cfg.accent = 3; s1.cfg.accent = 5; s1.cfg.tone = 3; s1.cfg.melt = style;
        let sheet = || g.canvas((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32).unwrap();
        let (was, is) = (sheet(), sheet());
        let mut bar = Bar::new(w, h); bar.panel = Some(P::Look);
        for (t, s) in [(&was, &s0), (&is, &s1)] { g.begin(t, dpi); for _ in 0..120 { bar.draw(&g, s, &a, 0.016); } g.end()?; g.begin(t, dpi); bar.draw(&g, s, &a, 0.0); g.end()?; }
        let t0 = Instant::now();
        let m = crate::melt::Melt::new(&g, w * 1.5, h * 1.5, (830.0 * 1.5, 420.0 * 1.5), style, spark(&s1.cfg, &s0.cfg.look()), 5)?;
        println!("mapa de la transición {style}: {} us", t0.elapsed().as_micros());
        for k in 0..6 {
            let p = 0.12 + k as f32 * 0.155;
            g.shot((w * dpi / 96.0) as u32, (h * dpi / 96.0) as u32, 96.0, &format!("{dir}/9_cambio{style}_{k}.bmp"), || { wallpaper(&g, w * 1.5, h * 1.5); let _ = m.at(p); g.push(r(0.0, 0.0, w * 1.5, h * 1.5), 0.0, 1.0, None); m.mix(&g, 0.0, 0.0, &was, Some(&is)); g.pop(); for (q, rad, _) in &bar.panes { m.glow(&g, 0.0, 0.0, p, r(q.x * 1.5, q.y * 1.5, q.w * 1.5, q.h * 1.5), rad * 1.5) } })?;
        }
    }
    use crate::fx::{fake, Act, Fx};
    let fk = fake(&g, ACCENTS[0], 900.0, 620.0);
    for kind in 1..9u8 {
        g.shot(1920, 840, 96.0, &format!("{dir}/9_efecto{kind}.bmp"), || {
            for (row, act) in [Act::Open, Act::Min, Act::Close].into_iter().enumerate() { for col in 0..6 {
                let f = Fx::new(&g, Default::default(), [0, 0, 1920, 1080], kind, act, fk.clone(), [560, 160, 1460, 780], (700, 1050), true, None, ACCENTS[0]).unwrap();
                let (x, y) = (col as f32 * 320.0, row as f32 * 280.0);
                g.scaled(x, y, 1.0 / 6.0, || { g.rect(r(0.0, 0.0, 1900.0, 1660.0), 0.0, Col::hex(0x2C3A52)); f.paint(&g, 0.08 + col as f32 * 0.165, ACCENTS[0]) });
            } }
        })?;
    }
    let _ = std::fs::remove_file(format!("{dir}/_.bmp"));
    Ok(())
}

/// Diagnóstico: ¿concede Windows la franja de la barra con la ventana puente delante?
#[cfg(debug_assertions)]
pub fn strip() { unsafe {
    use windows::core::w; use windows::Win32::Foundation::*; use windows::Win32::UI::WindowsAndMessaging::*; use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    let inst: HINSTANCE = GetModuleHandleW(None).unwrap().into();
    unsafe extern "system" fn p(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { unsafe { DefWindowProcW(w, m, a, b) } }
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: inst, lpszClassName: w!("RustydowsPrueba"), ..Default::default() });
    let area = || { let mut r = RECT::default(); let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); (r.top, r.bottom) };
    let wait = |ms: u64| { let t = std::time::Instant::now(); let mut m = MSG::default(); while t.elapsed().as_millis() < ms as u128 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(10)); } };
    let mon = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
    println!("al empezar: {:?}", area());
    for (name, bridge) in [("sin puente", false), ("con puente", true), ("otra vez sin puente", false)] {
        if bridge { crate::tray::bridge(inst, false) }
        let w = CreateWindowExW(WS_EX_TOOLWINDOW, w!("RustydowsPrueba"), None, WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None).unwrap();
        crate::taskbar::reserve(w, mon, 84, false, true); wait(700);
        println!("{name}: {:?}", area());
        crate::taskbar::release(w); let _ = DestroyWindow(w); if bridge { crate::tray::stop() }
        wait(300);
    }
    println!("al acabar: {:?}", area());
} }

/// Solo en desarrollo: escucha seis segundos lo que anuncian las apps en segundo plano, sin tocar nada suyo.
#[cfg(debug_assertions)]
pub fn tray_log() { unsafe {
    use windows::core::GUID;
    use windows::Win32::Foundation::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let Ok(m) = GetModuleHandleW(None) else { return };
    let rx = crate::bus::init(Default::default());
    crate::tray::bridge(m.into(), true);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(6) {
        crate::tray::raise();
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        while let Ok(m) = rx.try_recv() { if let crate::bus::Msg::Tray(o) = m {
            let mut pid = 0;
            GetWindowThreadProcessId(crate::shell::h(o.icon.hwnd), Some(&mut pid));
            let exe = crate::shell::pid_exe(pid);
            let id = NOTIFYICONIDENTIFIER { cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: crate::shell::h(o.icon.hwnd), uID: o.icon.uid, guidItem: if o.icon.guid != 0 { std::mem::transmute::<u128, GUID>(o.icon.guid) } else { GUID::zeroed() } };
            let at = Shell_NotifyIconGetRect(&id).map(|r| (r.left, r.top, r.right, r.bottom)).ok();
            // Pasar el ratón por encima, que no hace nada, dice si Windows deja que le lleguen los clics
            if o.msg == 0 && o.icon.cb != 0 { let r = SendNotifyMessageW(crate::shell::h(o.icon.hwnd), o.icon.cb, WPARAM(o.icon.uid as usize), LPARAM(WM_MOUSEMOVE as isize)); println!("      le llegan los clics: {} {:?}", exe.rsplit('\\').next().unwrap_or(""), r.map_err(|e| e.message())); }
            if !o.icon.shown() { println!("      no se enseña: {} {:?}", exe.rsplit('\\').next().unwrap_or(""), o.icon.tip) }
            println!("{:5} orden {} partes {:02x} | {} | h {:x} uid {:x} guid {:?} aviso {:x} version {} icono {} oculto {} sitio {:?} | {}", t0.elapsed().as_millis(), o.msg, o.flags, exe.rsplit('\\').next().unwrap_or(""), o.icon.hwnd, o.icon.uid, id.guidItem, o.icon.cb, o.icon.ver, o.px.is_some(), o.icon.hidden, at, o.icon.tip.lines().next().unwrap_or(""));
        } }
        std::thread::sleep(Duration::from_millis(15));
    }
    crate::tray::stop();
} }
