use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::GpGraphics;
use windows::Win32::System::SystemInformation::{
    GetLocalTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::audio;
use crate::cfg;
use crate::gfx::*;
use crate::pildora::rect_pildora;
use crate::spotify;
use crate::st;
use crate::util::{ahora_secs, decimal, DIAS, MESES};

pub const ANCHO: f32 = 540.0;
pub const ALTO: f32 = 196.0;
pub const ARRIBA: f32 = 10.0;
pub const EXTRA: f32 = 268.0;
pub const FILA: f32 = 46.0;

const T_VIVO: usize = 12;
const DUR_ABRIR: f32 = 0.26;
const DUR_CERRAR: f32 = 0.20;
const DUR_LISTA: f32 = 0.22;

pub static LISTA_ABIERTA: AtomicBool = AtomicBool::new(false);

type FnWca = unsafe extern "system" fn(HWND, *mut WcaData) -> i32;
fn wca() -> Option<FnWca> {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    unsafe {
        let m = GetModuleHandleW(windows::core::w!("user32.dll")).ok()?;
        let f = GetProcAddress(m, windows::core::s!("SetWindowCompositionAttribute"))?;
        Some(std::mem::transmute::<_, FnWca>(f))
    }
}
#[repr(C)]
struct Accent {
    estado: i32,
    flags: i32,
    color: i32,
    anim: i32,
}
#[repr(C)]
struct WcaData {
    attr: i32,
    data: *mut c_void,
    size: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Z {
    Nada,
    Opciones,
    Tab(usize),
    Fila(usize),
    Corazon,
    Lista,
    Ant,
    Play,
    Sig,
    Barra,
    VolIcono,
    Vol,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct IR {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub struct Panel {
    pub hwnd: HWND,
    pub visible: bool,
    pub abierto: bool,
    pub cerrando: bool,
    pub modo_hover: bool,
    pestana: usize,
    hover: Z,
    arrastra_barra: bool,
    arrastra_vol: bool,
    frac_arrastre: f32,
    volumen: f32,
    mudo: bool,
    fuera_ms: i32,
    tinte: Option<(C, u8)>,
    aviso: String,
    aviso_hasta: f64,
    lista: bool,
    k_lista: f32,
    scroll: f32,
    origen: IR,
    destino: IR,
    t: f32,
    a_t0: f32,
    a_dir: f32,
    a_inst: Option<Instant>,
    l_k0: f32,
    l_meta: f32,
    l_inst: Option<Instant>,
    puesto: Option<IR>,
    al_cerrar: bool,
    anim_on: bool,
    vivo_on: bool,
    alto_on: bool,
    seguimiento: bool,
    cont_anim: Option<Lienzo>,
    cont: Option<Lienzo>,
    marco: Option<Lienzo>,
    z_pestana: [R; 2],
    z_opc: R,
    z_ant: R,
    z_play: R,
    z_sig: R,
    z_barra: R,
    z_vol: R,
    z_vol_icono: R,
    z_corazon: R,
    z_lista: R,
    z_filas: R,
    cpu_idle: u64,
    cpu_total: u64,
    cpu: f32,
    ticks_vivo: i32,
}

impl Panel {
    pub fn nuevo() -> Panel {
        let z = R::default();
        Panel {
            hwnd: HWND::default(),
            visible: false,
            abierto: false,
            cerrando: false,
            modo_hover: false,
            pestana: 0,
            hover: Z::Nada,
            arrastra_barra: false,
            arrastra_vol: false,
            frac_arrastre: -1.0,
            volumen: -1.0,
            mudo: false,
            fuera_ms: 0,
            tinte: None,
            aviso: String::new(),
            aviso_hasta: 0.0,
            lista: false,
            k_lista: 0.0,
            scroll: 0.0,
            origen: IR::default(),
            destino: IR::default(),
            t: 0.0,
            a_t0: 0.0,
            a_dir: 1.0,
            a_inst: None,
            l_k0: 0.0,
            l_meta: 0.0,
            l_inst: None,
            puesto: None,
            al_cerrar: false,
            anim_on: false,
            vivo_on: false,
            alto_on: false,
            seguimiento: false,
            cont_anim: None,
            cont: None,
            marco: None,
            z_pestana: [z; 2],
            z_opc: z,
            z_ant: z,
            z_play: z,
            z_sig: z,
            z_barra: z,
            z_vol: z,
            z_vol_icono: z,
            z_corazon: z,
            z_lista: z,
            z_filas: z,
            cpu_idle: 0,
            cpu_total: 0,
            cpu: 0.0,
            ticks_vivo: 0,
        }
    }
}

fn p() -> &'static mut Panel {
    &mut st().pan
}

pub fn crear() {
    unsafe {
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let nombre = w("IslaPanel");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_ventana),
            hInstance: hi.into(),
            lpszClassName: PCWSTR(nombre.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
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
        p().hwnd = h;
        let redondo: i32 = 2;
        let _ = DwmSetWindowAttribute(
            h,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(33),
            &redondo as *const i32 as *const c_void,
            4,
        );
        let oscuro: i32 = 1;
        let _ = DwmSetWindowAttribute(
            h,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(20),
            &oscuro as *const i32 as *const c_void,
            4,
        );
        let borde: i32 = 0x00605A5A;
        let _ = DwmSetWindowAttribute(
            h,
            windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(34),
            &borde as *const i32 as *const c_void,
            4,
        );
        aplicar_tinte(rgb(22, 22, 26));
    }
}

pub fn acrilico(h: HWND, c: C, alfa: u8) {
    unsafe {
        let mut a = Accent {
            estado: 2,
            flags: 2,
            color: (((alfa as u32) << 24) | ((c.b as u32) << 16) | ((c.g as u32) << 8) | c.r as u32)
                as i32,
            anim: 0,
        };
        let mut d = WcaData {
            attr: 19,
            data: &mut a as *mut Accent as *mut c_void,
            size: std::mem::size_of::<Accent>(),
        };
        if let Some(f) = wca() {
            f(h, &mut d);
        }
    }
}

pub fn alfa_vidrio() -> u8 {
    (cfg::g(cfg::TRANSP) as f32 * 2.55)
        .round()
        .clamp(0.0, 255.0) as u8
}

pub fn color_vidrio() -> C {
    if let Some(c) = cfg::vidrio_fijo() {
        return c;
    }
    match &st().actual {
        Some(c) if c.portada.is_some() => {
            mezclar(acento_de(c.portada.as_deref()), rgb(22, 22, 26), 0.25)
        }
        _ => rgb(22, 22, 26),
    }
}

fn aplicar_tinte(c: C) {
    let pn = p();
    let clave = (c, alfa_vidrio());
    if pn.tinte == Some(clave) {
        return;
    }
    pn.tinte = Some(clave);
    acrilico(pn.hwnd, c, clave.1);
}

pub fn poner() {
    aplicar_tinte(color_vidrio());
    refrescar();
    crate::opciones::retintar();
}

pub fn reaplicar_tinte() {
    p().tinte = None;
    poner();
}

pub fn opciones_cambiaron() {
    let pn = p();
    if !cfg::b(cfg::SISTEMA) {
        pn.pestana = 0;
    }
    if !cfg::b(cfg::BTN_LISTA) && pn.lista {
        alternar_lista(false);
    }
    refrescar();
}

pub fn refrescar() {
    let pn = p();
    if pn.visible && !pn.anim_on {
        unsafe {
            let _ = InvalidateRect(Some(pn.hwnd), None, false);
        }
    }
}

pub fn aviso(m: &str) {
    if m.is_empty() {
        return;
    }
    let pn = p();
    pn.aviso = m.to_string();
    pn.aviso_hasta = ahora_secs() + 4.0;
    refrescar();
}

#[allow(dead_code)]
pub fn lista_abierta() -> bool {
    p().lista
}
pub fn abrir_lista() {
    p().pestana = 0;
    alternar_lista(true);
}

fn pantalla_w() -> i32 {
    unsafe { GetSystemMetrics(SM_CXSCREEN) }
}
fn alto_logico() -> f32 {
    ARRIBA + ALTO + EXTRA * p().k_lista
}

fn rect_panel() -> IR {
    let s = escala();
    let w = (ANCHO * s) as i32;
    let h = (alto_logico() * s) as i32;
    IR {
        x: (pantalla_w() - w) / 2 + crate::arrastre::off_px(),
        y: -((ARRIBA * s) as i32),
        w,
        h,
    }
}

fn desde_pildora(pi: (i32, i32, i32, i32)) -> IR {
    let arriba = (ARRIBA * escala()) as i32;
    IR {
        x: pi.0,
        y: pi.1 - arriba,
        w: pi.2,
        h: pi.3 + arriba,
    }
}

pub fn reposicionar() {
    let pn = p();
    if !pn.visible {
        return;
    }
    if pn.anim_on {
        pn.origen = desde_pildora(rect_pildora());
        pn.destino = rect_panel();
    } else {
        let r = rect_panel();
        pn.destino = r;
        colocar(r);
    }
}

fn colocar(r: IR) {
    let pn = p();
    if pn.puesto == Some(r) {
        return;
    }

    let flags = match pn.puesto {
        Some(a) if a.w == r.w && a.h == r.h => SWP_NOACTIVATE,
        _ => SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_NOSENDCHANGING | SWP_DEFERERASE | SWP_NOZORDER,
    };
    let z = if flags.0 & SWP_NOZORDER.0 != 0 {
        None
    } else {
        Some(HWND_TOPMOST)
    };
    pn.puesto = Some(r);
    unsafe {
        let _ = SetWindowPos(pn.hwnd, z, r.x, r.y, r.w, r.h, flags);
    }
}

fn timer(id: usize, ms: u32) {
    unsafe {
        SetTimer(Some(p().hwnd), id, ms, None);
    }
}
fn quitar(id: usize) {
    unsafe {
        let _ = KillTimer(Some(p().hwnd), id);
    }
}

pub fn abrir(pildora: (i32, i32, i32, i32)) {
    let pn = p();
    if !pn.visible {
        pn.lista = false;
        pn.k_lista = 0.0;
        pn.scroll = 0.0;
        LISTA_ABIERTA.store(false, Ordering::SeqCst);
        pn.origen = desde_pildora(pildora);
        pn.t = 0.0;
        audio::reconectar();
        leer_volumen();
        unsafe {
            let o = pn.origen;
            let _ = SetWindowPos(
                pn.hwnd,
                Some(HWND_TOPMOST),
                o.x,
                o.y,
                o.w,
                o.h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        pn.puesto = Some(pn.origen);
        pn.visible = true;
    }
    pn.destino = rect_panel();
    pn.abierto = true;
    pn.cerrando = false;
    pn.modo_hover = false;
    pn.fuera_ms = 0;
    pn.al_cerrar = false;
    preparar_anim();
    iniciar_anim(1.0);
    pn.vivo_on = true;
    timer(T_VIVO, 100);
    animar();
}

pub fn cerrar(pildora: (i32, i32, i32, i32)) {
    let pn = p();
    if !pn.anim_on {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(pn.hwnd, &mut rc);
        }
        pn.destino = IR {
            x: rc.left,
            y: rc.top,
            w: rc.right - rc.left,
            h: rc.bottom - rc.top,
        };
    }
    pn.origen = desde_pildora(pildora);
    pn.cerrando = true;
    pn.al_cerrar = true;
    pn.arrastra_barra = false;
    pn.arrastra_vol = false;
    if pn.alto_on {
        pn.alto_on = false;
        crate::ritmo::soltar(crate::ritmo::LISTA);
    }
    preparar_anim();
    iniciar_anim(-1.0);
}

fn iniciar_anim(dir: f32) {
    let pn = p();
    pn.a_t0 = pn.t;
    pn.a_dir = dir;
    pn.a_inst = Some(Instant::now());
    pn.anim_on = true;
    crate::ritmo::pedir(crate::ritmo::PANEL);
}

pub fn cuadro() {
    let pn = p();
    if pn.anim_on {
        animar();
    } else {
        crate::ritmo::soltar(crate::ritmo::PANEL);
    }
    if pn.alto_on {
        animar_alto();
    } else {
        crate::ritmo::soltar(crate::ritmo::LISTA);
    }
}

fn preparar_anim() {
    let pn = p();
    pn.cont_anim = None;
    let l = render_nuevo();
    pn.cont_anim = l;
    pn.marco = None;
}

fn animar() {
    let pn = p();
    let t0 = crate::medir::cuadro();
    let dur = (if pn.cerrando { DUR_CERRAR } else { DUR_ABRIR }) * cfg::vel();
    let el = pn.a_inst.map_or(dur, |t| t.elapsed().as_secs_f32());
    pn.t = pn.a_t0 + pn.a_dir * el / dur;
    if pn.a_dir > 0.0 && pn.t >= 1.0 {
        pn.t = 1.0;
        pn.anim_on = false;
        crate::ritmo::soltar(crate::ritmo::PANEL);
        pn.cont_anim = None;
        pn.marco = None;
        crate::medir::cerrar("abrir");
    }
    if pn.a_dir < 0.0 && pn.t <= 0.0 {
        crate::medir::cerrar("cerrar");
        pn.t = 0.0;
        pn.anim_on = false;
        crate::ritmo::soltar(crate::ritmo::PANEL);
        pn.vivo_on = false;
        quitar(T_VIVO);
        unsafe {
            let _ = ShowWindow(pn.hwnd, SW_HIDE);
        }
        pn.visible = false;
        pn.puesto = None;
        pn.abierto = false;
        pn.cerrando = false;
        pn.modo_hover = false;
        pn.lista = false;
        pn.k_lista = 0.0;
        pn.scroll = 0.0;
        LISTA_ABIERTA.store(false, Ordering::SeqCst);
        pn.cont_anim = None;
        pn.cont = None;
        pn.marco = None;
        audio::soltar();
        crate::compactar_heap();
        let a = pn.al_cerrar;
        pn.al_cerrar = false;
        if a {
            crate::actualizar_pildora();
        }
        return;
    }
    let k = facil(pn.t);
    let (o, d) = (pn.origen, pn.destino);
    let rr = IR {
        x: (o.x as f32 + (d.x - o.x) as f32 * k).round() as i32,
        y: (o.y as f32 + (d.y - o.y) as f32 * k).round() as i32,
        w: (o.w as f32 + (d.w - o.w) as f32 * k).round() as i32,
        h: (o.h as f32 + (d.h - o.h) as f32 * k).round() as i32,
    };
    colocar(rr);
    unsafe {
        let _ = InvalidateRect(Some(pn.hwnd), None, false);
        let _ = UpdateWindow(pn.hwnd);
    }
    crate::medir::trabajo(t0);
}

fn facil(x: f32) -> f32 {
    if p().cerrando {
        return 1.0 - (1.0 - x).powi(3);
    }
    let c1 = 1.2f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

fn animar_alto() {
    let pn = p();
    if pn.anim_on {
        return;
    }
    let t0 = crate::medir::cuadro();
    let dl = DUR_LISTA * cfg::vel();
    let u = (pn.l_inst.map_or(dl, |t| t.elapsed().as_secs_f32()) / dl).min(1.0);
    let e = 1.0 - (1.0 - u).powi(3);
    pn.k_lista = pn.l_k0 + (pn.l_meta - pn.l_k0) * e;
    if u >= 1.0 {
        pn.k_lista = pn.l_meta;
        pn.alto_on = false;
        crate::ritmo::soltar(crate::ritmo::LISTA);
        crate::medir::cerrar("lista");
    }
    let r = rect_panel();
    pn.destino = r;
    colocar(r);
    unsafe {
        let _ = InvalidateRect(Some(pn.hwnd), None, false);
        let _ = UpdateWindow(pn.hwnd);
    }
    crate::medir::trabajo(t0);
}

fn cursor_en_panel() -> bool {
    let pn = p();
    let mut pt = POINT::default();
    let mut rc = RECT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = GetWindowRect(pn.hwnd, &mut rc);
    }
    pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
}

fn vivo_tick() {
    let pn = p();
    pn.ticks_vivo += 1;

    if !pn.cerrando && !pn.anim_on {
        let dentro = cursor_en_panel();
        if dentro || crate::arrastre::activo() {
            pn.modo_hover = true;
            pn.fuera_ms = 0;
        } else if pn.modo_hover && !pn.arrastra_barra && !pn.arrastra_vol {
            pn.fuera_ms += 100;
            if pn.fuera_ms >= cfg::g(cfg::CERRAR_MS) {
                crate::colapsar();
                return;
            }
        }
        if pn.hover != Z::Nada && !dentro {
            pn.hover = Z::Nada;
        }
    }
    if pn.ticks_vivo % 5 == 0 {
        leer_volumen();
    }
    if pn.ticks_vivo % 10 == 0 {
        leer_cpu();
    }
    if !pn.anim_on && !pn.alto_on {
        unsafe {
            let _ = InvalidateRect(Some(pn.hwnd), None, false);
        }
    }
}

fn leer_volumen() {
    let (v, m) = audio::leer();
    let pn = p();
    pn.volumen = v;
    pn.mudo = m;
}

fn leer_cpu() {
    let pn = p();
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    unsafe {
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
            return;
        }
    }
    let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    let (idle, total) = (f(idle), f(kernel) + f(user));
    if pn.cpu_total > 0 && total > pn.cpu_total {
        pn.cpu = 1.0 - (idle - pn.cpu_idle) as f32 / (total - pn.cpu_total) as f32;
    }
    pn.cpu_idle = idle;
    pn.cpu_total = total;
}

fn render_nuevo() -> Option<Lienzo> {
    let s = escala();
    let l = Lienzo::nuevo((ANCHO * s) as i32, ((alto_logico() * s) as i32).max(1))?;
    render_en(&l);
    Some(l)
}

fn render_en(l: &Lienzo) {
    l.limpiar();
    l.preparar(true, 0.0, ARRIBA);
    dibujar(l.g);
}

fn pintar(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let (cw, ch) = (rc.right, rc.bottom);
        let pn = p();
        if cw > 0 && ch > 0 {
            if pn.anim_on && pn.cont_anim.is_some() {
                componer(hdc, cw, ch, facil(pn.t).clamp(0.0, 1.0));
            } else {
                let s = escala();
                let grande = pn.lista || pn.alto_on || pn.k_lista > 0.0;
                let extra = if grande { EXTRA } else { 0.0 };
                let (mw, mh) = (
                    (ANCHO * s) as i32,
                    (((ARRIBA + ALTO + extra) * s) as i32) + 2,
                );
                if pn.cont.as_ref().map_or(true, |c| c.w != mw || c.h != mh) {
                    pn.cont = Lienzo::nuevo(mw, mh);
                }
                if let Some(c) = &pn.cont {
                    render_en(c);
                    let _ = BitBlt(
                        hdc,
                        0,
                        0,
                        cw.min(c.w),
                        ch.min(c.h),
                        Some(c.dc),
                        0,
                        0,
                        SRCCOPY,
                    );
                }
            }
        }
        let _ = EndPaint(hwnd, &ps);
    }
}

fn componer(hdc: HDC, cw: i32, ch: i32, k: f32) {
    let pn = p();
    let (cw_cap, ch_cap) = match &pn.cont_anim {
        Some(ca) => ((ca.w * 115 / 100).max(cw), (ca.h * 115 / 100).max(ch)),
        None => return,
    };
    if pn.marco.as_ref().map_or(true, |m| m.w < cw || m.h < ch) {
        pn.marco = Lienzo::nuevo(cw_cap, ch_cap);
    }
    let (m, ca) = match (&pn.marco, &pn.cont_anim) {
        (Some(m), Some(ca)) => (m, ca),
        _ => return,
    };
    let a256 = ((k * k * 256.0).round() as u32).min(256);
    let oa = (240.0 * (1.0 - k.min(1.0))) as u32;
    let f = (a256 * (256 - oa)) >> 8;
    let ov = (oa << 24) | ((10 * oa / 255) << 16) | ((10 * oa / 255) << 8) | (12 * oa / 255);
    let ox = (cw - ca.w) / 2;

    let mul = |px: u32| -> u32 {
        (((px & 0x00FF00FF) * f >> 8) & 0x00FF00FF) | ((((px >> 8) & 0x00FF00FF) * f) & 0xFF00FF00)
    };
    unsafe {
        for y in 0..ch {
            let dst = (m.bits as *mut u32).add((y * m.w) as usize);
            let fila = if y < ca.h {
                Some((ca.bits as *const u32).add((y * ca.w) as usize))
            } else {
                None
            };
            for x in 0..cw {
                let sx = x - ox;
                let px = match fila {
                    Some(s) if sx >= 0 && sx < ca.w => *s.add(sx as usize),
                    _ => 0,
                };
                *dst.add(x as usize) = mul(px).wrapping_add(ov);
            }
        }
        let _ = BitBlt(hdc, 0, 0, cw, ch, Some(m.dc), 0, 0, SRCCOPY);
    }
}

fn dibujar(g: *mut GpGraphics) {
    let pn = p();
    let actual = &st().actual;
    let portada = actual.as_ref().and_then(|c| c.portada.as_deref());
    let acento = acento_de(portada);
    let vv = vivo(acento);
    let alto_total = ALTO + EXTRA * pn.k_lista;

    let todo = r(0.0, -ARRIBA, ANCHO, alto_total + ARRIBA);
    rect_degradado(
        g,
        todo,
        todo,
        argb(14, acento.r, acento.g, acento.b),
        argb(0, acento.r, acento.g, acento.b),
        0.0,
    );

    rect_degradado(
        g,
        r(0.0, -ARRIBA, ANCHO, ARRIBA + 14.0),
        r(0.0, -ARRIBA, ANCHO, ARRIBA + 13.0),
        argb(70, 0, 0, 0),
        argb(0, 0, 0, 0),
        90.0,
    );

    {
        let rc = r(ANCHO - 18.0 - 28.0, 8.0, 28.0, 28.0);
        pn.z_opc = rc;
        let h = pn.hover == Z::Opciones;
        if h {
            elipse(g, rc, argb(28, 255, 255, 255));
        }
        glifo(
            g,
            G_ENGRANAJE,
            rc,
            if h { 15.0 } else { 14.0 },
            argb(if h { 255 } else { 170 }, 255, 255, 255),
        );
    }

    let glifos = [G_MUSICA, G_SISTEMA];
    let (pw, ph, gap) = (38.0f32, 26.0f32, 6.0f32);
    let px0 = (ANCHO - (pw * 2.0 + gap)) / 2.0;
    pn.z_pestana = [R::default(); 2];
    for i in 0..(if cfg::b(cfg::SISTEMA) { 2 } else { 0 }) {
        let rc = r(px0 + i as f32 * (pw + gap), 9.0, pw, ph);
        pn.z_pestana[i] = rc;
        let sel = i == pn.pestana;
        let h = pn.hover == Z::Tab(i);
        if sel {
            rellenar(g, rc, ph / 2.0, argb(46, 255, 255, 255));
        } else if h {
            rellenar(g, rc, ph / 2.0, argb(22, 255, 255, 255));
        }
        glifo(
            g,
            glifos[i],
            rc,
            14.0,
            argb(if sel || h { 255 } else { 150 }, 255, 255, 255),
        );
        if sel {
            rellenar(
                g,
                r(rc.x + pw / 2.0 - 2.0, rc.aba() + 3.0, 4.0, 4.0),
                2.0,
                vv,
            );
        }
    }

    if !pn.aviso.is_empty() && ahora_secs() < pn.aviso_hasta {
        texto(
            g,
            &pn.aviso,
            fuente("Segoe UI", 12.0),
            argb(255, 255, 200, 120),
            r(ANCHO - 18.0 - 36.0 - 175.0, 13.0, 175.0, 18.0),
            true,
            false,
        );
    }

    match pn.pestana {
        0 => dibujar_musica(g, actual.as_ref(), acento, vv),
        _ => dibujar_sistema(g, vv),
    }
    if pn.k_lista > 0.01 {
        dibujar_lista(g, vv, actual.as_ref());
    }
}

fn es_spotify(c: Option<&crate::media::InfoCancion>) -> bool {
    c.map_or(false, |c| c.fuente == "Spotify")
}

fn boton(g: *mut GpGraphics, rc: R, gl: &str, px: f32, z: Z, c: C) {
    let h = p().hover == z;
    if h {
        elipse(g, rc, argb(28, 255, 255, 255));
    }
    glifo(g, gl, rc, if h { px + 1.0 } else { px }, c);
}

fn dibujar_musica(
    g: *mut GpGraphics,
    cancion: Option<&crate::media::InfoCancion>,
    acento: C,
    vv: C,
) {
    let pn = p();
    let z = R::default();
    pn.z_ant = z;
    pn.z_play = z;
    pn.z_sig = z;
    pn.z_barra = z;
    pn.z_vol = z;
    pn.z_vol_icono = z;
    pn.z_corazon = z;
    pn.z_lista = z;
    let c = match cancion {
        Some(c) if !c.titulo.is_empty() => c,
        _ => {
            glifo(
                g,
                G_MUSICA,
                r(0.0, 62.0, ANCHO, 40.0),
                26.0,
                argb(120, 255, 255, 255),
            );
            texto(
                g,
                "Nada sonando",
                fuente("Segoe UI Semibold", 17.0),
                BLANCO,
                r(0.0, 104.0, ANCHO, 26.0),
                false,
                true,
            );
            texto(
                g,
                "Abre Spotify, YouTube u otro reproductor",
                fuente("Segoe UI", 13.0),
                argb(160, 255, 255, 255),
                r(0.0, 130.0, ANCHO, 22.0),
                false,
                true,
            );
            return;
        }
    };

    let rc = r(18.0, 50.0, 92.0, 92.0);
    rellenar(g, r(rc.x, rc.y + 3.0, rc.w, rc.h), 14.0, argb(40, 0, 0, 0));
    portada(g, c.portada.as_deref(), rc, 14.0);
    let ins = r(rc.der() - 19.0, rc.aba() - 19.0, 26.0, 26.0);
    elipse(g, ins.infla(2.5), argb(230, 22, 22, 24));
    elipse(g, ins, color_app(&c.fuente, acento));
    glifo(g, G_MUSICA, ins, 12.0, rgb(25, 25, 25));

    let cy = 92.0f32;
    let mut cx_play = ANCHO - 124.0;
    let (ver_corazon, ver_lista) = (cfg::b(cfg::ME_GUSTA), cfg::b(cfg::BTN_LISTA));
    let spotify = es_spotify(Some(c)) && (ver_corazon || ver_lista);
    if spotify {
        if ver_corazon {
            pn.z_corazon = r(cx_play - 114.0, cy - 18.0, 36.0, 36.0);
        }
        if ver_lista {
            pn.z_lista = r(cx_play + 78.0, cy - 18.0, 36.0, 36.0);
        }
    } else {
        cx_play = ANCHO - 82.0;
    }
    pn.z_ant = r(cx_play - 68.0, cy - 20.0, 40.0, 40.0);
    pn.z_play = r(cx_play - 24.0, cy - 24.0, 48.0, 48.0);
    pn.z_sig = r(cx_play + 28.0, cy - 20.0, 40.0, 40.0);
    boton(g, pn.z_ant, G_ANT, 19.0, Z::Ant, BLANCO);
    boton(
        g,
        pn.z_play,
        if c.sonando { G_PAUSA } else { G_PLAY },
        26.0,
        Z::Play,
        BLANCO,
    );
    boton(g, pn.z_sig, G_SIG, 19.0, Z::Sig, BLANCO);
    if spotify && ver_corazon {
        let (gusta,) = {
            let sp = spotify::st();
            (!sp.client_id.is_empty() && sp.me_gusta_sabido && sp.me_gusta,)
        };
        boton(
            g,
            pn.z_corazon,
            if gusta { G_CORAZON_LLENO } else { G_CORAZON },
            17.0,
            Z::Corazon,
            if gusta {
                rgb(30, 215, 96)
            } else {
                argb(215, 255, 255, 255)
            },
        );
    }
    if spotify && ver_lista {
        if pn.lista {
            rellenar(g, pn.z_lista, 18.0, argb(40, 255, 255, 255));
        }
        boton(
            g,
            pn.z_lista,
            G_LISTA,
            16.0,
            Z::Lista,
            if pn.lista {
                BLANCO
            } else {
                argb(215, 255, 255, 255)
            },
        );
    }

    let tx = 128.0;
    let ancho = (if spotify && ver_corazon {
        pn.z_corazon.x
    } else {
        pn.z_ant.x
    }) - 10.0
        - tx;
    texto(
        g,
        &c.titulo,
        fuente("Segoe UI Semibold", 19.0),
        BLANCO,
        r(tx, 56.0, ancho, 28.0),
        false,
        false,
    );
    texto(
        g,
        &c.artista,
        fuente("Segoe UI Semibold", 14.0),
        vv,
        r(tx, 84.0, ancho, 22.0),
        false,
        false,
    );
    texto(
        g,
        &c.fuente,
        fuente("Segoe UI", 12.5),
        argb(150, 255, 255, 255),
        r(tx, 105.0, ancho, 20.0),
        false,
        false,
    );

    let by = 162.0f32;
    let bw = 340.0f32;
    if c.tiene_progreso() {
        pn.z_barra = r(18.0, by - 8.0, bw, 18.0);
        let mut pos = c.posicion_actual();
        let frac = if pn.frac_arrastre >= 0.0 {
            pn.frac_arrastre
        } else {
            (pos / c.duracion) as f32
        };
        if pn.frac_arrastre >= 0.0 {
            pos = c.duracion * pn.frac_arrastre as f64;
        }
        let h = pn.hover == Z::Barra || pn.arrastra_barra;
        barra(
            g,
            r(
                18.0,
                by - if h { 2.5 } else { 2.0 },
                bw,
                if h { 5.0 } else { 4.0 },
            ),
            frac,
            BLANCO,
            h,
            pn.arrastra_barra,
        );
        let ft = fuente("Segoe UI", 11.5);
        let ct = argb(150, 255, 255, 255);
        texto(
            g,
            &tiempo(pos),
            ft,
            ct,
            r(18.0, by + 7.0, 80.0, 18.0),
            false,
            false,
        );
        texto(
            g,
            &format!("-{}", tiempo(c.duracion - pos)),
            ft,
            ct,
            r(18.0 + bw - 80.0, by + 7.0, 80.0, 18.0),
            true,
            false,
        );
    }

    if pn.volumen >= 0.0 {
        let vx = 400.0f32;
        let vw = ANCHO - 18.0 - vx;
        pn.z_vol_icono = r(vx - 28.0, by - 12.0, 24.0, 24.0);
        pn.z_vol = r(vx, by - 8.0, vw, 18.0);
        let gv = if pn.mudo || pn.volumen <= 0.001 {
            G_MUDO
        } else if pn.volumen < 0.4 {
            G_VOL_BAJO
        } else {
            G_VOL
        };
        glifo(
            g,
            gv,
            pn.z_vol_icono,
            14.0,
            argb(
                if pn.hover == Z::VolIcono { 255 } else { 190 },
                255,
                255,
                255,
            ),
        );
        let h = pn.hover == Z::Vol || pn.arrastra_vol;
        barra(
            g,
            r(
                vx,
                by - if h { 2.5 } else { 2.0 },
                vw,
                if h { 5.0 } else { 4.0 },
            ),
            if pn.mudo { 0.0 } else { pn.volumen },
            vv,
            h,
            pn.arrastra_vol,
        );
        if h {
            texto(
                g,
                &format!("{}%", (pn.volumen * 100.0).round() as i32),
                fuente("Segoe UI", 11.5),
                argb(150, 255, 255, 255),
                r(vx, by + 7.0, vw, 18.0),
                true,
                false,
            );
        }
    }
}

fn alto_visible_filas() -> f32 {
    EXTRA - 46.0
}

fn scroll_max(n: usize) -> f32 {
    (n as f32 * FILA - alto_visible_filas()).max(0.0)
}

pub fn lista_cargada() {
    let (idx, n) = {
        let sp = spotify::st();
        (
            sp.lista.iter().position(|f| f.uri == sp.pista_uri),
            sp.lista.len(),
        )
    };
    let pn = p();
    pn.scroll = match idx {
        None => 0.0,
        Some(i) => (i as f32 * FILA - FILA).min(scroll_max(n)).max(0.0),
    };
    refrescar();
}

fn dibujar_lista(g: *mut GpGraphics, vv: C, cancion: Option<&crate::media::InfoCancion>) {
    let pn = p();
    let y0 = ALTO - 6.0;
    let alto = EXTRA * pn.k_lista;
    let estado = guardar(g);
    clip_rect(g, r(0.0, y0, ANCHO, alto));
    linea(g, 18.0, y0, ANCHO - 18.0, y0, argb(34, 255, 255, 255), 1.0);

    let sp = spotify::st();
    let titulo = if sp.lista_titulo.is_empty() {
        "Lista"
    } else {
        sp.lista_titulo.as_str()
    };
    texto(
        g,
        titulo,
        fuente("Segoe UI Semibold", 14.0),
        BLANCO,
        r(20.0, y0 + 10.0, ANCHO - 160.0, 22.0),
        false,
        false,
    );
    if !sp.lista.is_empty() {
        texto(
            g,
            &format!(
                "{} {}",
                sp.lista.len(),
                if sp.lista.len() == 1 {
                    "canción"
                } else {
                    "canciones"
                }
            ),
            fuente("Segoe UI", 12.0),
            argb(150, 255, 255, 255),
            r(ANCHO - 160.0, y0 + 12.0, 140.0, 20.0),
            true,
            false,
        );
    }

    let fy = y0 + 40.0;
    pn.z_filas = r(0.0, fy, ANCHO, alto_visible_filas());

    clip_rect(g, r(0.0, fy, ANCHO, (alto - 40.0 - 6.0).max(0.0)));

    if !sp.lista_estado.is_empty() || sp.lista.is_empty() {
        let msg = if !sp.lista_estado.is_empty() {
            sp.lista_estado.as_str()
        } else {
            "Cargando…"
        };
        texto(
            g,
            msg,
            fuente("Segoe UI", 13.0),
            argb(190, 255, 255, 255),
            r(20.0, fy + 50.0, ANCHO - 40.0, 40.0),
            false,
            true,
        );
    }

    let sonando = cancion.map_or(false, |c| c.sonando);
    for (i, f) in sp.lista.iter().enumerate() {
        let ry = fy + i as f32 * FILA - pn.scroll;
        if ry + FILA < fy || ry > fy + alto_visible_filas() {
            continue;
        }
        let actual = f.uri == sp.pista_uri;
        let h = pn.hover == Z::Fila(i);
        let fondo = r(10.0, ry, ANCHO - 20.0, FILA - 4.0);
        if actual {
            rellenar(g, fondo, 10.0, argb(34, 255, 255, 255));
        } else if h {
            rellenar(g, fondo, 10.0, argb(20, 255, 255, 255));
        }

        let img = r(18.0, ry + 4.0, 34.0, 34.0);
        match spotify::imagen(&f.imagen) {
            Some(b) => portada(g, Some(&b), img, 7.0),
            None => {
                rellenar(g, img, 7.0, argb(40, 255, 255, 255));
                glifo(g, G_MUSICA, img, 12.0, argb(150, 255, 255, 255));
            }
        }
        if h && !actual {
            rellenar(g, img, 7.0, argb(140, 0, 0, 0));
            glifo(g, G_PLAY, img, 13.0, BLANCO);
        }

        let tx = 62.0;
        let tw = ANCHO - tx - 80.0;
        texto(
            g,
            &f.titulo,
            fuente("Segoe UI Semibold", 13.5),
            if actual { vv } else { BLANCO },
            r(tx, ry + 4.0, tw, 20.0),
            false,
            false,
        );
        texto(
            g,
            &f.artista,
            fuente("Segoe UI", 12.0),
            argb(150, 255, 255, 255),
            r(tx, ry + 22.0, tw, 18.0),
            false,
            false,
        );
        if actual && sonando {
            for k in 0..3 {
                let a =
                    4.0 + 8.0 * ((pn.ticks_vivo as f64 * 0.7 + k as f64 * 1.9).sin()).abs() as f32;
                rect_solido(
                    g,
                    r(ANCHO - 44.0 + k as f32 * 5.0, ry + 21.0 - a / 2.0, 2.6, a),
                    vv,
                );
            }
        } else {
            texto(
                g,
                &tiempo(f.duracion),
                fuente("Segoe UI", 12.0),
                argb(150, 255, 255, 255),
                r(ANCHO - 90.0, ry + 12.0, 66.0, 18.0),
                true,
                false,
            );
        }
    }

    let max = scroll_max(sp.lista.len());
    if max > 0.0 {
        let visible = alto_visible_filas();
        let total = sp.lista.len() as f32 * FILA;
        let h = (visible * visible / total).max(24.0);
        let y = fy + (visible - h) * (pn.scroll / max);
        rellenar(g, r(ANCHO - 7.0, y, 3.0, h), 1.5, argb(70, 255, 255, 255));
    }
    restaurar(g, estado);
}

fn dibujar_sistema(g: *mut GpGraphics, vv: C) {
    let pn = p();
    let t = unsafe { GetLocalTime() };
    texto(
        g,
        &format!("{:02}:{:02}", t.wHour, t.wMinute),
        fuente("Segoe UI Semibold", 44.0),
        BLANCO,
        r(18.0, 52.0, 200.0, 60.0),
        false,
        false,
    );
    let fecha = format!(
        "{} {} de {}",
        DIAS[(t.wDayOfWeek as usize) % 7],
        t.wDay,
        MESES[(t.wMonth as usize + 11) % 12]
    );
    let mut cs = fecha.chars();
    let fecha = match cs.next() {
        Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
        None => fecha.clone(),
    };
    texto(
        g,
        &fecha,
        fuente("Segoe UI", 14.0),
        argb(180, 255, 255, 255),
        r(22.0, 112.0, 230.0, 22.0),
        false,
        false,
    );
    let ms = unsafe { GetTickCount64() };
    let dias = ms / 86_400_000;
    let horas = (ms / 3_600_000) % 24;
    let minutos = (ms / 60_000) % 60;
    let encendido = format!(
        "Encendido hace {}{} h {} min",
        if dias >= 1 {
            format!("{} d ", dias)
        } else {
            String::new()
        },
        horas,
        minutos
    );
    texto(
        g,
        &encendido,
        fuente("Segoe UI", 12.0),
        argb(130, 255, 255, 255),
        r(22.0, 136.0, 230.0, 20.0),
        false,
        false,
    );

    let x = 290.0f32;
    let w = ANCHO - 18.0 - x;
    let fe = fuente("Segoe UI Semibold", 13.0);
    let fv = fuente("Segoe UI", 12.5);
    let gris = argb(170, 255, 255, 255);

    texto(g, "CPU", fe, BLANCO, r(x, 58.0, 100.0, 20.0), false, false);
    texto(
        g,
        &format!("{}%", (pn.cpu * 100.0).round() as i32),
        fv,
        gris,
        r(x, 58.0, w, 20.0),
        true,
        false,
    );
    barra(g, r(x, 82.0, w, 5.0), pn.cpu, vv, false, false);

    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() && m.ullTotalPhys > 0 {
            let usado = (m.ullTotalPhys - m.ullAvailPhys) as f64;
            texto(g, "RAM", fe, BLANCO, r(x, 102.0, 100.0, 20.0), false, false);
            texto(
                g,
                &format!(
                    "{} / {} GB",
                    decimal(usado / 1073741824.0, 1),
                    decimal(m.ullTotalPhys as f64 / 1073741824.0, 0)
                ),
                fv,
                gris,
                r(x, 102.0, w, 20.0),
                true,
                false,
            );
            barra(
                g,
                r(x, 126.0, w, 5.0),
                (usado / m.ullTotalPhys as f64) as f32,
                vv,
                false,
                false,
            );
        }
    }
}

fn logico(x: i32, y: i32) -> (f32, f32) {
    let s = escala();
    (x as f32 / s, y as f32 / s - ARRIBA)
}

fn zona(x: i32, y: i32) -> Z {
    let pn = p();
    let (qx, qy) = logico(x, y);
    if pn.lista && pn.k_lista > 0.95 && pn.z_filas.contiene(qx, qy) {
        let i = ((qy - pn.z_filas.y + pn.scroll) / FILA).floor() as i32;
        let n = spotify::st().lista.len() as i32;
        return if i >= 0 && i < n {
            Z::Fila(i as usize)
        } else {
            Z::Nada
        };
    }
    if pn.z_opc.contiene(qx, qy) {
        return Z::Opciones;
    }
    for i in 0..2 {
        if pn.z_pestana[i].contiene(qx, qy) {
            return Z::Tab(i);
        }
    }
    if pn.pestana != 0 {
        return Z::Nada;
    }
    if pn.z_corazon.contiene(qx, qy) {
        return Z::Corazon;
    }
    if pn.z_lista.contiene(qx, qy) {
        return Z::Lista;
    }
    if pn.z_ant.contiene(qx, qy) {
        return Z::Ant;
    }
    if pn.z_play.contiene(qx, qy) {
        return Z::Play;
    }
    if pn.z_sig.contiene(qx, qy) {
        return Z::Sig;
    }
    if pn.z_barra.contiene(qx, qy) {
        return Z::Barra;
    }
    if pn.z_vol_icono.contiene(qx, qy) {
        return Z::VolIcono;
    }
    if pn.z_vol.contiene(qx, qy) {
        return Z::Vol;
    }
    Z::Nada
}

fn frac(zona: R, x: i32) -> f32 {
    ((x as f32 / escala() - zona.x) / zona.w).clamp(0.0, 1.0)
}

fn invalidar() {
    unsafe {
        let _ = InvalidateRect(Some(p().hwnd), None, false);
    }
}

fn al_mover(x: i32, y: i32) {
    let pn = p();
    if pn.anim_on {
        return;
    }
    pn.modo_hover = true;
    if !pn.seguimiento {
        pn.seguimiento = true;
        let mut te = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: pn.hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut te);
        }
    }
    if pn.arrastra_barra {
        pn.frac_arrastre = frac(pn.z_barra, x);
        invalidar();
        return;
    }
    if pn.arrastra_vol {
        pn.volumen = frac(pn.z_vol, x);
        pn.mudo = false;
        audio::poner(pn.volumen);
        invalidar();
        return;
    }
    let z = zona(x, y);
    if z != pn.hover {
        pn.hover = z;
        invalidar();
    }
}

