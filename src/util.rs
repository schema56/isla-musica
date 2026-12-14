#![allow(dead_code)]
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::media::{InfoCancion, Post};

pub const WM_COLA: u32 = WM_APP + 1;
pub static HWND_MAIN: AtomicIsize = AtomicIsize::new(0);

pub enum Evento {
    MediaListo,
    MediaLeida {
        info: Option<InfoCancion>,
        post: Post,
    },
    Props,
    Estado,
    Sesion,
    BotonHecho,
    SpCambio,
    Aviso(Option<String>),
    Reprodujo(Option<String>),
    ListaCargada,
    Conectado(Option<String>),
}

static COLA: Mutex<Vec<Evento>> = Mutex::new(Vec::new());
static PEND_SP: AtomicBool = AtomicBool::new(false);

pub fn publicar(e: Evento) {
    if let Evento::SpCambio = e {
        if PEND_SP.swap(true, Ordering::SeqCst) {
            return;
        }
    }
    COLA.lock().unwrap().push(e);
    let h = HWND_MAIN.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_COLA, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn drenar() -> Vec<Evento> {
    PEND_SP.store(false, Ordering::SeqCst);
    std::mem::take(&mut *COLA.lock().unwrap())
}

pub fn ahora_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn log(msg: &str) {
    let t = unsafe { GetLocalTime() };
    let linea = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02} {}\r\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, msg
    );
    let ruta = std::env::temp_dir().join("isla_musica.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta)
    {
        let _ = f.write_all(linea.as_bytes());
    }
}

pub const MULTIMEDIA: [u8; 3] = [0xB1, 0xB3, 0xB0];
pub fn simular_tecla(i: usize) {
    unsafe {
        keybd_event(MULTIMEDIA[i], 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(MULTIMEDIA[i], 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
}

pub fn dir_exe() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
}

pub const DIAS: [&str; 7] = [
    "domingo",
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
];
pub const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

pub fn decimal(v: f64, dec: usize) -> String {
    format!("{:.*}", dec, v).replace('.', ",")
}

pub fn aleatorio(n: usize) -> Vec<u8> {
    use windows::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    let mut b = vec![0u8; n];
    unsafe {
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b
}
