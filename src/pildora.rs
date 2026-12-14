use std::ptr::null;
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::cfg;
use crate::gfx::*;
use crate::st;

pub const ANCHO: f32 = 250.0;
pub const ALTO: f32 = 32.0;
pub const SOMBRA: f32 = 12.0;
pub const OREJA: f32 = 9.0;

const T_ANIM: usize = 1;
const T_HOVER: usize = 2;

pub struct Pildora {
    pub hwnd: HWND,
    pub visible: bool,
    lienzo: Option<Lienzo>,
    alpha: i32,
    alpha_f: f32,
    ult: Option<Instant>,
    ult_dib: Option<Instant>,
    objetivo: i32,
    tick: f32,
    caida: f32,
    timer_ms: u32,
    seguimiento: bool,
}

impl Pildora {
    pub fn nuevo() -> Pildora {
        Pildora {
            hwnd: HWND::default(),
            visible: false,
            lienzo: None,
            alpha: 0,
            alpha_f: 0.0,
            ult: None,
            ult_dib: None,
            objetivo: 0,
            tick: 0.0,
            caida: 0.0,
            timer_ms: 0,
            seguimiento: false,
        }
    }
}

pub fn rect_pildora() -> (i32, i32, i32, i32) {
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let s = escala();
    let w = (ANCHO * s) as i32;
    let h = (ALTO * s) as i32;
    ((sw - w) / 2 + crate::arrastre::off_px(), 0, w, h)
}

pub fn crear() {
    unsafe {
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let nombre = w("IslaPildora");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_ventana),
            hInstance: hi.into(),
            lpszClassName: PCWSTR(nombre.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            PCWSTR(nombre.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hi.into()),
            None,
        )
        .unwrap();
        st().pil.hwnd = h;
    }
}

fn pil() -> &'static mut Pildora {
    &mut st().pil
}

fn fijar_timer(ms: u32) {
    let p = pil();
    if p.timer_ms != ms {
        p.timer_ms = ms;
        unsafe {
            SetTimer(Some(p.hwnd), T_ANIM, ms, None);
        }
    }
}
fn parar_timer() {
    let p = pil();
    if p.timer_ms != 0 {
        p.timer_ms = 0;
        unsafe {
            let _ = KillTimer(Some(p.hwnd), T_ANIM);
        }
    }
}