fn al_rueda(delta: i32) {
    let pn = p();
    if !pn.lista {
        return;
    }
    let n = spotify::st().lista.len();
    pn.scroll = (pn.scroll - delta as f32 / 120.0 * FILA * 1.5).clamp(0.0, scroll_max(n));
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = ScreenToClient(pn.hwnd, &mut pt);
    }
    pn.hover = zona(pt.x, pt.y);
    invalidar();
}

fn alternar_lista(abrir: bool) {
    let pn = p();
    if pn.lista == abrir {
        return;
    }
    pn.lista = abrir;
    LISTA_ABIERTA.store(abrir, Ordering::SeqCst);
    pn.l_k0 = pn.k_lista;
    pn.l_meta = if abrir { 1.0 } else { 0.0 };
    pn.l_inst = Some(Instant::now());
    pn.alto_on = true;
    crate::ritmo::pedir(crate::ritmo::LISTA);
    if abrir {
        pn.scroll = 0.0;
        crate::al_pedir_lista();
    }
}

fn al_presionar(x: i32, y: i32) {
    let pn = p();
    let z = zona(x, y);

    if z == Z::Nada {
        crate::arrastre::bajar_izq(pn.hwnd, !pn.anim_on);
        return;
    }
    crate::arrastre::olvidar_izq();
    if pn.anim_on {
        return;
    }
    pn.modo_hover = true;
    match z {
        Z::Opciones => {
            crate::abrir_opciones();
            return;
        }
        Z::Tab(i) => {
            pn.pestana = i;
            leer_cpu();
            if i != 0 {
                alternar_lista(false);
            }
        }
        Z::Fila(i) => {
            let f = spotify::st().lista.get(i).cloned();
            if let Some(f) = f {
                crate::al_reproducir(f);
            }
        }
        Z::Corazon => crate::al_me_gusta(),
        Z::Lista => {
            let l = pn.lista;
            alternar_lista(!l);
        }
        Z::Ant => crate::al_boton(0),
        Z::Play => {
            if let Some(c) = st().actual.as_mut() {
                c.sonando = !c.sonando;
            }
            crate::al_boton(1);
        }
        Z::Sig => crate::al_boton(2),
        Z::Barra => {
            pn.arrastra_barra = true;
            pn.frac_arrastre = frac(pn.z_barra, x);
            unsafe {
                SetCapture(pn.hwnd);
            }
        }
        Z::Vol => {
            pn.arrastra_vol = true;
            pn.volumen = frac(pn.z_vol, x);
            pn.mudo = false;
            audio::poner(pn.volumen);
            unsafe {
                SetCapture(pn.hwnd);
            }
        }
        Z::VolIcono => {
            audio::alternar_mudo();
            leer_volumen();
        }
        Z::Nada => {}
    }
    invalidar();
}

