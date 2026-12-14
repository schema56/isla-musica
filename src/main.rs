#![windows_subsystem = "windows"]

mod arrastre;
mod audio;
mod cfg;
mod conexion;
mod gfx;
mod media;
mod medir;
mod opciones;
mod panel;
mod pildora;
mod ritmo;
mod spotify;
mod util;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use gfx::w;
use media::{Cmd, InfoCancion, Post};
use util::*;

pub struct Estado {
    pub hwnd: HWND,
    pub actual: Option<InfoCancion>,
    pub pil: pildora::Pildora,
    pub pan: panel::Panel,
    pub dlg: conexion::Dialogo,
    pub off: f32,
    pantalla_completa: bool,
    leyendo: bool,
    avisar_cambio: bool,
    segunda_lectura: bool,
    ticks_vigilar: i32,
    leer_on: bool,
    prueba: bool,
    tx: Option<Sender<Cmd>>,
    wm_barra_tareas: u32,
}

static mut ESTADO: *mut Estado = std::ptr::null_mut();
pub fn st() -> &'static mut Estado {
    unsafe { &mut *ESTADO }
}

const T_LEER: usize = 1;
const T_TEMPORAL: usize = 2;
const T_VIGILAR: usize = 3;
const T_PROBAR1: usize = 4;
const T_PROBAR2: usize = 5;
const T_RECORTE: usize = 6;
const WM_TRAY: u32 = WM_APP + 2;
const ID_SIEMPRE: usize = 1;
const ID_SPOTIFY: usize = 2;
const ID_SALIR: usize = 3;
const ID_OPCIONES: usize = 4;

static SINCRONIZANDO: AtomicBool = AtomicBool::new(false);

pub fn guardar_cfg() {
    cfg::guardar(st().off);
}

static mut ATAJO_OK: [bool; 3] = [false; 3];
pub fn quitar_atajo(i: usize) {
    unsafe {
        let ok = &mut *std::ptr::addr_of_mut!(ATAJO_OK);
        if ok[i] {
            let _ = UnregisterHotKey(Some(st().hwnd), i as i32 + 1);
            ok[i] = false;
        }
    }
}

pub fn registrar_atajo(i: usize) -> bool {
    quitar_atajo(i);
    if !cfg::b(cfg::ATAJOS) {
        return true;
    }
    let code = cfg::g(cfg::K1 + i);
    if code == 0 {
        return true;
    }
    let r = unsafe {
        RegisterHotKey(
            Some(st().hwnd),
            i as i32 + 1,
            HOT_KEY_MODIFIERS(cfg::mods(code)) | MOD_NOREPEAT,
            cfg::vk(code),
        )
    };
    let ok = r.is_ok();
    unsafe {
        (*std::ptr::addr_of_mut!(ATAJO_OK))[i] = ok;
    }
    ok
}
pub fn pausar_atajos(pausa: bool) {
    for i in 0..3 {
        if pausa {
            quitar_atajo(i);
        } else {
            registrar_atajo(i);
        }
    }
}

pub fn reposicionar() {
    pildora::reposicionar();
    panel::reposicionar();
}

