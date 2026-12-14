use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub static ON: AtomicBool = AtomicBool::new(false);

struct M {
    ult: Option<Instant>,
    ini: Option<Instant>,
    n: u32,
    suma: f64,
    peor: f64,
    t_suma: f64,
    t_peor: f64,
    mas33: u32,
}
static mut M: M = M {
    ult: None,
    ini: None,
    n: 0,
    suma: 0.0,
    peor: 0.0,
    t_suma: 0.0,
    t_peor: 0.0,
    mas33: 0,
};
fn m() -> &'static mut M {
    unsafe { &mut *std::ptr::addr_of_mut!(M) }
}

pub fn activo() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn cuadro() -> Option<Instant> {
    if !activo() {
        return None;
    }
    let ahora = Instant::now();
    let m = m();
    if m.ini.is_none() {
        m.ini = Some(ahora);
    }
    if let Some(u) = m.ult {
        let d = ahora.duration_since(u).as_secs_f64() * 1000.0;
        m.n += 1;
        m.suma += d;
        if d > m.peor {
            m.peor = d;
        }
        if d > 33.0 {
            m.mas33 += 1;
        }
    }
    m.ult = Some(ahora);
    Some(ahora)
}

pub fn trabajo(t0: Option<Instant>) {
    if let Some(t) = t0 {
        let d = t.elapsed().as_secs_f64() * 1000.0;
        let m = m();
        m.t_suma += d;
        if d > m.t_peor {
            m.t_peor = d;
        }
    }
}

pub fn cerrar(etq: &str) {
    if !activo() {
        return;
    }
    let m = m();
    if let Some(ini) = m.ini {
        let tot = ini.elapsed().as_secs_f64() * 1000.0;
        let prom = if m.n > 0 { m.suma / m.n as f64 } else { 0.0 };
        let tp = if m.n > 0 {
            m.t_suma / (m.n + 1) as f64
        } else {
            0.0
        };
        crate::util::log(&format!("MEDIR {}: {} cuadros en {:.0} ms, intervalo prom {:.1} ms, peor {:.1} ms, >33ms: {}, trabajo/cuadro prom {:.1} ms peor {:.1} ms",
            etq, m.n + 1, tot, prom, m.peor, m.mas33, tp, m.t_peor));
    }
    *m = M {
        ult: None,
        ini: None,
        n: 0,
        suma: 0.0,
        peor: 0.0,
        t_suma: 0.0,
        t_peor: 0.0,
        mas33: 0,
    };
}
