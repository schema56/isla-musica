use std::ffi::c_void;
use std::time::Instant;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::GpGraphics;
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::cfg::{self, DEFS};
use crate::gfx::*;
use crate::util::decimal;

const W: f32 = 640.0;
const H: f32 = 460.0;
const CX: f32 = 198.0;
const CW: f32 = 420.0;
const AREA_Y: f32 = 56.0;
const AREA_H: f32 = 392.0;
const NA: usize = usize::MAX;
const T_SEG: usize = 1;
const T_RESET: usize = 2;

#[derive(Clone, Copy, PartialEq)]
enum Fmt {
    Pct,
    Ms,
    Seg,
}

#[derive(Clone, Copy)]
enum K {
    Grupo,
    Toggle,
    Slider(i32, i32, i32, Fmt),
    Seg(&'static [&'static str]),
    Color(bool),
    Tecla,
    Centrar,
    Spotify,
    Info,
    Reset,
}

struct F {
    k: K,
    etq: &'static str,
    desc: &'static str,
    o: usize,
    dep: usize,
}
const fn f(k: K, etq: &'static str, desc: &'static str, o: usize) -> F {
    F {
        k,
        etq,
        desc,
        o,
        dep: NA,
    }
}
const fn fd(k: K, etq: &'static str, desc: &'static str, o: usize, dep: usize) -> F {
    F {
        k,
        etq,
        desc,
        o,
        dep,
    }
}
const fn gr(t: &'static str) -> F {
    F {
        k: K::Grupo,
        etq: t,
        desc: "",
        o: NA,
        dep: NA,
    }
}

const CATS: [(&str, &str); 6] = [
    ("Apariencia", "\u{E790}"),
    ("Comportamiento", "\u{E8AB}"),
    ("Atajos", "\u{E765}"),
    ("Spotify", "\u{E8D6}"),
    ("Animación", "\u{E71D}"),
    ("General", "\u{E946}"),
];

static APARIENCIA: [F; 9] = [
    gr("Vidrio"),
    f(
        K::Slider(50, 100, 1, Fmt::Pct),
        "Transparencia del panel",
        "Más bajo deja ver más el fondo",
        cfg::TRANSP,
    ),
    f(
        K::Color(true),
        "Color del vidrio",
        "Automático toma el color de la carátula",
        cfg::VIDRIO,
    ),
    f(
        K::Color(false),
        "Color de acento",
        "Artista, barras y ecualizador",
        cfg::ACENTO,
    ),
    gr("Tamaño y píldora"),
    f(
        K::Seg(&["Pequeña", "Normal", "Grande"]),
        "Tamaño de la isla",
        "Escala el panel y la píldora",
        cfg::TAM,
    ),
    f(
        K::Toggle,
        "Mostrar carátula en la píldora",
        "",
        cfg::PORTADA,
    ),
    f(
        K::Toggle,
        "Mostrar ecualizador en la píldora",
        "",
        cfg::ECUALIZADOR,
    ),
    gr(""),
];
static COMPORTAMIENTO: [F; 14] = [
    gr("Apertura"),
    f(
        K::Toggle,
        "Abrir al pasar el mouse",
        "Si no, se abre con un clic",
        cfg::HOVER,
    ),
    fd(
        K::Slider(0, 800, 20, Fmt::Ms),
        "Retraso",
        "Espera antes de abrir",
        cfg::HOVER_MS,
        cfg::HOVER,
    ),
    f(
        K::Slider(200, 2000, 50, Fmt::Ms),
        "Cerrar al sacar el mouse tras",
        "Tiempo antes de cerrarse",
        cfg::CERRAR_MS,
    ),
    gr("Avisos"),
    f(
        K::Toggle,
        "Avisar cuando cambia la canción",
        "Abre el panel un momento",
        cfg::AVISAR,
    ),
    fd(
        K::Slider(10, 80, 1, Fmt::Seg),
        "Duración del aviso",
        "",
        cfg::AVISO_DS,
        cfg::AVISAR,
    ),
    f(
        K::Toggle,
        "Ocultar en pantalla completa / juegos",
        "",
        cfg::OCULTAR_FS,
    ),
    gr("Posición"),
    f(
        K::Toggle,
        "Isla siempre visible",
        "Muestra la píldora siempre",
        cfg::SIEMPRE,
    ),
    f(
        K::Centrar,
        "Volver la isla al centro",
        "Igual que el doble clic derecho",
        NA,
    ),
    gr(""),
    gr(""),
    gr(""),
];
static ATAJOS: [F; 11] = [
    gr("Teclado"),
    f(K::Toggle, "Activar atajos de teclado", "", cfg::ATAJOS),
    fd(
        K::Tecla,
        "Anterior",
        "Clic y pulsa la combinación",
        cfg::K1,
        cfg::ATAJOS,
    ),
    fd(
        K::Tecla,
        "Pausa / Play",
        "Clic y pulsa la combinación",
        cfg::K2,
        cfg::ATAJOS,
    ),
    fd(
        K::Tecla,
        "Siguiente",
        "Clic y pulsa la combinación",
        cfg::K3,
        cfg::ATAJOS,
    ),
    gr("Mouse"),
    f(
        K::Toggle,
        "Doble clic izquierdo abre Spotify",
        "",
        cfg::DBL_IZQ,
    ),
    f(
        K::Toggle,
        "Doble clic derecho vuelve al centro",
        "",
        cfg::DBL_DER,
    ),
    f(
        K::Toggle,
        "Mantener y arrastrar para mover",
        "",
        cfg::ARRASTRAR,
    ),
    gr(""),
    gr(""),
];
static SPOTIFY: [F; 7] = [
    gr("Cuenta"),
    f(K::Spotify, "Cuenta de Spotify", "", NA),
    gr("Panel"),
    f(K::Toggle, "Mostrar botón de me gusta", "", cfg::ME_GUSTA),
    f(K::Toggle, "Mostrar botón de lista", "", cfg::BTN_LISTA),
    f(
        K::Toggle,
        "Precargar la lista en segundo plano",
        "Así aparece al instante",
        cfg::PRECARGAR,
    ),
    gr(""),
];
static PESTANAS: [F; 6] = [
    gr("Pestañas"),
    f(
        K::Toggle,
        "Mostrar pestaña Sistema",
        "Reloj, CPU y RAM",
        cfg::SISTEMA,
    ),
    gr("Animación"),
    f(
        K::Seg(&["Suaves", "Rápidas", "Sin animación"]),
        "Animaciones",
        "Velocidad",
        cfg::ANIM,
    ),
    f(
        K::Seg(&["10 fps", "15 fps", "24 fps"]),
        "Ecualizador de la píldora",
        "Cuadros por segundo",
        cfg::EQ_FPS,
    ),
    gr(""),
];
static GENERAL: [F; 6] = [
    gr("Sistema"),
    f(
        K::Toggle,
        "Iniciar con Windows",
        "Abre la isla al encender el PC",
        cfg::INICIO,
    ),
    f(K::Info, "", "", NA),
    gr("Restablecer"),
    f(K::Reset, "Restablecer todo", "No desconecta Spotify", NA),
    gr(""),
];

