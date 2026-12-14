use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_CUADRO: u32 = WM_APP + 3;
pub const PANEL: u32 = 1;
pub const LISTA: u32 = 2;
pub const REGRESO: u32 = 4;
pub const PILDORA: u32 = 8;

static ACTIVO: AtomicU32 = AtomicU32::new(0);
static PEND: AtomicBool = AtomicBool::new(false);
static HILO: OnceLock<Thread> = OnceLock::new();

pub fn pedir(bit: u32) {
    ACTIVO.fetch_or(bit, Ordering::SeqCst);
    let h = HILO.get_or_init(|| {
        std::thread::Builder::new()
            .name("ritmo".into())
            .stack_size(64 * 1024)
            .spawn(bucle)
            .expect("ritmo")
            .thread()
            .clone()
    });
    h.unpark();
}

pub fn soltar(bit: u32) {
    ACTIVO.fetch_and(!bit, Ordering::SeqCst);
}
pub fn cuadro_listo() {
    PEND.store(false, Ordering::SeqCst);
}

fn bucle() {
    loop {
        if ACTIVO.load(Ordering::SeqCst) == 0 {
            std::thread::park();
            continue;
        }
        let t = Instant::now();
        let _ = unsafe { DwmFlush() };

        if t.elapsed() < Duration::from_millis(3) {
            std::thread::sleep(Duration::from_millis(8));
        }
        if ACTIVO.load(Ordering::SeqCst) != 0 && !PEND.swap(true, Ordering::SeqCst) {
            let h = crate::util::HWND_MAIN.load(Ordering::SeqCst);
            if h == 0
                || unsafe { PostMessageW(Some(HWND(h as *mut _)), WM_CUADRO, WPARAM(0), LPARAM(0)) }
                    .is_err()
            {
                PEND.store(false, Ordering::SeqCst);
            }
        }
    }
}