fn al_soltar() {
    let pn = p();
    if pn.arrastra_barra {
        pn.arrastra_barra = false;
        unsafe {
            let _ = ReleaseCapture();
        }
        let f = pn.frac_arrastre as f64;
        pn.frac_arrastre = -1.0;
        if let Some(c) = st().actual.as_mut() {
            if c.tiene_progreso() {
                c.posicion = c.duracion * f;
                c.leida_utc = ahora_secs();
            }
        }
        crate::al_buscar(f);
    }
    if pn.arrastra_vol {
        pn.arrastra_vol = false;
        unsafe {
            let _ = ReleaseCapture();
        }
    }
    invalidar();
}

unsafe extern "system" fn proc_ventana(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (
        (lp.0 & 0xFFFF) as i16 as i32,
        ((lp.0 >> 16) & 0xFFFF) as i16 as i32,
    );
    match m {
        WM_PAINT => {
            pintar(h);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            match wp.0 {
                T_VIVO => vivo_tick(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !crate::arrastre::mover(h) {
                al_mover(x, y);
            }
            LRESULT(0)
        }
        0x02A3 => {
            let pn = p();
            pn.seguimiento = false;
            if pn.hover != Z::Nada {
                pn.hover = Z::Nada;
                invalidar();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            al_rueda(((wp.0 >> 16) & 0xFFFF) as i16 as i32);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            al_presionar(x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            crate::arrastre::soltar();
            al_soltar();
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            if zona(x, y) == Z::Nada {
                crate::arrastre::bajar_der();
            } else {
                crate::arrastre::olvidar_der();
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => LRESULT(0),
        WM_CAPTURECHANGED => {
            crate::arrastre::perdio_captura();
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(3),
        WM_SETCURSOR => {
            let hand = p().hover != Z::Nada;
            if let Ok(c) = LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
            LRESULT(1)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[allow(dead_code)]
fn _u() {
    let _ = rect_pildora;
}