fn filas(cat: usize) -> &'static [F] {
    let l: &'static [F] = match cat {
        0 => &APARIENCIA,
        1 => &COMPORTAMIENTO,
        2 => &ATAJOS,
        3 => &SPOTIFY,
        4 => &PESTANAS,
        _ => &GENERAL,
    };

    let mut n = l.len();
    while n > 0 && matches!(l[n - 1].k, K::Grupo) && l[n - 1].etq.is_empty() {
        n -= 1;
    }
    &l[..n]
}

fn altura(f: &F) -> f32 {
    match f.k {
        K::Grupo => 30.0,
        K::Color(_) => 90.0,
        K::Info => 56.0,
        _ => {
            if f.desc.is_empty() && !matches!(f.k, K::Spotify) {
                44.0
            } else {
                56.0
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Z {
    Cerrar,
    Cat(usize),
    Fila(usize),
    Seg(usize, usize),
    Color(usize, i32),
}
struct Zona {
    r: R,
    z: Z,
    clip: bool,
}

struct Op {
    hwnd: HWND,
    lienzo: Option<Lienzo>,
    cat: usize,
    scroll: f32,
    scroll_max: f32,
    hover: Option<Z>,
    zonas: Vec<Zona>,
    arrastra: Option<usize>,
    captura: Option<usize>,
    error: [bool; 3],
    reset_hasta: Option<Instant>,
    ram: f32,
    seguimiento: bool,
}

static mut OP: Option<Box<Op>> = None;
fn op() -> Option<&'static mut Op> {
    unsafe { (*std::ptr::addr_of_mut!(OP)).as_deref_mut() }
}
static mut CLASE: bool = false;

fn vv() -> C {
    let img = crate::st().actual.as_ref().and_then(|c| c.portada.clone());
    vivo(acento_de(img.as_deref()))
}

pub fn abrir(cat: usize) {
    unsafe {
        if let Some(o) = op() {
            if cat < CATS.len() {
                o.cat = cat;
                o.scroll = 0.0;
            }
            traer(o.hwnd);
            invalidar();
            return;
        }
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let nombre = w("IslaOpciones");
        if !CLASE {
            let wc = WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(proc_ventana),
                hInstance: hi.into(),
                lpszClassName: PCWSTR(nombre.as_ptr()),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            CLASE = true;
        }
        let s = escala_dpi();
        let (pw, ph) = ((W * s).round() as i32, (H * s).round() as i32);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let h = match CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(nombre.as_ptr()),
            PCWSTR(w("Opciones de la isla").as_ptr()),
            WS_POPUP,
            (sw - pw) / 2,
            ((sh - ph) / 2).max(0),
            pw,
            ph,
            None,
            None,
            Some(hi.into()),
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };
        let dwm = |a: i32, v: i32| {
            let _ = DwmSetWindowAttribute(
                h,
                DWMWINDOWATTRIBUTE(a),
                &v as *const i32 as *const c_void,
                4,
            );
        };
        dwm(33, 2);
        dwm(20, 1);
        dwm(34, 0x00605A5A);
        crate::panel::acrilico(h, crate::panel::color_vidrio(), crate::panel::alfa_vidrio());
        let mut o = Box::new(Op {
            hwnd: h,
            lienzo: Lienzo::nuevo(pw, ph),
            cat: if cat < CATS.len() { cat } else { 0 },
            scroll: 0.0,
            scroll_max: 0.0,
            hover: None,
            zonas: Vec::new(),
            arrastra: None,
            captura: None,
            error: [false; 3],
            reset_hasta: None,
            ram: 0.0,
            seguimiento: false,
        });
        o.ram = memoria_mb();
        cfg::poner(cfg::INICIO, inicio_existe() as i32);
        *std::ptr::addr_of_mut!(OP) = Some(o);
        SetTimer(Some(h), T_SEG, 2000, None);
        let _ = ShowWindow(h, SW_SHOW);
        traer(h);
    }
}

fn traer(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(h);
        if GetForegroundWindow() == h {
            let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }
}

fn cerrar() {
    if let Some(o) = op() {
        unsafe {
            let _ = DestroyWindow(o.hwnd);
        }
    }
}

pub fn invalidar() {
    if let Some(o) = op() {
        unsafe {
            let _ = InvalidateRect(Some(o.hwnd), None, false);
        }
    }
}
pub fn refrescar() {
    invalidar();
}

pub fn retintar() {
    if let Some(o) = op() {
        crate::panel::acrilico(
            o.hwnd,
            crate::panel::color_vidrio(),
            crate::panel::alfa_vidrio(),
        );
    }
}

fn memoria_mb() -> f32 {
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut pm = PROCESS_MEMORY_COUNTERS::default();
        pm.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pm, pm.cb).as_bool() {
            pm.WorkingSetSize as f32 / 1048576.0
        } else {
            0.0
        }
    }
}

