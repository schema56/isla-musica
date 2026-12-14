use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::{escala_dpi as escala, w};
use crate::spotify;
use crate::st;
use crate::util::{publicar, Evento};

const ID_ENLACE: i32 = 101;
const ID_REDIRECT: i32 = 102;
const ID_COPIAR: i32 = 103;
const ID_CLIENTID: i32 = 104;
const ID_CONECTAR: i32 = 105;
const ID_ESTADO: i32 = 106;
const T_CERRAR: usize = 77;

pub struct Dialogo {
    pub hwnd: HWND,
    caja_id: HWND,
    boton: HWND,
    estado: HWND,
    copiar: HWND,
    fuente: HFONT,
    fuente_enlace: HFONT,
    fondo: HBRUSH,
    color_estado: COLORREF,
}
impl Dialogo {
    pub fn nuevo() -> Dialogo {
        Dialogo {
            hwnd: HWND::default(),
            caja_id: HWND::default(),
            boton: HWND::default(),
            estado: HWND::default(),
            copiar: HWND::default(),
            fuente: HFONT::default(),
            fuente_enlace: HFONT::default(),
            fondo: HBRUSH::default(),
            color_estado: COLORREF(0x5a5a5a),
        }
    }
}
fn d() -> &'static mut Dialogo {
    &mut st().dlg
}

fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | (g << 8) | (b << 16))
}

pub fn abrir() {
    unsafe {
        if !d().hwnd.0.is_null() {
            let _ = SetForegroundWindow(d().hwnd);
            return;
        }
        let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let clase = w("IslaConexion");
        let fondo = CreateSolidBrush(rgb(250, 250, 250));
        d().fondo = fondo;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_ventana),
            hInstance: hi.into(),
            lpszClassName: PCWSTR(clase.as_ptr()),
            hbrBackground: fondo,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let s = escala();
        let px = |v: i32| (v as f32 * s).round() as i32;
        let dpi = (96.0 * s) as i32;
        d().fuente = CreateFontW(
            -(10 * dpi / 72),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            FONT_CHARSET(1),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            0,
            PCWSTR(w("Segoe UI").as_ptr()),
        );
        d().fuente_enlace = CreateFontW(
            -(10 * dpi / 72),
            0,
            0,
            0,
            400,
            0,
            1,
            0,
            FONT_CHARSET(1),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            0,
            PCWSTR(w("Segoe UI").as_ptr()),
        );

        let estilo = WS_CAPTION | WS_SYSMENU;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: px(560),
            bottom: px(430),
        };
        let _ = AdjustWindowRectEx(&mut rc, estilo, false, WS_EX_TOPMOST);
        let (ww, hh) = (rc.right - rc.left, rc.bottom - rc.top);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let titulo = w("Conectar la isla con Spotify");
        let h = CreateWindowExW(
            WS_EX_TOPMOST,
            PCWSTR(clase.as_ptr()),
            PCWSTR(titulo.as_ptr()),
            estilo | WS_CLIPCHILDREN,
            (sw - ww) / 2,
            (sh - hh) / 2,
            ww,
            hh,
            None,
            None,
            Some(hi.into()),
            None,
        )
        .unwrap();
        d().hwnd = h;

        let mut y = 16;
        etiqueta(h, "Para usar el corazón y la lista, la isla necesita tu propia \"app\" de Spotify (es gratis y se hace una sola vez).", px(20), px(y), px(520), px(44), 0);
        y += 52;
        etiqueta(
            h,
            "1.  Entra al panel de desarrolladores de Spotify e inicia sesión:",
            px(20),
            px(y),
            px(520),
            px(22),
            0,
        );
        y += 24;
        let en = etiqueta(
            h,
            "developer.spotify.com/dashboard",
            px(44),
            px(y),
            px(400),
            px(22),
            ID_ENLACE,
        );
        y += 30;
        SendMessageW(
            en,
            WM_SETFONT,
            Some(WPARAM(d().fuente_enlace.0 as usize)),
            Some(LPARAM(1)),
        );
        etiqueta(h, "2.  Pulsa \"Create app\". Nombre: Isla. En \"Redirect URIs\" pega esta dirección y pulsa Add. Marca \"Web API\" y guarda:", px(20), px(y), px(520), px(44), 0);
        y += 48;
        let _ = caja(
            h,
            spotify::REDIRECT,
            px(44),
            px(y),
            px(360),
            px(26),
            ID_REDIRECT,
            true,
        );
        d().copiar = boton(
            h,
            "Copiar",
            px(414),
            px(y - 1),
            px(90),
            px(30),
            ID_COPIAR,
            false,
        );
        y += 42;
        etiqueta(
            h,
            "3.  Abre la app que creaste, entra a Settings, copia el \"Client ID\" y pégalo aquí:",
            px(20),
            px(y),
            px(520),
            px(22),
            0,
        );
        y += 26;
        let cid = spotify::st().client_id.clone();
        d().caja_id = caja(h, &cid, px(44), px(y), px(360), px(26), ID_CLIENTID, false);
        y += 42;
        etiqueta(
            h,
            "4.  Pulsa Conectar: se abrirá el navegador para que aceptes los permisos.",
            px(20),
            px(y),
            px(520),
            px(22),
            0,
        );
        y += 32;
        d().boton = boton(
            h,
            "Conectar",
            px(44),
            px(y),
            px(130),
            px(34),
            ID_CONECTAR,
            true,
        );
        d().estado = etiqueta(h, "", px(186), px(y + 2), px(350), px(50), ID_ESTADO);

        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(d().caja_id));
    }
}

