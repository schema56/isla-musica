use crate::gfx::{rgb, C};
use crate::util::dir_exe;

pub const SIEMPRE: usize = 0;
pub const TRANSP: usize = 1;
pub const VIDRIO: usize = 2;
pub const ACENTO: usize = 3;
pub const TAM: usize = 4;
pub const PORTADA: usize = 5;
pub const ECUALIZADOR: usize = 6;
pub const HOVER: usize = 7;
pub const HOVER_MS: usize = 8;
pub const CERRAR_MS: usize = 9;
pub const AVISAR: usize = 10;
pub const AVISO_DS: usize = 11;
pub const OCULTAR_FS: usize = 12;
pub const ATAJOS: usize = 13;
pub const K1: usize = 14;
pub const K2: usize = 15;
pub const K3: usize = 16;
pub const DBL_IZQ: usize = 17;
pub const DBL_DER: usize = 18;
pub const ARRASTRAR: usize = 19;
pub const ME_GUSTA: usize = 20;
pub const BTN_LISTA: usize = 21;
pub const PRECARGAR: usize = 22;
pub const SISTEMA: usize = 23;
pub const ANIM: usize = 24;
pub const EQ_FPS: usize = 25;
pub const INICIO: usize = 26;
pub const N: usize = 27;

pub struct Def {
    pub clave: &'static str,
    pub def: i32,
    pub min: i32,
    pub max: i32,
}
const fn d(clave: &'static str, def: i32, min: i32, max: i32) -> Def {
    Def {
        clave,
        def,
        min,
        max,
    }
}

pub const fn tecla(vk: i32) -> i32 {
    vk
}

pub const DEFS: [Def; N] = [
    d("siempre", 1, 0, 1),
    d("transp", 85, 50, 100),
    d("vidrio", -1, -1, 7),
    d("acento", -1, -1, 6),
    d("tam", 1, 0, 2),
    d("portada", 1, 0, 1),
    d("ecualizador", 1, 0, 1),
    d("hover", 1, 0, 1),
    d("hover_ms", 180, 0, 800),
    d("cerrar_ms", 450, 200, 2000),
    d("avisar", 1, 0, 1),
    d("aviso_ds", 32, 10, 80),
    d("ocultar_fs", 1, 0, 1),
    d("atajos", 1, 0, 1),
    d("k1", tecla(0x70), 0, i32::MAX),
    d("k2", tecla(0x71), 0, i32::MAX),
    d("k3", tecla(0x72), 0, i32::MAX),
    d("dbl_izq", 1, 0, 1),
    d("dbl_der", 1, 0, 1),
    d("arrastrar", 1, 0, 1),
    d("me_gusta", 1, 0, 1),
    d("btn_lista", 1, 0, 1),
    d("precargar", 1, 0, 1),
    d("sistema", 1, 0, 1),
    d("anim", 0, 0, 2),
    d("eq_fps", 1, 0, 2),
    d("", 1, 0, 1),
];

static mut V: [i32; N] = [0; N];
fn v() -> &'static mut [i32; N] {
    unsafe { &mut *std::ptr::addr_of_mut!(V) }
}

pub fn g(i: usize) -> i32 {
    v()[i]
}
pub fn b(i: usize) -> bool {
    v()[i] != 0
}
pub fn poner(i: usize, x: i32) {
    v()[i] = x.clamp(DEFS[i].min, DEFS[i].max);
}
pub fn defecto() {
    for i in 0..N {
        v()[i] = DEFS[i].def;
    }
}

pub fn ruta() -> std::path::PathBuf {
    dir_exe().join("isla.cfg")
}