pub fn nombre_vk(vk: u32) -> String {
    unsafe {
        let sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        let mut b = [0u16; 64];
        let n = GetKeyNameTextW((sc << 16) as i32, &mut b);
        if n > 0 {
            String::from_utf16_lossy(&b[..n as usize])
        } else {
            format!("Tecla {}", vk)
        }
    }
}

fn ruta_inicio() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join("Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Isla de musica.lnk")
}
fn inicio_existe() -> bool {
    ruta_inicio().exists()
}

fn inicio_poner(on: bool) {
    let ruta = ruta_inicio();
    if !on {
        let _ = std::fs::remove_file(&ruta);
        return;
    }
    let dir = crate::util::dir_exe();
    let exe = std::env::current_exe().unwrap_or_default();
    unsafe {
        let r: windows::core::Result<()> = (|| {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(w(&exe.to_string_lossy()).as_ptr()))?;
            link.SetWorkingDirectory(PCWSTR(w(&dir.to_string_lossy()).as_ptr()))?;
            link.SetDescription(PCWSTR(w("Isla de música").as_ptr()))?;
            let pf: IPersistFile = link.cast()?;
            pf.Save(PCWSTR(w(&ruta.to_string_lossy()).as_ptr()), true)
        })();
        if r.is_err() {
            crate::util::log("No se pudo crear el acceso directo de inicio");
        }
    }
}

pub fn aplicar(o: usize) {
    match o {
        cfg::TRANSP | cfg::VIDRIO => crate::panel::reaplicar_tinte(),
        cfg::ACENTO | cfg::PORTADA | cfg::ECUALIZADOR | cfg::EQ_FPS => {
            crate::pildora::redibujar();
            crate::panel::opciones_cambiaron();
        }
        cfg::TAM => {
            poner_mult([0.9, 1.0, 1.15][cfg::g(cfg::TAM) as usize % 3]);
            crate::colapsar();
            crate::actualizar_pildora();
            crate::pildora::redibujar();
            crate::panel::opciones_cambiaron();
        }
        cfg::SIEMPRE => crate::actualizar_pildora(),
        cfg::SISTEMA | cfg::ME_GUSTA | cfg::BTN_LISTA => crate::panel::opciones_cambiaron(),
        cfg::ATAJOS => {
            for i in 0..3 {
                let ok = crate::registrar_atajo(i);
                if let Some(p) = op() {
                    p.error[i] = !ok;
                }
            }
            crate::actualizar_bandeja();
        }
        cfg::INICIO => inicio_poner(cfg::b(cfg::INICIO)),
        _ => {}
    }
    if o != cfg::INICIO {
        crate::guardar_cfg();
    }
}

fn cambiar(o: usize, v: i32) {
    if cfg::g(o) == v {
        return;
    }
    cfg::poner(o, v);
    aplicar(o);
    invalidar();
}

fn restablecer() {
    cfg::defecto();
    crate::st().off = 0.0;
    for i in 0..cfg::N {
        if DEFS[i].clave.is_empty() && i != cfg::INICIO {
            continue;
        }
        aplicar(i);
    }
    crate::reposicionar();
    crate::guardar_cfg();
    if let Some(o) = op() {
        o.error = [false; 3];
        o.reset_hasta = None;
        o.scroll = 0.0;
    }
    retintar();
}

fn empezar_captura(i: usize) {
    if let Some(o) = op() {
        if o.captura.is_some() {
            return;
        }
        o.captura = Some(i);
        o.error = [false; 3];
        crate::pausar_atajos(true);
    }
}