unsafe fn hijo(
    padre: HWND,
    clase: &str,
    texto: &str,
    estilo: WINDOW_STYLE,
    ex: WINDOW_EX_STYLE,
    x: i32,
    y: i32,
    ww: i32,
    hh: i32,
    id: i32,
) -> HWND {
    let hi = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
    let c = w(clase);
    let t = w(texto);
    let h = CreateWindowExW(
        ex,
        PCWSTR(c.as_ptr()),
        PCWSTR(t.as_ptr()),
        WS_CHILD | WS_VISIBLE | estilo,
        x,
        y,
        ww,
        hh,
        Some(padre),
        Some(HMENU(id as usize as *mut _)),
        Some(hi.into()),
        None,
    )
    .unwrap();
    SendMessageW(
        h,
        WM_SETFONT,
        Some(WPARAM(d().fuente.0 as usize)),
        Some(LPARAM(1)),
    );
    h
}
unsafe fn etiqueta(p: HWND, t: &str, x: i32, y: i32, ww: i32, hh: i32, id: i32) -> HWND {
    hijo(
        p,
        "STATIC",
        t,
        WINDOW_STYLE(if id == ID_ENLACE { 0x100 } else { 0 }),
        WINDOW_EX_STYLE(0),
        x,
        y,
        ww,
        hh,
        id,
    )
}
unsafe fn caja(
    p: HWND,
    t: &str,
    x: i32,
    y: i32,
    ww: i32,
    hh: i32,
    id: i32,
    solo_lectura: bool,
) -> HWND {
    let est = WINDOW_STYLE(0x80 | if solo_lectura { 0x800 } else { 0 }) | WS_TABSTOP;
    hijo(p, "EDIT", t, est, WS_EX_CLIENTEDGE, x, y, ww, hh, id)
}
unsafe fn boton(
    p: HWND,
    t: &str,
    x: i32,
    y: i32,
    ww: i32,
    hh: i32,
    id: i32,
    defecto: bool,
) -> HWND {
    hijo(
        p,
        "BUTTON",
        t,
        WINDOW_STYLE(if defecto { 1 } else { 0 }) | WS_TABSTOP,
        WINDOW_EX_STYLE(0),
        x,
        y,
        ww,
        hh,
        id,
    )
}

fn poner_estado(texto: &str, color: COLORREF) {
    unsafe {
        d().color_estado = color;
        let t = w(texto);
        let _ = SetWindowTextW(d().estado, PCWSTR(t.as_ptr()));
        let _ = InvalidateRect(Some(d().hwnd), None, true);
    }
}

fn al_conectar() {
    unsafe {
        let mut buf = [0u16; 128];
        let n = GetWindowTextW(d().caja_id, &mut buf) as usize;
        let id = String::from_utf16_lossy(&buf[..n]).trim().to_string();
        if id.chars().count() != 32 {
            poner_estado("El Client ID tiene 32 letras y números.", rgb(178, 34, 34));
            return;
        }
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(d().boton, false);
        poner_estado("Esperando que aceptes en el navegador…", rgb(90, 90, 90));
        std::thread::spawn(move || {
            let r = spotify::conectar(&id);
            publicar(Evento::Conectado(r));
        });
    }
}

pub fn resultado(r: Option<String>) {
    if d().hwnd.0.is_null() {
        return;
    }
    unsafe {
        match r {
            None => {
                poner_estado(
                    "¡Conectado! Ya puedes usar el corazón y la lista.",
                    rgb(20, 140, 60),
                );
                SetTimer(Some(d().hwnd), T_CERRAR, 1500, None);
            }
            Some(e) => {
                poner_estado(&e, rgb(178, 34, 34));
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(d().boton, true);
            }
        }
    }
}

fn copiar_portapapeles() {
    unsafe {
        let hw = d().hwnd;
        if OpenClipboard(Some(hw)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let t = w(spotify::REDIRECT);
        if let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(t.as_ptr(), p, t.len());
                let _ = GlobalUnlock(mem);
                let _ = SetClipboardData(13, Some(HANDLE(mem.0)));
            }
        }
        let _ = CloseClipboard();
        let c = w("Copiado");
        let _ = SetWindowTextW(d().copiar, PCWSTR(c.as_ptr()));
    }
}

unsafe extern "system" fn proc_ventana(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            let id = (wp.0 & 0xFFFF) as i32;
            let nota = ((wp.0 >> 16) & 0xFFFF) as u32;
            match id {
                ID_ENLACE if nota == 0 => {
                    spotify::abrir_url("https://developer.spotify.com/dashboard")
                }
                ID_COPIAR => copiar_portapapeles(),
                ID_CONECTAR | 1 => al_conectar(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wp.0 as *mut _);
            let ctl = HWND(lp.0 as *mut _);
            let id = GetDlgCtrlID(ctl);
            SetBkColor(hdc, rgb(250, 250, 250));
            SetTextColor(
                hdc,
                if id == ID_ENLACE {
                    rgb(0, 102, 204)
                } else if id == ID_ESTADO {
                    d().color_estado
                } else {
                    rgb(0, 0, 0)
                },
            );
            LRESULT(d().fondo.0 as isize)
        }
        WM_TIMER if wp.0 == T_CERRAR => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(h), T_CERRAR);
            d().hwnd = HWND::default();
            let _ = DeleteObject(d().fuente.into());
            let _ = DeleteObject(d().fuente_enlace.into());
            crate::cerro_conexion();
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