fn main() {
    std::panic::set_hook(Box::new(|i| log(&format!("Error: {}", i))));
    unsafe {
        let nombre = w("Global\\IslaMusicaInstancia");
        let _mutex = match CreateMutexW(None, true, PCWSTR(nombre.as_ptr())) {
            Ok(m) => m,
            Err(_) => return,
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let args: Vec<String> = std::env::args().collect();
        let prueba = args.iter().any(|a| a == "-prueba");
        if args.iter().any(|a| a == "-medir") {
            medir::ON.store(true, Ordering::Relaxed);
        }
        let conectar = args.iter().any(|a| a == "-conectar");
        let probar_lista = args.iter().any(|a| a == "-probarlista");

        let _ = SetProcessDPIAware();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        gfx::iniciar();

        let off = cfg::cargar();
        gfx::poner_mult([0.9, 1.0, 1.15][cfg::g(cfg::TAM) as usize % 3]);
        let abrir_opc = args.iter().find_map(|a| {
            if a == "-opciones" {
                Some(usize::MAX)
            } else {
                a.strip_prefix("-opciones=")
                    .and_then(|n| n.parse::<usize>().ok())
            }
        });
        let e = Box::new(Estado {
            hwnd: HWND::default(),
            actual: None,
            pil: pildora::Pildora::nuevo(),
            pan: panel::Panel::nuevo(),
            dlg: conexion::Dialogo::nuevo(),
            off,
            pantalla_completa: false,
            leyendo: false,
            avisar_cambio: false,
            segunda_lectura: false,
            ticks_vigilar: 0,
            leer_on: false,
            prueba,
            tx: None,
            wm_barra_tareas: RegisterWindowMessageW(windows::core::w!("TaskbarCreated")),
        });
        ESTADO = Box::into_raw(e);
        spotify::cargar();

        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let clase = w("IslaPrincipal");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_principal),
            hInstance: hi.into(),
            lpszClassName: PCWSTR(clase.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(clase.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hi.into()),
            None,
        )
        .unwrap();
        st().hwnd = h;
        HWND_MAIN.store(h.0 as isize, Ordering::SeqCst);

        pildora::crear();
        panel::crear();

        let mut errores = String::new();
        for i in 0..3 {
            if !registrar_atajo(i) {
                errores.push_str(&format!("{} ", cfg::nombre_tecla(cfg::g(cfg::K1 + i))));
            }
        }
        poner_bandeja(true);
        if !errores.is_empty() {
            globo(
                "Isla de música",
                &format!(
                    "No se pudo registrar: {}(otro programa ya las usa)",
                    errores
                ),
            );
        }

        st().tx = Some(media::iniciar());
        SetTimer(Some(h), T_RECORTE, 8000, None);
        SetTimer(Some(h), T_VIGILAR, 1000, None);
        if conectar {
            abrir_conexion();
        }
        if let Some(n) = abrir_opc {
            opciones::abrir(n);
        }
        if probar_lista {
            SetTimer(Some(h), T_PROBAR1, 1500, None);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let dlg = st().dlg.hwnd;
            if !dlg.0.is_null() && IsDialogMessageW(dlg, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn datos_bandeja() -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = st().hwnd;
    nid.uID = 1;
    nid
}

fn copiar_u16(dst: &mut [u16], s: &str) {
    let v: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..v.len()].copy_from_slice(&v);
    dst[v.len()] = 0;
}

fn texto_bandeja() -> String {
    if !cfg::b(cfg::ATAJOS) {
        return "Isla de música".into();
    }
    let partes: Vec<String> = ["anterior", "pausa", "siguiente"]
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let c = cfg::g(cfg::K1 + i);
            if c == 0 {
                None
            } else {
                Some(format!("{} {}", cfg::nombre_tecla(c), n))
            }
        })
        .collect();
    if partes.is_empty() {
        "Isla de música".into()
    } else {
        format!("Isla de música: {}", partes.join(" | "))
    }
}

pub fn actualizar_bandeja() {
    poner_bandeja(false);
}

fn poner_bandeja(nuevo: bool) {
    unsafe {
        let mut nid = datos_bandeja();
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = gfx::crear_icono();
        copiar_u16(&mut nid.szTip, &texto_bandeja());
        let _ = Shell_NotifyIconW(if nuevo { NIM_ADD } else { NIM_MODIFY }, &nid);
        if let Some(i) = Some(nid.hIcon) {
            let _ = DestroyIcon(i);
        }
    }
}