fn terminar_captura(nuevo: Option<i32>) {
    let o = match op() {
        Some(o) => o,
        None => return,
    };
    let i = match o.captura.take() {
        Some(i) => i,
        None => return,
    };
    let viejo = cfg::g(cfg::K1 + i);
    if let Some(c) = nuevo {
        cfg::poner(cfg::K1 + i, c);
    }

    for j in (0..3).filter(|&j| j != i).chain(std::iter::once(i)) {
        let ok = crate::registrar_atajo(j);
        if j == i && nuevo.is_some() && !ok {
            cfg::poner(cfg::K1 + i, viejo);
            crate::registrar_atajo(j);
            o.error[i] = true;
        }
    }
    crate::guardar_cfg();
    crate::actualizar_bandeja();
    invalidar();
}

fn tecla_abajo(vk: u32) -> bool {
    unsafe {
        let o = match op() {
            Some(o) => o,
            None => return false,
        };
        if o.captura.is_none() {
            if vk == VK_ESCAPE.0 as u32 {
                cerrar();
                return true;
            }
            return false;
        }
        let ks = |k: VIRTUAL_KEY| (GetKeyState(k.0 as i32) as u16 & 0x8000) != 0;
        match VIRTUAL_KEY(vk as u16) {
            VK_ESCAPE => terminar_captura(None),
            VK_BACK => terminar_captura(Some(0)),
            VK_SHIFT | VK_CONTROL | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL
            | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL => {}
            _ => {
                let mut m = 0i32;
                if ks(VK_MENU) {
                    m |= 1;
                }
                if ks(VK_CONTROL) {
                    m |= 2;
                }
                if ks(VK_SHIFT) {
                    m |= 4;
                }
                if ks(VK_LWIN) || ks(VK_RWIN) {
                    m |= 8;
                }
                terminar_captura(Some((m << 16) | vk as i32));
            }
        }
        true
    }
}

fn al(a: u8, on: bool) -> u8 {
    if on {
        a
    } else {
        (a as f32 * 0.38) as u8
    }
}

fn tx(
    g: *mut GpGraphics,
    t: &str,
    px: f32,
    semi: bool,
    c: C,
    x: f32,
    cy: f32,
    ancho: f32,
    der: bool,
    centro: bool,
) {
    let fam = if semi {
        "Segoe UI Semibold"
    } else {
        "Segoe UI"
    };
    texto(
        g,
        t,
        fuente(fam, px),
        c,
        r(x, cy - px * 0.68, ancho, px * 1.4),
        der,
        centro,
    );
}

fn fmt(v: i32, f: Fmt) -> String {
    match f {
        Fmt::Pct => format!("{} %", v),
        Fmt::Ms => format!("{} ms", v),
        Fmt::Seg => format!("{} s", decimal(v as f64 / 10.0, 1)),
    }
}

