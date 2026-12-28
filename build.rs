// Mete en el .exe el manifiesto, el icono y los datos de versión, sin herramientas ni dependencias extra.
use std::{env, fs, path::Path};

fn main() {
    for f in ["build.rs", "assets/rustydows.manifest", "assets/rustydows.ico"] { println!("cargo:rerun-if-changed={f}") }
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    // Sin declarar que es para Windows 10/11, el sistema no deja colgar el fondo animado tras los iconos.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\assets\\rustydows.manifest");
    let res = Path::new(&env::var("OUT_DIR").unwrap()).join("rustydows.res");
    fs::write(&res, resources(&fs::read("assets/rustydows.ico").unwrap())).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

/// Un recurso del formato .res: cabecera de 32 bytes con tipo e identificador numéricos, y los datos alineados a 4.
fn entry(out: &mut Vec<u8>, kind: u16, id: u16, lang: u16, data: &[u8]) {
    for v in [data.len() as u32, 32] { out.extend(v.to_le_bytes()) }
    for v in [0xFFFF, kind, 0xFFFF, id] { out.extend(v.to_le_bytes()) }
    out.extend(0u32.to_le_bytes());
    for v in [0x1030, lang] { out.extend(v.to_le_bytes()) }
    out.extend([0; 8]);
    out.extend(data);
    while out.len() % 4 != 0 { out.push(0) }
}
fn resources(ico: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    // Todo .res empieza con un recurso vacío
    entry(&mut out, 0, 0, 0, &[]);
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = ico[..6].to_vec();
    for k in 0..n {
        let e = &ico[6 + k * 16..22 + k * 16];
        let at = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        entry(&mut out, 3, k as u16 + 1, 0, &ico[at(12)..at(12) + at(8)]);
        group.extend(&e[..12]);
        group.extend((k as u16 + 1).to_le_bytes());
    }
    entry(&mut out, 14, 1, 0, &group);
    entry(&mut out, 16, 1, 0x0C0A, &version());
    out
}
/// Un nodo de VERSIONINFO: tamaño, tamaño del valor, tipo, clave, valor e hijos, todo alineado a 4.
fn node(key: &str, value: &[u8], text: bool, kids: &[Vec<u8>]) -> Vec<u8> {
    let pad = |v: &mut Vec<u8>| while v.len() % 4 != 0 { v.push(0) };
    let mut v = vec![0, 0];
    v.extend(((if text { value.len() / 2 } else { value.len() }) as u16).to_le_bytes());
    v.extend((text as u16).to_le_bytes());
    v.extend(wide(key));
    pad(&mut v);
    v.extend(value);
    for k in kids { pad(&mut v); v.extend(k) }
    let n = v.len() as u16;
    v[..2].copy_from_slice(&n.to_le_bytes());
    v
}
fn wide(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
fn version() -> Vec<u8> {
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let p: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let (hi, lo) = (p[0] << 16 | p[1], p[2] << 16);
    let fixed: Vec<u8> = [0xFEEF04BD, 0x10000, hi, lo, hi, lo, 0x3F, 0, 0x40004, 1, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    let texts = [("CompanyName", "n0c3Nz"), ("FileDescription", "Rustydows"), ("FileVersion", &v), ("InternalName", "rustydows"), ("LegalCopyright", "© 2026 n0c3Nz. Licencia MIT"), ("OriginalFilename", "rustydows.exe"), ("ProductName", "Rustydows"), ("ProductVersion", &v)];
    let table = node("0C0A04B0", &[], true, &texts.map(|(k, t)| node(k, &wide(t), true, &[])));
    let var = node("Translation", &[0x0A, 0x0C, 0xB0, 0x04], false, &[]);
    node("VS_VERSION_INFO", &fixed, false, &[node("StringFileInfo", &[], true, &[table]), node("VarFileInfo", &[], true, &[var])])
}