pub fn poner(ver: bool) {
    let p = pil();
    let nuevo = if ver { 255 } else { 0 };
    if nuevo == 0 && !p.visible {
        p.objetivo = 0;
        return;
    }
    if nuevo > 0 && !p.visible {
        p.alpha = 0;
        p.alpha_f = 0.0;
        p.caida = -(ALTO + 6.0);
    }
    p.objetivo = nuevo;
    if nuevo > 0 {
        dibujar();
        if !p.visible {
            unsafe {
                let _ = ShowWindow(p.hwnd, SW_SHOWNOACTIVATE);
            }
            p.visible = true;
        }
        unsafe {
            let _ = SetWindowPos(
                p.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        aplicar();
    }
    arrancar();
}

fn arrancar() {
    let p = pil();
    p.ult = Some(Instant::now());
    parar_timer();
    crate::ritmo::pedir(crate::ritmo::PILDORA);
}

pub fn cuadro() {
    if pil().visible && p_activo() {
        animar();
    } else {
        crate::ritmo::soltar(crate::ritmo::PILDORA);
    }
}
fn p_activo() -> bool {
    pil().timer_ms == 0
}

fn animar() {
    let p = pil();
    let ahora = Instant::now();
    let dt = p
        .ult
        .map_or(0.033, |u| ahora.duration_since(u).as_secs_f32())
        .min(0.1)
        / cfg::vel();
    p.ult = Some(ahora);
    let obj = p.objetivo as f32;
    if p.alpha_f < obj {
        p.alpha_f = obj.min(p.alpha_f + 1275.0 * dt);
    }
    if p.objetivo > 0 {
        p.caida *= (-14.5 * dt).exp();
    } else if p.alpha_f > obj {
        p.alpha_f = obj.max(p.alpha_f - 1700.0 * dt);
        p.caida -= 121.0 * dt;
    }
    p.alpha = p.alpha_f.round() as i32;
    if p.alpha == 0 && p.objetivo == 0 {
        parar_timer();
        crate::ritmo::soltar(crate::ritmo::PILDORA);
        unsafe {
            let _ = ShowWindow(p.hwnd, SW_HIDE);
        }
        p.visible = false;
        p.caida = 0.0;
        p.lienzo = None;
        return;
    }
    let sonando = cfg::b(cfg::ECUALIZADOR) && st().actual.as_ref().map_or(false, |c| c.sonando);
    let animando = p.alpha != p.objetivo || p.caida.abs() > 0.3;
    if sonando {
        p.tick += dt * 1000.0 / 40.0;
    }

    let mut dibujado = false;
    if sonando
        && p.ult_dib.map_or(true, |u| {
            ahora.duration_since(u).as_millis() >= cfg::eq_ms().saturating_sub(6)
        })
    {
        dibujar();
        p.ult_dib = Some(ahora);
        dibujado = true;
    }
    if animando || dibujado {
        aplicar();
    }
    if animando {
        if p.timer_ms != 0 {
            arrancar();
        }
    } else {
        crate::ritmo::soltar(crate::ritmo::PILDORA);
        if sonando {
            fijar_timer(cfg::eq_ms() as u32);
        } else {
            parar_timer();
        }
    }
}

pub fn reposicionar() {
    if pil().visible {
        aplicar();
    }
}

pub fn redibujar() {
    let p = pil();
    if !p.visible {
        return;
    }
    dibujar();
    aplicar();
    if p.objetivo > 0 {
        arrancar();
    }
}

fn aplicar() {
    let p = pil();
    let l = match &p.lienzo {
        Some(l) => l,
        None => return,
    };
    unsafe {
        let (cx, cy, _, _) = rect_pildora();
        let sombra = (SOMBRA * escala()) as i32;

        let sombra_y = (SOMBRA * escala()).ceil() as i32 + 1;
        let pos = POINT {
            x: cx - sombra,
            y: cy - sombra_y + (p.caida * escala()) as i32,
        };
        let origen = POINT { x: 0, y: 0 };
        let tam = SIZE { cx: l.w, cy: l.h };
        let mezcla = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: p.alpha as u8,
            AlphaFormat: 1,
        };
        let _ = UpdateLayeredWindow(
            p.hwnd,
            None,
            Some(&pos),
            Some(&tam),
            Some(l.dc),
            Some(&origen),
            COLORREF(0),
            Some(&mezcla),
            ULW_ALPHA,
        );
    }
}

fn dibujar() {
    let p = pil();
    let s = escala();
    let lw = ((ANCHO + SOMBRA * 2.0) * s).ceil() as i32;
    let lh = ((ALTO + SOMBRA * 2.0) * s).ceil() as i32;
    if p.lienzo.as_ref().map_or(true, |l| l.w != lw || l.h != lh) {
        p.lienzo = Lienzo::nuevo(lw, lh);
    }
    let l = match &p.lienzo {
        Some(l) => l,
        None => return,
    };
    l.limpiar();
    l.preparar(true, 0.0, 0.0);
    let g = l.g;

    let caja = r(SOMBRA, SOMBRA, ANCHO, ALTO);
    let mut i = SOMBRA as i32;
    while i > 0 {
        let rr = caja.infla(i as f32).mueve(0.0, 2.0);
        rellenar(g, rr, ALTO / 2.0 + i as f32, argb(7, 0, 0, 0));
        i -= 2;
    }

    let m = muesca(caja, OREJA);
    rellenar_trazado(g, &m, argb(246, 10, 10, 12));
    borde(g, &m, argb(30, 255, 255, 255), 1.0);
    drop(m);

    let actual = &st().actual;
    let c = match actual {
        Some(c) => c,
        None => return,
    };
    let portada = c.portada.as_deref();
    let vivo = vivo(acento_de(portada));
    let lado = ALTO - 10.0;
    let rc = r(caja.x + 6.0, caja.y + 4.0, lado, lado);
    let con_portada = cfg::b(cfg::PORTADA);
    if con_portada {
        self::portada(g, portada, rc, lado / 2.0);
    }

    let ex = caja.der() - 30.0;
    let ey = caja.y + ALTO / 2.0;
    let con_eq = cfg::b(cfg::ECUALIZADOR);
    if !con_eq {
    } else if c.sonando {
        for i in 0..4 {
            let t = p.tick as f64;
            let alto = 4.0
                + 10.0
                    * ((t * 0.23 + i as f64 * 1.7).sin() * (t * 0.07 + i as f64).cos()).abs()
                        as f32;
            let barra = r(ex + i as f32 * 5.0, ey - alto / 2.0, 2.6, alto);
            rellenar(g, barra, 1.3, vivo);
        }
    } else {
        glifo(
            g,
            G_PAUSA,
            r(ex - 2.0, caja.y, 22.0, ALTO),
            11.0,
            argb(150, 255, 255, 255),
        );
    }

    let tx = if con_portada {
        rc.der() + 9.0
    } else {
        caja.x + 16.0
    };
    let ancho = (if con_eq { ex - 8.0 } else { caja.der() - 16.0 }) - tx;
    texto(
        g,
        &c.titulo,
        fuente("Segoe UI Semibold", 12.5),
        BLANCO,
        r(tx, caja.y + 6.5, ancho, 18.0),
        false,
        false,
    );
}

fn disparar() {
    let p = pil();
    if p.visible && p.objetivo > 0 {
        crate::expandir(true, 0);
    }
}

unsafe extern "system" fn proc_ventana(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => {
            if wp.0 == T_ANIM {
                animar();
            } else if wp.0 == T_HOVER {
                let _ = KillTimer(Some(h), T_HOVER);
                disparar();
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if crate::arrastre::mover(h) {
                return LRESULT(0);
            }
            let p = pil();
            if !p.seguimiento {
                p.seguimiento = true;
                let mut te = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut te);
                if cfg::b(cfg::HOVER) {
                    SetTimer(Some(h), T_HOVER, cfg::g(cfg::HOVER_MS).max(1) as u32, None);
                }
            }
            LRESULT(0)
        }
        0x02A3 => {
            pil().seguimiento = false;
            let _ = KillTimer(Some(h), T_HOVER);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = KillTimer(Some(h), T_HOVER);
            crate::arrastre::bajar_izq(h, true);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if crate::arrastre::soltar() == crate::arrastre::Suelta::Clic {
                disparar();
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            crate::arrastre::bajar_der();
            LRESULT(0)
        }
        WM_RBUTTONUP => LRESULT(0),
        WM_CAPTURECHANGED => {
            crate::arrastre::perdio_captura();
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(3),
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[allow(dead_code)]
fn _n() {
    let _ = null::<u8>();
}