fn globo(titulo: &str, texto: &str) {
    unsafe {
        let mut nid = datos_bandeja();
        nid.uFlags = NIF_INFO;
        copiar_u16(&mut nid.szInfoTitle, titulo);
        copiar_u16(&mut nid.szInfo, texto);
        nid.dwInfoFlags = NIIF_WARNING;
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn menu_bandeja() {
    unsafe {
        let hwnd = st().hwnd;
        let menu = CreatePopupMenu().unwrap();
        let t0 = w("Opciones…");
        let t1 = w("Isla siempre visible");
        let t2 = w(if spotify::conectado() {
            "Desconectar Spotify"
        } else {
            "Conectar Spotify…"
        });
        let t3 = w("Salir");
        let _ = AppendMenuW(menu, MF_STRING, ID_OPCIONES, PCWSTR(t0.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            menu,
            MF_STRING
                | if cfg::b(cfg::SIEMPRE) {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            ID_SIEMPRE,
            PCWSTR(t1.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_STRING, ID_SPOTIFY, PCWSTR(t2.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_SALIR, PCWSTR(t3.as_ptr()));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match cmd.0 as usize {
            ID_SIEMPRE => {
                cfg::poner(cfg::SIEMPRE, !cfg::b(cfg::SIEMPRE) as i32);
                guardar_cfg();
                actualizar_pildora();
                opciones::refrescar();
            }
            ID_OPCIONES => abrir_opciones(),
            ID_SPOTIFY => {
                if spotify::conectado() {
                    spotify::desconectar();
                } else {
                    abrir_conexion();
                }
            }
            ID_SALIR => salir(),
            _ => {}
        }
    }
}

pub fn abrir_opciones() {
    colapsar();
    opciones::abrir(usize::MAX);
}

fn salir() {
    unsafe {
        let hwnd = st().hwnd;
        for i in 0..3 {
            quitar_atajo(i);
        }
        let _ = hwnd;
        let nid = datos_bandeja();
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        PostQuitMessage(0);
    }
}

fn programar(ms: u32, avisar: bool) {
    let e = st();
    if avisar {
        e.avisar_cambio = true;
    }
    e.leer_on = true;
    unsafe {
        SetTimer(Some(e.hwnd), T_LEER, ms, None);
    }
}

fn refrescar(post: Post) -> bool {
    let e = st();
    if e.leyendo {
        return false;
    }
    e.leyendo = true;
    let previa = e.actual.as_ref().map(|c| (c.clave(), c.portada.clone()));
    if let Some(tx) = &e.tx {
        let _ = tx.send(Cmd::Leer { previa, post });
    }
    true
}

fn al_leer() {
    let e = st();
    unsafe {
        let _ = KillTimer(Some(e.hwnd), T_LEER);
    }
    e.leer_on = false;
    let avisar = e.avisar_cambio;
    e.avisar_cambio = false;
    if !refrescar(Post::AlLeer { avisar }) {
        despues_de_leer(avisar, false);
    }
}

fn despues_de_leer(avisar: bool, cambio: bool) {
    let e = st();

    if avisar
        && cfg::b(cfg::AVISAR)
        && cambio
        && e.actual.as_ref().map_or(false, |c| !c.titulo.is_empty())
        && !e.pan.abierto
        && !bloquear_aperturas()
    {
        expandir(false, cfg::g(cfg::AVISO_DS) as u32 * 100);
    }
    if e.segunda_lectura {
        e.segunda_lectura = false;
        programar(900, false);
    }
    sincronizar_spotify(cambio);
}

fn media_leida(info: Option<InfoCancion>, post: Post) {
    let e = st();
    e.leyendo = false;
    let cambio = match (&info, &e.actual) {
        (None, None) => false,
        (Some(a), Some(b)) => a.clave() != b.clave(),
        _ => true,
    };
    e.actual = info;
    panel::poner();
    actualizar_pildora();
    match post {
        Post::AlLeer { avisar } => despues_de_leer(avisar, cambio),
        Post::Inicio => {
            if !bloquear_aperturas() {
                let ms = if e.prueba { 6000 } else { 2500 };
                expandir(false, ms);
            }
        }
        Post::Ninguno => {}
    }
}

pub fn abrir_conexion() {
    colapsar();
    conexion::abrir();
}

pub fn cerro_conexion() {
    if spotify::conectado() {
        sincronizar_spotify(true);
    }
}

fn sincronizar_spotify(forzar: bool) {
    let e = st();
    let titulo = match &e.actual {
        Some(c) if c.fuente == "Spotify" => c.titulo.clone(),
        _ => return,
    };
    if !spotify::conectado() || SINCRONIZANDO.load(Ordering::SeqCst) {
        return;
    }
    let (viejo, nombre) = {
        let sp = spotify::st();
        (
            sp.sincronizado
                .map_or(true, |t| t.elapsed().as_secs_f64() > 30.0),
            sp.pista_nombre.clone(),
        )
    };
    if !forzar && !viejo && nombre == titulo {
        return;
    }
    if SINCRONIZANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let antes = spotify::st().contexto_uri.clone();
        spotify::actualizar_ahora();

        let (ctx, cola, vacia) = {
            let sp = spotify::st();
            (sp.contexto_uri.clone(), sp.es_cola, sp.lista.is_empty())
        };
        if (ctx != antes || cola || vacia)
            && (cfg::b(cfg::PRECARGAR) || panel::LISTA_ABIERTA.load(Ordering::SeqCst))
        {
            let desplazar = panel::LISTA_ABIERTA.load(Ordering::SeqCst) && ctx != antes;
            spotify::cargar_lista();
            if desplazar {
                publicar(Evento::ListaCargada);
            }
        }
        SINCRONIZANDO.store(false, Ordering::SeqCst);
    });
}

pub fn al_me_gusta() {
    if !spotify::conectado() {
        abrir_conexion();
        return;
    }
    std::thread::spawn(|| {
        let r = spotify::alternar_me_gusta();
        publicar(Evento::Aviso(r));
    });
}

pub fn al_pedir_lista() {
    if !spotify::conectado() {
        abrir_conexion();
        return;
    }
    let ya_habia = !spotify::st().lista.is_empty();
    if ya_habia {
        panel::lista_cargada();
    }
    std::thread::spawn(move || {
        spotify::cargar_lista();
        if !ya_habia {
            publicar(Evento::ListaCargada);
        }
    });
}

pub fn al_reproducir(f: spotify::Fila) {
    std::thread::spawn(move || {
        let r = spotify::reproducir(&f);
        publicar(Evento::Reprodujo(r));
    });
}

pub fn al_boton(i: usize) {
    if let Some(tx) = &st().tx {
        let _ = tx.send(Cmd::Boton(i));
    }
}

pub fn al_buscar(frac: f64) {
    if let Some(tx) = &st().tx {
        let _ = tx.send(Cmd::Buscar(frac));
    }
    programar(600, false);
}

fn hay_pantalla_completa() -> (bool, bool) {
    let estado = unsafe { SHQueryUserNotificationState().map(|s| s.0).unwrap_or(0) };
    let exclusiva = estado == 3;
    if estado == 2 || estado == 3 || estado == 4 {
        return (true, exclusiva);
    }
    unsafe {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return (false, false);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return (false, false);
        }
        let mut clase = [0u16; 64];
        let n = GetClassNameW(fg, &mut clase) as usize;
        let clase = String::from_utf16_lossy(&clase[..n]);
        if matches!(
            clase.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return (false, false);
        }
        let mut rv = RECT::default();
        if GetWindowRect(fg, &mut rv).is_err() {
            return (false, false);
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return (false, false);
        }
        let m = mi.rcMonitor;
        (
            rv.left <= m.left && rv.top <= m.top && rv.right >= m.right && rv.bottom >= m.bottom,
            false,
        )
    }
}

fn bloquear_aperturas() -> bool {
    let (completa, exclusiva) = hay_pantalla_completa();
    exclusiva || (completa && cfg::b(cfg::OCULTAR_FS))
}

fn al_pulsar() {
    if bloquear_aperturas() {
        st().segunda_lectura = true;
        programar(350, false);
        return;
    }
    expandir(false, 3000);
    st().segunda_lectura = true;
    programar(350, false);
}

pub fn expandir(por_hover: bool, ms_temporal: u32) {
    let e = st();
    panel::poner();
    if !e.pan.abierto || e.pan.cerrando {
        panel::abrir(pildora::rect_pildora());
    }
    pildora::poner(false);
    if por_hover {
        e.pan.modo_hover = true;
        unsafe {
            let _ = KillTimer(Some(e.hwnd), T_TEMPORAL);
        }
    }
    if spotify::conectado() {
        sincronizar_spotify(false);
    }
    if !e.pan.modo_hover {
        unsafe {
            SetTimer(Some(e.hwnd), T_TEMPORAL, ms_temporal.max(500), None);
        }
    }
}

pub fn colapsar() {
    let e = st();
    unsafe {
        let _ = KillTimer(Some(e.hwnd), T_TEMPORAL);
    }
    if !e.pan.abierto || e.pan.cerrando {
        return;
    }
    panel::cerrar(pildora::rect_pildora());
}

pub fn actualizar_pildora() {
    let e = st();
    let ver = cfg::b(cfg::SIEMPRE)
        && e.actual.as_ref().map_or(false, |c| !c.titulo.is_empty())
        && !e.pantalla_completa
        && !e.pan.abierto;
    pildora::poner(ver);
}

fn vigilar() {
    let e = st();
    let (completa, exclusiva) = hay_pantalla_completa();
    let completa = exclusiva || (completa && cfg::b(cfg::OCULTAR_FS));
    if completa && e.pan.abierto && !e.pan.cerrando && !e.pan.modo_hover {
        colapsar();
    }
    if completa != e.pantalla_completa {
        e.pantalla_completa = completa;
        actualizar_pildora();
    }

    e.ticks_vigilar += 1;

    if e.ticks_vigilar % 15 == 0 && !e.pan.abierto {
        spotify::soltar_imagenes_inactivas();
        recortar_memoria();
    }
    if e.ticks_vigilar % 4 == 0 && (e.pil.visible || e.pan.abierto) && !e.leer_on {
        refrescar(Post::Ninguno);
    }
}

pub fn compactar_heap() {
    use windows::Win32::System::Memory::{GetProcessHeaps, HeapCompact, HEAP_FLAGS};
    unsafe {
        let mut hs = [HANDLE::default(); 32];
        let n = (GetProcessHeaps(&mut hs) as usize).min(hs.len());
        for h in &hs[..n] {
            HeapCompact(*h, HEAP_FLAGS(0));
        }
    }
}

fn recortar_memoria() {
    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    compactar_heap();
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn eventos() {
    for ev in drenar() {
        match ev {
            Evento::MediaListo => {
                refrescar(Post::Inicio);
            }
            Evento::MediaLeida { info, post } => media_leida(info, post),
            Evento::Props => programar(500, true),
            Evento::Estado => programar(200, false),
            Evento::Sesion => programar(400, true),
            Evento::BotonHecho => {
                st().segunda_lectura = true;
                programar(300, false);
            }
            Evento::SpCambio => panel::refrescar(),
            Evento::Aviso(m) => {
                if let Some(m) = m {
                    panel::aviso(&m);
                }
            }
            Evento::Reprodujo(m) => {
                if let Some(m) = m {
                    panel::aviso(&m);
                }
                st().segunda_lectura = true;
                programar(500, false);
            }
            Evento::ListaCargada => panel::lista_cargada(),
            Evento::Conectado(r) => conexion::resultado(r),
        }
    }
}

unsafe extern "system" fn proc_principal(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_COLA => {
            eventos();
            LRESULT(0)
        }
        ritmo::WM_CUADRO => {
            ritmo::cuadro_listo();
            panel::cuadro();
            arrastre::cuadro();
            pildora::cuadro();
            LRESULT(0)
        }
        WM_HOTKEY => {
            let i = wp.0 as i32 - 1;
            if (0..3).contains(&i) && cfg::b(cfg::ATAJOS) {
                simular_tecla(i as usize);
                al_pulsar();
            }
            LRESULT(0)
        }
        WM_TIMER => {
            match wp.0 {
                T_LEER => al_leer(),
                T_TEMPORAL => {
                    let _ = KillTimer(Some(h), T_TEMPORAL);
                    if !st().pan.modo_hover && !arrastre::activo() {
                        colapsar();
                    }
                }
                arrastre::T_ESPERA => arrastre::tick_espera(),
                T_VIGILAR => vigilar(),
                T_RECORTE => {
                    let _ = KillTimer(Some(h), T_RECORTE);
                    recortar_memoria();
                }
                T_PROBAR1 => {
                    let _ = KillTimer(Some(h), T_PROBAR1);
                    expandir(false, 20000);
                    SetTimer(Some(h), T_PROBAR2, 800, None);
                }
                T_PROBAR2 => {
                    let _ = KillTimer(Some(h), T_PROBAR2);
                    panel::abrir_lista();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY => {
            match (lp.0 & 0xFFFF) as u32 {
                WM_LBUTTONUP => expandir(false, 4000),
                WM_RBUTTONUP => menu_bandeja(),
                _ => {}
            }
            LRESULT(0)
        }
        _ => {
            if m == st().wm_barra_tareas && m != 0 {
                poner_bandeja(true);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, wp, lp)
        }
    }
}