fn dibujar(g: *mut GpGraphics) {
    let o = match op() {
        Some(o) => o,
        None => return,
    };
    o.zonas.clear();
    let vv = vv();
    let gris = argb(150, 255, 255, 255);
    let hov = o.hover;

    tx(
        g, "Opciones", 17.0, true, BLANCO, 24.0, 26.0, 300.0, false, false,
    );
    let cr = r(W - 12.0 - 36.0, 10.0, 36.0, 32.0);
    if hov == Some(Z::Cerrar) {
        rellenar(g, cr, 9.0, argb(40, 255, 255, 255));
    }
    glifo(
        g,
        "\u{E8BB}",
        cr,
        12.0,
        argb(
            if hov == Some(Z::Cerrar) { 255 } else { 190 },
            255,
            255,
            255,
        ),
    );
    o.zonas.push(Zona {
        r: cr,
        z: Z::Cerrar,
        clip: false,
    });

    for (i, (nombre, gl)) in CATS.iter().enumerate() {
        let rc = r(12.0, 58.0 + i as f32 * 42.0, 170.0, 38.0);
        let sel = i == o.cat;
        let h = hov == Some(Z::Cat(i));
        if sel {
            rellenar(g, rc, 10.0, argb(46, 255, 255, 255));
        } else if h {
            rellenar(g, rc, 10.0, argb(22, 255, 255, 255));
        }
        if sel {
            rellenar(g, r(rc.x + 3.0, rc.y + 11.0, 3.0, 16.0), 1.5, vv);
        }
        glifo(
            g,
            gl,
            r(rc.x + 10.0, rc.y, 24.0, rc.h),
            15.0,
            argb(if sel || h { 255 } else { 175 }, 255, 255, 255),
        );
        tx(
            g,
            nombre,
            12.5,
            sel,
            argb(if sel || h { 255 } else { 205 }, 255, 255, 255),
            rc.x + 40.0,
            rc.y + rc.h / 2.0,
            rc.w - 42.0,
            false,
            false,
        );
        o.zonas.push(Zona {
            r: rc,
            z: Z::Cat(i),
            clip: false,
        });
    }
    linea(g, 190.0, 60.0, 190.0, 444.0, argb(26, 255, 255, 255), 1.0);

    let lista = filas(o.cat);
    let mut pos: Vec<f32> = Vec::with_capacity(lista.len());
    let mut tarjetas: Vec<(f32, f32)> = Vec::new();
    let mut y = 2.0f32;
    let mut ini: Option<f32> = None;
    for fl in lista.iter() {
        if matches!(fl.k, K::Grupo) {
            if let Some(s) = ini.take() {
                tarjetas.push((s, y));
                y += 8.0;
            }
            pos.push(y);
            y += altura(fl);
            ini = Some(y);
        } else {
            pos.push(y);
            y += altura(fl);
        }
    }
    if let Some(s) = ini.take() {
        tarjetas.push((s, y));
        y += 10.0;
    }
    o.scroll_max = (y - AREA_H).max(0.0);
    o.scroll = o.scroll.clamp(0.0, o.scroll_max);
    let sc = o.scroll;

    let est = guardar(g);
    clip_rect(g, r(CX - 8.0, AREA_Y, CW + 16.0, AREA_H));
    for (a, b) in &tarjetas {
        let rc = r(CX, AREA_Y + a - sc, CW, b - a);
        let t = redondeado(rc, 12.0);
        rellenar_trazado(g, &t, argb(17, 255, 255, 255));
        borde(g, &t, argb(16, 255, 255, 255), 1.0);
    }
    let area = r(0.0, AREA_Y, W, AREA_H);
    let ix = CX + 16.0;
    let rx = CX + CW - 16.0;
    let mut primera = true;
    for (i, fl) in lista.iter().enumerate() {
        let (rh, ry) = (altura(fl), AREA_Y + pos[i] - sc);
        if matches!(fl.k, K::Grupo) {
            primera = true;
            if !fl.etq.is_empty() && ry + rh > AREA_Y && ry < AREA_Y + AREA_H {
                tx(
                    g,
                    fl.etq,
                    12.0,
                    true,
                    gris,
                    CX + 6.0,
                    ry + 17.0,
                    300.0,
                    false,
                    false,
                );
            }
            continue;
        }
        let fila = r(CX, ry, CW, rh);
        let visible = ry + rh > AREA_Y && ry < AREA_Y + AREA_H;
        if !primera && visible {
            linea(
                g,
                CX + 14.0,
                ry,
                CX + CW - 14.0,
                ry,
                argb(14, 255, 255, 255),
                1.0,
            );
        }
        primera = false;
        if !visible {
            continue;
        }
        let on = fl.dep == NA || cfg::b(fl.dep);
        let cy = ry + rh / 2.0;
        let hz = hov == Some(Z::Fila(i)) && on;
        let mut desc_c = gris;
        let mut desc = fl.desc.to_string();
        let mut etq = fl.etq.to_string();
        let ancho_etq = |ctrl: f32| (rx - ctrl - 12.0) - ix;

        match fl.k {
            K::Toggle => {
                let v = cfg::b(fl.o);
                if hz {
                    rellenar(g, fila.infla(0.0), 12.0, argb(9, 255, 255, 255));
                }
                tx_etq(g, &etq, &desc, desc_c, ix, ry, rh, ancho_etq(44.0), on);
                let t = r(rx - 40.0, cy - 11.0, 40.0, 22.0);
                if v {
                    rellenar(g, t, 11.0, vv.alfa(al(255, on)));
                } else {
                    rellenar(
                        g,
                        t,
                        11.0,
                        argb(al(if hz { 70 } else { 52 }, on), 255, 255, 255),
                    );
                }
                let d = if hz { 18.0 } else { 16.0 };
                let kx = if v {
                    t.der() - 11.0 - d / 2.0
                } else {
                    t.x + 11.0 - d / 2.0
                };
                elipse(
                    g,
                    r(kx, cy - d / 2.0, d, d),
                    if v {
                        argb(al(255, on), 255, 255, 255)
                    } else {
                        argb(al(215, on), 255, 255, 255)
                    },
                );
                if on {
                    o.zonas.push(Zona {
                        r: fila,
                        z: Z::Fila(i),
                        clip: true,
                    });
                }
            }
            K::Slider(min, max, _, fm) => {
                let v = cfg::g(fl.o);
                if fl.etq == "Duración del aviso" {
                    desc.clear();
                }
                tx_etq(g, &etq, &desc, desc_c, ix, ry, rh, ancho_etq(190.0), on);
                let vw = 56.0;
                let pista = r(rx - vw - 12.0 - 118.0, cy - 2.5, 118.0, 5.0);
                let frac = (v - min) as f32 / (max - min) as f32;
                let h = hz || o.arrastra == Some(i);
                barra(g, pista, frac, vv.alfa(al(255, on)), on, h);
                tx(
                    g,
                    &fmt(v, fm),
                    12.5,
                    false,
                    argb(al(190, on), 255, 255, 255),
                    rx - vw,
                    cy,
                    vw,
                    true,
                    false,
                );
                if on {
                    o.zonas.push(Zona {
                        r: r(pista.x - 6.0, cy - 14.0, pista.w + 12.0, 28.0),
                        z: Z::Fila(i),
                        clip: true,
                    });
                }
            }
            K::Seg(ops) => {
                let v = cfg::g(fl.o) as usize;
                tx_etq(g, &etq, &desc, desc_c, ix, ry, rh, ancho_etq(220.0), on);
                let anchos: Vec<f32> = ops
                    .iter()
                    .map(|s| (s.chars().count() as f32 * 7.0 + 26.0).max(58.0))
                    .collect();
                let tot = anchos.iter().sum::<f32>() + 6.0;
                let cont = r(rx - tot, cy - 16.0, tot, 32.0);
                rellenar(g, cont, 16.0, argb(24, 255, 255, 255));
                let mut sx = cont.x + 3.0;
                for (k, nom) in ops.iter().enumerate() {
                    let sr = r(sx, cont.y + 3.0, anchos[k], 26.0);
                    sx += anchos[k];
                    let sel = k == v;
                    let h = hov == Some(Z::Seg(i, k));
                    if sel {
                        rellenar(g, sr, 13.0, argb(72, 255, 255, 255));
                    } else if h {
                        rellenar(g, sr, 13.0, argb(26, 255, 255, 255));
                    }
                    tx(
                        g,
                        nom,
                        12.5,
                        sel,
                        argb(if sel || h { 255 } else { 185 }, 255, 255, 255),
                        sr.x,
                        sr.y + 13.0,
                        sr.w,
                        false,
                        true,
                    );
                    o.zonas.push(Zona {
                        r: sr,
                        z: Z::Seg(i, k),
                        clip: true,
                    });
                }
            }
            K::Color(vidrio) => {
                let v = cfg::g(fl.o);
                tx_etq(g, &etq, &desc, desc_c, ix, ry, 56.0, 250.0, on);
                let nombre = if v < 0 {
                    "Automático"
                } else if vidrio {
                    cfg::VIDRIOS[v as usize].0
                } else {
                    cfg::ACENTOS[v as usize].0
                };
                tx(
                    g,
                    nombre,
                    12.0,
                    false,
                    gris,
                    rx - 130.0,
                    ry + 20.0,
                    130.0,
                    true,
                    false,
                );
                let sy = ry + 52.0;
                let auto = r(ix, sy, 112.0, 26.0);
                let sel = v < 0;
                let h = hov == Some(Z::Color(i, -1));
                rellenar(
                    g,
                    auto,
                    13.0,
                    argb(
                        if sel {
                            72
                        } else if h {
                            40
                        } else {
                            24
                        },
                        255,
                        255,
                        255,
                    ),
                );
                tx(
                    g,
                    "Auto (carátula)",
                    12.0,
                    sel,
                    argb(if sel || h { 255 } else { 200 }, 255, 255, 255),
                    auto.x,
                    auto.y + 13.0,
                    auto.w,
                    false,
                    true,
                );
                o.zonas.push(Zona {
                    r: auto,
                    z: Z::Color(i, -1),
                    clip: true,
                });
                let n = if vidrio {
                    cfg::VIDRIOS.len()
                } else {
                    cfg::ACENTOS.len()
                };
                for k in 0..n {
                    let col = if vidrio {
                        cfg::VIDRIOS[k].1
                    } else {
                        cfg::ACENTOS[k].1
                    };
                    let cr = r(ix + 124.0 + k as f32 * 33.0, sy + 1.0, 24.0, 24.0);
                    let sel = v == k as i32;
                    let h = hov == Some(Z::Color(i, k as i32));
                    if sel {
                        elipse(g, cr.infla(3.5), argb(235, 255, 255, 255));
                        elipse(g, cr.infla(1.8), rgb(30, 30, 34));
                    } else if h {
                        elipse(g, cr.infla(2.5), argb(110, 255, 255, 255));
                    }
                    elipse(g, cr, col);
                    if vidrio {
                        let t = redondeado(r(cr.x, cr.y, cr.w, cr.h), 12.0);
                        borde(g, &t, argb(70, 255, 255, 255), 1.0);
                    }
                    o.zonas.push(Zona {
                        r: cr.infla(3.0),
                        z: Z::Color(i, k as i32),
                        clip: true,
                    });
                }
            }
            K::Tecla => {
                let idx = fl.o - cfg::K1;
                let cap = o.captura == Some(idx);
                if o.error[idx] {
                    desc = "Esa tecla ya la usa otro programa".into();
                    desc_c = rgb(255, 110, 110);
                }
                if cap {
                    desc = "Esc cancela · Retroceso la quita".into();
                }
                tx_etq(g, &etq, &desc, desc_c, ix, ry, rh, ancho_etq(150.0), on);
                let kb = r(rx - 138.0, cy - 15.0, 138.0, 30.0);
                let h = hz || cap;
                rellenar(
                    g,
                    kb,
                    9.0,
                    argb(al(if h { 34 } else { 22 }, on), 255, 255, 255),
                );
                let t = redondeado(kb, 9.0);
                borde(
                    g,
                    &t,
                    if cap {
                        vv
                    } else {
                        argb(al(60, on), 255, 255, 255)
                    },
                    if cap { 1.6 } else { 1.0 },
                );
                let txt = if cap {
                    "Pulsa una tecla…".to_string()
                } else {
                    cfg::nombre_tecla(cfg::g(fl.o))
                };
                tx(
                    g,
                    &txt,
                    12.5,
                    !cap,
                    argb(al(if cap { 235 } else { 255 }, on), 255, 255, 255),
                    kb.x,
                    cy,
                    kb.w,
                    false,
                    true,
                );
                if on {
                    o.zonas.push(Zona {
                        r: kb,
                        z: Z::Fila(i),
                        clip: true,
                    });
                }
            }
            K::Centrar | K::Reset | K::Spotify => {
                let mut texto_b = match fl.k {
                    K::Centrar => "Centrar",
                    K::Reset => "Restablecer",
                    _ => "",
                }
                .to_string();
                let mut peligro = false;
                match fl.k {
                    K::Reset => {
                        if o.reset_hasta.is_some() {
                            texto_b = "¿Seguro? Pulsa de nuevo".into();
                            peligro = true;
                        }
                    }
                    K::Spotify => {
                        let con = crate::spotify::conectado();
                        texto_b = if con {
                            "Desconectar".into()
                        } else {
                            "Conectar…".into()
                        };
                        desc = if con {
                            "Conectado".into()
                        } else {
                            "No conectado".into()
                        };
                        desc_c = if con {
                            rgb(30, 215, 96)
                        } else {
                            argb(170, 255, 255, 255)
                        };
                        etq = "Cuenta de Spotify".into();
                    }
                    _ => {}
                }
                let bw = (texto_b.chars().count() as f32 * 7.4 + 30.0).max(88.0);
                let br = r(rx - bw, cy - 15.0, bw, 30.0);
                tx_etq(g, &etq, &desc, desc_c, ix, ry, rh, ancho_etq(bw), on);
                let h = hov == Some(Z::Fila(i));
                let fondo = if peligro {
                    argb(if h { 230 } else { 200 }, 200, 60, 60)
                } else {
                    argb(if h { 70 } else { 40 }, 255, 255, 255)
                };
                rellenar(g, br, 15.0, fondo);
                tx(g, &texto_b, 12.5, true, BLANCO, br.x, cy, br.w, false, true);
                o.zonas.push(Zona {
                    r: br,
                    z: Z::Fila(i),
                    clip: true,
                });
            }
            K::Info => {
                tx(
                    g,
                    "Isla de música · Rust",
                    13.5,
                    false,
                    BLANCO,
                    ix,
                    ry + 19.0,
                    300.0,
                    false,
                    false,
                );
                tx(
                    g,
                    &format!("Memoria en uso: {} MB", decimal(o.ram as f64, 1)),
                    11.5,
                    false,
                    gris,
                    ix,
                    ry + 38.0,
                    300.0,
                    false,
                    false,
                );
            }
            K::Grupo => {}
        }
    }
    restaurar(g, est);

    if o.scroll_max > 0.0 {
        let total = AREA_H + o.scroll_max;
        let hh = (AREA_H * AREA_H / total).max(26.0);
        let yy = AREA_Y + (AREA_H - hh) * (o.scroll / o.scroll_max);
        rellenar(g, r(W - 9.0, yy, 3.0, hh), 1.5, argb(80, 255, 255, 255));
    }
    let _ = area;
}

