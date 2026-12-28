//! Lo que más se abre desde Rustydows, para que el buscador lo ponga antes. Se queda en `uso.json`.
use crate::frases::plain;
use crate::state::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cada apertura suma uno, y todo pierde la mitad cada diez días.
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Uso { veces: HashMap<String, (f32, i64)>, elegido: HashMap<String, String> }
const HALF: f32 = 10.0;
impl Uso {
    pub fn load() -> Uso { load("uso.json").unwrap_or_default() }
    pub fn score(&self, key: &str, day: i64) -> f32 { self.veces.get(key).map_or(0.0, |(n, d)| n * 0.5f32.powf((day - d).max(0) as f32 / HALF)) }
    /// Apunta que se ha abierto `key` y, si se buscó, con qué palabras.
    pub fn add(&mut self, key: &str, typed: &str, day: i64) {
        if key.is_empty() { return }
        let n = self.score(key, day) + 1.0;
        self.veces.insert(key.into(), (n, day));
        let q = plain(typed.trim());
        if !q.is_empty() && q.len() < 40 { self.elegido.insert(q, key.into()); }
        if self.veces.len() > 600 { let v = std::mem::take(&mut self.veces); self.veces = v.into_iter().filter(|(_, (n, d))| n * 0.5f32.powf((day - d).max(0) as f32 / HALF) > 0.3).collect() }
        if self.elegido.len() > 600 { let v = &self.veces; self.elegido.retain(|_, k| v.contains_key(k)) }
    }
    /// Puestos que gana en la lista de resultados. Lo último que se eligió con esas mismas palabras va delante.
    pub fn boost(&self, key: &str, q: &str, day: i64) -> i32 {
        let used = (5.0 * (1.0 + self.score(key, day)).ln()).min(14.0) as i32;
        used + if self.elegido.get(q).is_some_and(|k| k == key) { 30 } else { 0 }
    }
    pub fn save(&self) { save("uso.json", self) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sube_lo_que_se_abre() {
        let mut u = Uso::default();
        for _ in 0..8 { u.add("a", "", 100) }
        u.add("b", "Có", 100);
        assert!(u.boost("a", "x", 100) > u.boost("b", "x", 100) && u.boost("b", "x", 100) > 0 && u.boost("c", "x", 100) == 0);
        assert!(u.boost("b", "co", 100) > u.boost("a", "co", 100));
        assert!((u.score("a", 110) - 4.0).abs() < 0.01 && u.score("a", 90) == 8.0);
    }
}
