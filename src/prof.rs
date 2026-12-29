//! Medidor de desarrollo: tiempo de procesador del hilo por tramos (RUSTY_GASTO=1). En la versión final no hace nada.
#[cfg(debug_assertions)]
mod on {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::time::Instant;
    use windows::Win32::System::Threading::GetCurrentThread;
    #[link(name = "kernel32")] unsafe extern "system" { fn QueryThreadCycleTime(h: windows::Win32::Foundation::HANDLE, c: *mut u64) -> i32; }
    fn cyc() -> u64 { let mut c = 0; unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c); } c }
    struct St { by: BTreeMap<&'static str, (u64, u32)>, t: Instant, tsc: u64, all: u64 }
    thread_local!(static S: RefCell<Option<St>> = const { RefCell::new(None) });
    pub struct Span(&'static str, u64);
    pub fn span(n: &'static str) -> Span { crate::latido::step(n); Span(n, cyc()) }
    impl Drop for Span { fn drop(&mut self) {
        let d = cyc() - self.1;
        S.with(|s| {
            let mut s = s.borrow_mut();
            let tsc = unsafe { core::arch::x86_64::_rdtsc() };
            let st = s.get_or_insert_with(|| St { by: BTreeMap::new(), t: Instant::now(), tsc, all: cyc() });
            let e = st.by.entry(self.0).or_default(); e.0 += d; e.1 += 1;
            let secs = st.t.elapsed().as_secs_f64();
            if secs > 4.0 {
                if std::env::var("RUSTY_GASTO").is_ok() {
                    let full = (tsc - st.tsc) as f64;
                    let row: Vec<String> = st.by.iter().map(|(n, (c, k))| format!("{n} {:.1}% ({:.0}/s, {:.2} ms)", *c as f64 / full * 100.0, *k as f64 / secs, *c as f64 / full * secs * 1000.0 / *k as f64)).collect();
                    eprintln!("hilo {:.1}% | {}", (cyc() - st.all) as f64 / full * 100.0, row.join(" | "));
                }
                *s = None;
            }
        });
    } }
}
#[cfg(debug_assertions)] pub use on::span;
#[cfg(not(debug_assertions))] pub struct Span;
#[cfg(not(debug_assertions))] #[inline(always)] pub fn span(n: &'static str) -> Span { crate::latido::step(n); Span }