fn tx_etq(
    g: *mut GpGraphics,
    etq: &str,
    desc: &str,
    desc_c: C,
    x: f32,
    ry: f32,
    rh: f32,
    ancho: f32,
    on: bool,
) {
    if desc.is_empty() {
        tx(
            g,
            etq,
            13.5,
            false,
            argb(al(255, on), 255, 255, 255),
            x,
            ry + rh / 2.0,
            ancho,
            false,
            false,
        );
    } else {
        tx(
            g,
            etq,
            13.5,
            false,
            argb(al(255, on), 255, 255, 255),
            x,
            ry + rh / 2.0 - 9.0,
            ancho,
            false,
            false,
        );
        tx(
            g,
            desc,
            11.5,
            false,
            if on {
                desc_c
            } else {
                argb((desc_c.a as f32 * 0.5) as u8, desc_c.r, desc_c.g, desc_c.b)
            },
            x,
            ry + rh / 2.0 + 10.0,
            ancho,
            false,
            false,
        );
    }
}

fn zona_en(x: f32, y: f32) -> Option<Z> {
    let o = op()?;
    let en_area = y >= AREA_Y && y < AREA_Y + AREA_H;
    o.zonas
        .iter()
        .rev()
        .find(|z| z.r.contiene(x, y) && (!z.clip || en_area))
        .map(|z| z.z)
}

