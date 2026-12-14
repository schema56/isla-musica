use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::{escala, w};
use crate::st;

pub const T_ESPERA: usize = 7;
const ESPERA_MS: u32 = 250;
const UMBRAL: i32 = 5;

#[derive(Clone, Copy, PartialEq)]
enum Fase {
    Libre,
    Pendiente,
    Arrastra,
}

#[derive(PartialEq)]
pub enum Suelta {
    Nada,
    Clic,
    Fin,
}

type Clic = Option<(u64, i32, i32)>;

struct Arr {
    fase: Fase,
    hwnd: HWND,
    inicio: POINT,
    off0: i32,
    ult_izq: Clic,
    ult_der: Clic,
    reg: bool,
    reg_px0: i32,
    reg_inst: Option<std::time::Instant>,
}

static mut A: Arr = Arr {
    fase: Fase::Libre,
    hwnd: HWND(std::ptr::null_mut()),
    inicio: POINT { x: 0, y: 0 },
    off0: 0,
    ult_izq: None,
    ult_der: None,
    reg: false,
    reg_px0: 0,
    reg_inst: None,
};
fn a() -> &'static mut Arr {
    unsafe { &mut *std::ptr::addr_of_mut!(A) }
}

fn limite_px() -> i32 {
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    ((sw - (crate::panel::ANCHO * escala()) as i32) / 2).max(0)
}
pub fn off_px() -> i32 {
    let l = limite_px();
    ((st().off * escala()).round() as i32).clamp(-l, l)
}
fn poner_off_px(px: i32) {
    let l = limite_px();
    st().off = px.clamp(-l, l) as f32 / escala();
}

fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

pub fn activo() -> bool {
    a().fase != Fase::Libre
}

fn es_doble(ult: &mut Clic, p: POINT) -> bool {
    let ahora = unsafe { GetTickCount64() };
    let (tmax, cx, cy) = unsafe {
        (
            GetDoubleClickTime() as u64,
            GetSystemMetrics(SM_CXDOUBLECLK) / 2,
            GetSystemMetrics(SM_CYDOUBLECLK) / 2,
        )
    };
    if let Some((t, x, y)) = *ult {
        if ahora.saturating_sub(t) <= tmax && (p.x - x).abs() <= cx && (p.y - y).abs() <= cy {
            *ult = None;
            return true;
        }
    }
    *ult = Some((ahora, p.x, p.y));
    false
}

pub fn olvidar_izq() {
    a().ult_izq = None;
}
pub fn olvidar_der() {
    a().ult_der = None;
}

pub fn bajar_izq(h: HWND, puede_arrastrar: bool) {
    let ar = a();
    let p = cursor();
    if es_doble(&mut ar.ult_izq, p) {
        if crate::cfg::b(crate::cfg::DBL_IZQ) {
            abrir_spotify();
        }
        return;
    }
    if !puede_arrastrar || !crate::cfg::b(crate::cfg::ARRASTRAR) || ar.fase != Fase::Libre {
        return;
    }
    unsafe {
        detener_regreso();
        ar.fase = Fase::Pendiente;
        ar.hwnd = h;
        ar.inicio = p;
        ar.off0 = off_px();
        SetCapture(h);
        SetTimer(Some(st().hwnd), T_ESPERA, ESPERA_MS, None);
    }
}

fn empezar() {
    let ar = a();
    ar.fase = Fase::Arrastra;
    ar.ult_izq = None;
    unsafe {
        let _ = KillTimer(Some(st().hwnd), T_ESPERA);
    }
    st().pan.modo_hover = true;
}

pub fn tick_espera() {
    unsafe {
        let _ = KillTimer(Some(st().hwnd), T_ESPERA);
    }
    if a().fase == Fase::Pendiente {
        empezar();
    }
}

pub fn mover(h: HWND) -> bool {
    let ar = a();
    if ar.fase == Fase::Libre || ar.hwnd != h {
        return false;
    }
    let p = cursor();
    if ar.fase == Fase::Pendiente {
        if (p.x - ar.inicio.x).abs() > UMBRAL || (p.y - ar.inicio.y).abs() > UMBRAL {
            empezar();
        } else {
            return true;
        }
    }
    poner_off_px(ar.off0 + (p.x - ar.inicio.x));
    crate::reposicionar();
    true
}

pub fn soltar() -> Suelta {
    let ar = a();
    let f = ar.fase;
    if f == Fase::Libre {
        return Suelta::Nada;
    }
    ar.fase = Fase::Libre;
    unsafe {
        let _ = KillTimer(Some(st().hwnd), T_ESPERA);
        let _ = ReleaseCapture();
    }
    if f == Fase::Arrastra {
        crate::guardar_cfg();
        Suelta::Fin
    } else {
        Suelta::Clic
    }
}

pub fn perdio_captura() {
    let ar = a();
    match ar.fase {
        Fase::Libre => {}
        f => {
            ar.fase = Fase::Libre;
            unsafe {
                let _ = KillTimer(Some(st().hwnd), T_ESPERA);
            }
            if f == Fase::Arrastra {
                crate::guardar_cfg();
            }
        }
    }
}

pub fn bajar_der() {
    let ar = a();
    let p = cursor();
    if es_doble(&mut ar.ult_der, p) && crate::cfg::b(crate::cfg::DBL_DER) {
        volver_centro();
    }
}

pub fn volver_centro() {
    if st().off == 0.0 {
        return;
    }
    let ar = a();
    ar.reg = true;
    ar.reg_px0 = off_px();
    ar.reg_inst = Some(std::time::Instant::now());
    crate::ritmo::pedir(crate::ritmo::REGRESO);
}

fn detener_regreso() {
    a().reg = false;
    crate::ritmo::soltar(crate::ritmo::REGRESO);
}

pub fn cuadro() {
    let ar = a();
    if !ar.reg {
        crate::ritmo::soltar(crate::ritmo::REGRESO);
        return;
    }
    if ar.fase != Fase::Libre {
        detener_regreso();
        return;
    }
    let u = (ar.reg_inst.map_or(1.0, |t| t.elapsed().as_secs_f32()) / (0.18 * crate::cfg::vel()))
        .min(1.0);
    let nuevo = if u >= 1.0 {
        0
    } else {
        (ar.reg_px0 as f32 * (1.0 - (1.0 - (1.0 - u).powi(3)))).round() as i32
    };
    poner_off_px(nuevo);
    if nuevo == 0 {
        st().off = 0.0;
        detener_regreso();
        crate::guardar_cfg();
    }
    crate::reposicionar();
}

fn abrir_spotify() {
    unsafe {
        let op = w("open");
        let uri = w("spotify:");
        let r = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(uri.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if r.0 as isize > 32 {
            return;
        }
        if let Ok(ad) = std::env::var("APPDATA") {
            let exe = std::path::Path::new(&ad)
                .join("Spotify")
                .join("Spotify.exe");
            if exe.exists() {
                let f = w(&exe.to_string_lossy());
                ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(f.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
    }
}
