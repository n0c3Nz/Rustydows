//! Mensajes de los hilos de trabajo hacia la interfaz.
use crate::state::*;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_BUS: u32 = WM_APP + 1;
pub type Px = (u32, u32, Vec<u8>);
pub enum Msg {
    Media(Option<Media>), Art(Option<Px>), Sys(Sys), Notifs(Vec<Notif>), Vol(f32, bool, bool), Icon(String, Option<Px>), Apps(Vec<Entry>), Files(Vec<Entry>),
    Tray(crate::tray::Op), WinKey, Hot(char), Busy(Option<String>), Laid(Vec<(String, usize)>),
    /// Ventanas de unas apps que se han pedido, cómo ponerlas, en qué pantalla se estaba y las que no han abierto.
    Ready(Vec<isize>, crate::habla::Como, usize, Vec<String>),
    /// Hablar: tecla pulsada o soltada, y lo que va entendiendo. Llamada: lo que se oye y lo que cuenta Discord.
    Talk(bool), Voz(crate::voz::Ev), Eco(Option<crate::llamada::Eco>), Discord(crate::discord::Ev), /** Ya se ha terminado de escribir en Discord, bien o mal. */ Typed(bool),
    /// Claude: lo que pide o contesta, y la tecla de parar.
    Ia(crate::ia::Ev), IaStop, /** Lo que ha puesto Spotify, o por qué no. */ Spoti(Result<String, String>),
    /// Un encargo da un paso o acaba.
    Encargo(u32, crate::encargos::Ev),
    /// La prueba de Ollama: cuál era, cómo ha ido y si el modelo no deja apagar el pensar.
    Ollama(u32, crate::ollama::Prueba, bool),
    /// Preparar la IA: cómo está un paso.
    Prep(crate::prepara::Paso, crate::prepara::Est),
    /// Rutinas: las listas de Spotify, y lo que se ha averiguado de una recién aprendida (páginas de sus navegadores y lista que sonaba).
    Listas(Vec<(String, String)>), Learn(String, Vec<(usize, String)>, Option<(String, String)>),
    /// Volumen: tecla (subir, bajar o silencio) y el propio de Spotify (y si hay que enseñarlo).
    VolKey(i8), MusVol(f32, bool), /** Windows va a sacar un aviso suyo. */ Banner,
    /// Portapapeles: lo guardado, algo recién copiado, y algo del historial ya puesto (bien o mal, y si hay que pegarlo).
    Clips(Vec<crate::porta::Clip>), Clip(Box<crate::porta::Clip>), ClipOut(bool, bool),
    Windows, Foreground(isize),
    /// Una ventana empieza o termina de moverse; atajos de plantilla y de dirección.
    Move(isize, bool), /** Alt + Tab: 1 y -1 pasan de ventana, 0 va a la elegida, 2 lo deja, y 3 y 4 son las flechas derecha e izquierda. */ Tab(i8), Snap(u8), Dir(crate::zones::Dir), Grow(bool),
    /// Efectos: imagen nueva de la ventana activa, ventana que aparece, que se minimiza o vuelve, y que desaparece.
    Shot, Cam(u32, Option<crate::fx::Cam>), Shown(isize), Iconic(isize, bool), Gone(isize),
    /// Fondos: una escena compilada, y el usuario ha puesto una imagen suya.
    Shader(usize, Vec<u8>), OwnImage,
    /// Buscador: archivos para una petición, y el índice ha crecido.
    Found(u32, Vec<Entry>), Indexed,
    /// La ventana del centro ha dejado de tener el teclado.
    MidOut,
    /// GoXLR: orden a la que responde, estado, y si la última orden salió bien.
    Gx(u32, Option<crate::goxlr::Gx>, Option<bool>),
    /// Versión nueva: lo que hay (y si se ha pedido), cuánto lleva la descarga y dónde ha quedado el instalador.
    Rel(Result<Option<crate::actualiza::Rel>, String>, bool), Down(f32), Got(Result<std::path::PathBuf, String>),
}
static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();
static MAIN: AtomicIsize = AtomicIsize::new(0);
pub fn init(hwnd: HWND) -> Receiver<Msg> { let (t, r) = channel(); let _ = TX.set(Mutex::new(t)); MAIN.store(hwnd.0 as isize, Ordering::SeqCst); r }
pub fn post(m: Msg) {
    if let Some(t) = TX.get() { if let Ok(t) = t.lock() { let _ = t.send(m); } }
    unsafe { let _ = PostMessageW(Some(HWND(MAIN.load(Ordering::SeqCst) as _)), WM_BUS, WPARAM(0), LPARAM(0)); }
}
/// COM en el hilo que llama.
pub fn com() { use windows::Win32::System::Com::*; unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
/// Hilo con COM iniciado.
pub fn com_thread(name: &str, sta: bool, f: impl FnOnce() + Send + 'static) {
    use windows::Win32::System::Com::*;
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || unsafe { let _ = CoInitializeEx(None, if sta { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED }); f() });
}