fn logico(lp: LPARAM) -> (f32, f32) {
    let s = escala_dpi();
    (
        ((lp.0 & 0xFFFF) as i16 as f32) / s,
        (((lp.0 >> 16) & 0xFFFF) as i16 as f32) / s,
    )
}

fn valor_slider(i: usize, x: f32) {
    let o = match op() {
        Some(o) => o,
        None => return,
    };
    let fl = &filas(o.cat)[i];
    if let K::Slider(min, max, paso, _) = fl.k {
        let rc = match o.zonas.iter().find(|z| z.z == Z::Fila(i)) {
            Some(z) => z.r,
            None => return,
        };
        let frac = ((x - (rc.x + 6.0)) / (rc.w - 12.0)).clamp(0.0, 1.0);
        let v = min as f32 + frac * (max - min) as f32;
        let v = (((v / paso as f32).round() as i32) * paso).clamp(min, max);
        cambiar(fl.o, v);
    }
}

fn al_presionar(x: f32, y: f32) {
    let o = match op() {
        Some(o) => o,
        None => return,
    };
    if o.captura.is_some() {
        terminar_captura(None);
    }
    let z = match zona_en(x, y) {
        Some(z) => z,
        None => return,
    };
    match z {
        Z::Cerrar => cerrar(),
        Z::Cat(i) => {
            o.cat = i;
            o.scroll = 0.0;
            o.error = [false; 3];
            o.reset_hasta = None;
            invalidar();
        }
        Z::Seg(i, k) => {
            let fl = &filas(o.cat)[i];
            cambiar(fl.o, k as i32);
        }
        Z::Color(i, k) => {
            let fl = &filas(o.cat)[i];
            cambiar(fl.o, k);
        }
        Z::Fila(i) => {
            let fl = &filas(o.cat)[i];
            match fl.k {
                K::Toggle => cambiar(fl.o, !cfg::b(fl.o) as i32),
                K::Slider(..) => {
                    o.arrastra = Some(i);
                    unsafe {
                        SetCapture(o.hwnd);
                    }
                    valor_slider(i, x);
                }
                K::Tecla => {
                    empezar_captura(fl.o - cfg::K1);
                    invalidar();
                }
                K::Centrar => crate::arrastre::volver_centro(),
                K::Spotify => {
                    if crate::spotify::conectado() {
                        crate::spotify::desconectar();
                        invalidar();
                    } else {
                        crate::abrir_conexion();
                    }
                }
                K::Reset => {
                    if o.reset_hasta.is_some() {
                        restablecer();
                        unsafe {
                            let _ = KillTimer(Some(o.hwnd), T_RESET);
                        }
                    } else {
                        o.reset_hasta = Some(Instant::now());
                        unsafe {
                            SetTimer(Some(o.hwnd), T_RESET, 3000, None);
                        }
                    }
                    invalidar();
                }
                _ => {}
            }
        }
    }
}