pub fn cargar() -> f32 {
    defecto();
    let txt = std::fs::read_to_string(ruta()).unwrap_or_default();
    let mut x = 0.0;
    for l in txt.lines() {
        let Some((k, val)) = l.trim().split_once('=') else {
            continue;
        };
        let (k, val) = (k.trim(), val.trim());
        if k == "x" {
            x = val.parse::<f32>().unwrap_or(0.0);
            continue;
        }
        if let Some(i) = DEFS
            .iter()
            .position(|d| !d.clave.is_empty() && d.clave == k)
        {
            if let Ok(n) = val.parse::<i32>() {
                poner(i, n);
            }
        }
    }
    x
}

pub fn guardar(x: f32) {
    let mut s = String::new();
    for i in 0..N {
        if DEFS[i].clave.is_empty() {
            continue;
        }
        s.push_str(&format!("{}={}\n", DEFS[i].clave, g(i)));
        if i == SIEMPRE {
            s.push_str(&format!("x={}\n", x.round() as i32));
        }
    }
    let _ = std::fs::write(ruta(), s);
}

pub fn mods(code: i32) -> u32 {
    ((code >> 16) & 0xF) as u32
}
pub fn vk(code: i32) -> u32 {
    (code & 0xFFFF) as u32
}

pub fn nombre_tecla(code: i32) -> String {
    if code == 0 {
        return "Ninguna".into();
    }
    let m = mods(code);
    let mut s = String::new();
    if m & 2 != 0 {
        s.push_str("Ctrl+");
    }
    if m & 1 != 0 {
        s.push_str("Alt+");
    }
    if m & 4 != 0 {
        s.push_str("Mayús+");
    }
    if m & 8 != 0 {
        s.push_str("Win+");
    }
    let k = vk(code);
    let n: String = match k {
        0x70..=0x87 => format!("F{}", k - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => ((k as u8) as char).to_string(),
        0x20 => "Espacio".into(),
        0x2D => "Insert".into(),
        0x2E => "Supr".into(),
        0x24 => "Inicio".into(),
        0x23 => "Fin".into(),
        0x21 => "RePág".into(),
        0x22 => "AvPág".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x0D => "Enter".into(),
        0x09 => "Tab".into(),
        0x13 => "Pausa".into(),
        0x90 => "BloqNum".into(),
        0x91 => "BloqDesp".into(),
        0x60..=0x69 => format!("Num{}", k - 0x60),
        _ => crate::opciones::nombre_vk(k),
    };
    s.push_str(&n);
    s
}

pub const VIDRIOS: [(&str, C); 8] = [
    ("Grafito", rgb(40, 42, 48)),
    ("Azul noche", rgb(16, 26, 62)),
    ("Morado", rgb(46, 24, 72)),
    ("Vino", rgb(66, 18, 34)),
    ("Verde bosque", rgb(18, 50, 34)),
    ("Petróleo", rgb(12, 54, 64)),
    ("Café", rgb(54, 38, 26)),
    ("Negro puro", rgb(0, 0, 0)),
];
pub const ACENTOS: [(&str, C); 7] = [
    ("Spotify", rgb(30, 215, 96)),
    ("Azul", rgb(66, 158, 255)),
    ("Morado", rgb(168, 116, 255)),
    ("Rosa", rgb(255, 108, 182)),
    ("Naranja", rgb(255, 152, 56)),
    ("Rojo", rgb(255, 88, 88)),
    ("Blanco", rgb(240, 240, 244)),
];
pub fn acento_fijo() -> Option<C> {
    let i = g(ACENTO);
    if i >= 0 {
        ACENTOS.get(i as usize).map(|a| a.1)
    } else {
        None
    }
}
pub fn vidrio_fijo() -> Option<C> {
    let i = g(VIDRIO);
    if i >= 0 {
        VIDRIOS.get(i as usize).map(|a| a.1)
    } else {
        None
    }
}

pub fn vel() -> f32 {
    match g(ANIM) {
        0 => 1.0,
        1 => 0.5,
        _ => 0.001,
    }
}
pub fn eq_ms() -> u128 {
    match g(EQ_FPS) {
        0 => 100,
        2 => 42,
        _ => 66,
    }
}