fn al_mover(x: f32, y: f32) {
    let o = match op() {
        Some(o) => o,
        None => return,
    };
    if let Some(i) = o.arrastra {
        valor_slider(i, x);
        return;
    }
    if !o.seguimiento {
        o.seguimiento = true;
        let mut te = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: o.hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut te);
        }
    }
    let z = zona_en(x, y);
    if z != o.hover {
        o.hover = z;
        invalidar();
    }
}

unsafe extern "system" fn proc_ventana(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            if let Some(o) = op() {
                if let Some(l) = &o.lienzo {
                    l.limpiar();
                    l.preparar(false, 0.0, 0.0);
                    let s = escala_dpi();
                    windows::Win32::Graphics::GdiPlus::GdipScaleWorldTransform(
                        l.g,
                        s,
                        s,
                        windows::Win32::Graphics::GdiPlus::MatrixOrderPrepend,
                    );
                    dibujar(l.g);
                    if let Some(l) = &o.lienzo {
                        let _ = BitBlt(hdc, 0, 0, l.w, l.h, Some(l.dc), 0, 0, SRCCOPY);
                    }
                }
            }
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lp.0 & 0xFFFF) as i16 as i32,
                y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = ScreenToClient(h, &mut pt);
            let s = escala_dpi();
            let (x, y) = (pt.x as f32 / s, pt.y as f32 / s);
            if y >= 0.0 && y < 50.0 && x < W - 52.0 && x >= 0.0 {
                return LRESULT(2);
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_MOUSEMOVE => {
            let (x, y) = logico(lp);
            al_mover(x, y);
            LRESULT(0)
        }
        0x02A3 => {
            if let Some(o) = op() {
                o.seguimiento = false;
                if o.hover.is_some() && o.arrastra.is_none() {
                    o.hover = None;
                    invalidar();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = logico(lp);
            al_presionar(x, y);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(o) = op() {
                if o.arrastra.take().is_some() {
                    let _ = ReleaseCapture();
                    invalidar();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(o) = op() {
                let d = ((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                o.scroll = (o.scroll - d * 48.0).clamp(0.0, o.scroll_max);
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = ScreenToClient(h, &mut pt);
                let s = escala_dpi();
                o.hover = zona_en(pt.x as f32 / s, pt.y as f32 / s);
                invalidar();
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if tecla_abajo(wp.0 as u32) {
                LRESULT(0)
            } else {
                DefWindowProcW(h, m, wp, lp)
            }
        }
        WM_CHAR | WM_SYSCHAR => LRESULT(0),
        WM_SETCURSOR => {
            if (lp.0 & 0xFFFF) as u32 == 1 {
                let mano = op().map_or(false, |o| o.hover.is_some());
                if let Ok(c) = LoadCursorW(None, if mano { IDC_HAND } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_TIMER => {
            if let Some(o) = op() {
                if wp.0 == T_SEG {
                    o.ram = memoria_mb();
                    if o.cat == 5 || o.cat == 3 {
                        invalidar();
                    }
                } else if wp.0 == T_RESET {
                    let _ = KillTimer(Some(h), T_RESET);
                    o.reset_hasta = None;
                    invalidar();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(1),
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            if op().map_or(false, |o| o.captura.is_some()) {
                terminar_captura(None);
            }
            let _ = KillTimer(Some(h), T_SEG);
            let _ = KillTimer(Some(h), T_RESET);
            *std::ptr::addr_of_mut!(OP) = None;
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
