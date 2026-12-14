#![allow(non_snake_case, dead_code)]
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;

pub const G_ANT: &str = "\u{E892}";
pub const G_PLAY: &str = "\u{E768}";
pub const G_PAUSA: &str = "\u{E769}";
pub const G_SIG: &str = "\u{E893}";
pub const G_MUSICA: &str = "\u{E8D6}";
pub const G_VOL: &str = "\u{E767}";
pub const G_VOL_BAJO: &str = "\u{E993}";
pub const G_MUDO: &str = "\u{E74F}";
pub const G_SISTEMA: &str = "\u{E7F4}";
pub const G_CORAZON: &str = "\u{EB51}";
pub const G_CORAZON_LLENO: &str = "\u{EB52}";
pub const G_LISTA: &str = "\u{E700}";
pub const G_ENGRANAJE: &str = "\u{E713}";

const PF_ARGB: i32 = 0x0026200A;
const PF_PARGB: i32 = 0x000E200B;

pub fn w(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

static mut ESCALA: f32 = 1.0;
static mut MULT: f32 = 1.0;

pub fn escala() -> f32 {
    unsafe { ESCALA * MULT }
}
pub fn escala_dpi() -> f32 {
    unsafe { ESCALA }
}
pub fn poner_mult(m: f32) {
    unsafe {
        MULT = m;
    }
}

pub fn iniciar() {
    unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSX);
        ReleaseDC(None, dc);
        ESCALA = dpi as f32 / 96.0;
        let mut token: usize = 0;
        let entrada = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        GdiplusStartup(&mut token, &entrada, null_mut());
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct C {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
pub const fn rgb(r: u8, g: u8, b: u8) -> C {
    C { a: 255, r, g, b }
}
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> C {
    C { a, r, g, b }
}
pub const BLANCO: C = rgb(255, 255, 255);
impl C {
    pub fn u(self) -> u32 {
        ((self.a as u32) << 24) | ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }
    pub fn desde_u(v: u32) -> C {
        C {
            a: (v >> 24) as u8,
            r: (v >> 16) as u8,
            g: (v >> 8) as u8,
            b: v as u8,
        }
    }
    pub fn alfa(self, a: u8) -> C {
        C { a, ..self }
    }
    pub fn gris(self) -> C {
        self
    }
    fn mm(self) -> (f32, f32, f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        (r, g, b, r.max(g).max(b), r.min(g).min(b))
    }
    pub fn hue(self) -> f32 {
        let (r, g, b, max, min) = self.mm();
        if max == min {
            return 0.0;
        }
        let d = max - min;
        let mut h = if r == max {
            (g - b) / d
        } else if g == max {
            2.0 + (b - r) / d
        } else {
            4.0 + (r - g) / d
        };
        h *= 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        h
    }
    pub fn saturation(self) -> f32 {
        let (_, _, _, max, min) = self.mm();
        if max == min {
            return 0.0;
        }
        let l = (max + min) / 2.0;
        if l <= 0.5 {
            (max - min) / (max + min)
        } else {
            (max - min) / (2.0 - max - min)
        }
    }
    pub fn brightness(self) -> f32 {
        let (_, _, _, max, min) = self.mm();
        (max + min) / 2.0
    }
}

pub fn mezclar(a: C, b: C, t: f32) -> C {
    rgb(
        (a.r as f32 * t + b.r as f32 * (1.0 - t)) as u8,
        (a.g as f32 * t + b.g as f32 * (1.0 - t)) as u8,
        (a.b as f32 * t + b.b as f32 * (1.0 - t)) as u8,
    )
}

pub fn vivo(c: C) -> C {
    if let Some(f) = crate::cfg::acento_fijo() {
        return f;
    }
    let hue = c.hue();
    let mut sat = c.saturation().max(0.55);
    let luz = 0.66f32;
    if c.saturation() < 0.08 {
        sat = 0.05;
    }
    let q = if luz < 0.5 {
        luz * (1.0 + sat)
    } else {
        luz + sat - luz * sat
    };
    let p = 2.0 * luz - q;
    let canal = |t: f32| -> u8 {
        let t = ((t % 1.0) + 1.0) % 1.0;
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    let hh = hue / 360.0;
    rgb(canal(hh + 1.0 / 3.0), canal(hh), canal(hh - 1.0 / 3.0))
}

pub fn color_app(app: &str, acento: C) -> C {
    if app == "Spotify" {
        return rgb(30, 215, 96);
    }
    if matches!(app, "Chrome" | "Edge" | "Firefox" | "Opera" | "Brave") {
        return rgb(235, 60, 60);
    }
    vivo(acento)
}

pub fn tiempo(segundos: f64) -> String {
    let s = if segundos < 0.0 { 0 } else { segundos as i64 };
    let h = s / 3600;
    let m = (s / 60) % 60;
    let sec = s % 60;
    if h >= 1 {
        format!("{}:{:02}:{:02}", h, m, sec)
    } else {
        format!("{}:{:02}", s / 60, sec)
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn der(&self) -> f32 {
        self.x + self.w
    }
    pub fn aba(&self) -> f32 {
        self.y + self.h
    }
    pub fn contiene(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn infla(&self, d: f32) -> R {
        R {
            x: self.x - d,
            y: self.y - d,
            w: self.w + 2.0 * d,
            h: self.h + 2.0 * d,
        }
    }
    pub fn mueve(&self, dx: f32, dy: f32) -> R {
        R {
            x: self.x + dx,
            y: self.y + dy,
            w: self.w,
            h: self.h,
        }
    }
    fn f(&self) -> RectF {
        RectF {
            X: self.x,
            Y: self.y,
            Width: self.w,
            Height: self.h,
        }
    }
}

pub struct Pincel(*mut GpBrush);
impl Pincel {
    pub fn solido(c: C) -> Pincel {
        unsafe {
            let mut b: *mut GpSolidFill = null_mut();
            GdipCreateSolidFill(c.u(), &mut b);
            Pincel(b as *mut GpBrush)
        }
    }
    pub fn degradado(rc: R, c1: C, c2: C, angulo: f32) -> Pincel {
        unsafe {
            let rf = rc.f();
            let mut b: *mut GpLineGradient = null_mut();
            GdipCreateLineBrushFromRectWithAngle(
                &rf,
                c1.u(),
                c2.u(),
                angulo,
                false,
                WrapModeTile,
                &mut b,
            );
            Pincel(b as *mut GpBrush)
        }
    }
}
impl Drop for Pincel {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteBrush(self.0);
        }
    }
}

pub struct Trazado(pub *mut GpPath);
impl Trazado {
    pub fn nuevo() -> Trazado {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            Trazado(p)
        }
    }
    pub fn arco(&self, x: f32, y: f32, w: f32, h: f32, ini: f32, barrido: f32) {
        unsafe {
            GdipAddPathArc(self.0, x, y, w, h, ini, barrido);
        }
    }
    pub fn linea(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        unsafe {
            GdipAddPathLine(self.0, x1, y1, x2, y2);
        }
    }
    pub fn rect(&self, rc: R) {
        unsafe {
            GdipAddPathRectangle(self.0, rc.x, rc.y, rc.w, rc.h);
        }
    }
    pub fn cerrar(&self) {
        unsafe {
            GdipClosePathFigure(self.0);
        }
    }
}
impl Drop for Trazado {
    fn drop(&mut self) {
        unsafe {
            GdipDeletePath(self.0);
        }
    }
}

pub fn redondeado(rc: R, radio: f32) -> Trazado {
    let d = (radio * 2.0).min(rc.w.min(rc.h));
    let p = Trazado::nuevo();
    if d <= 0.0 {
        p.rect(rc);
        return p;
    }
    p.arco(rc.x, rc.y, d, d, 180.0, 90.0);
    p.arco(rc.der() - d, rc.y, d, d, 270.0, 90.0);
    p.arco(rc.der() - d, rc.aba() - d, d, d, 0.0, 90.0);
    p.arco(rc.x, rc.aba() - d, d, d, 90.0, 90.0);
    p.cerrar();
    p
}

pub fn muesca(c: R, e: f32) -> Trazado {
    let r = c.h / 2.0;
    let (x0, x1, y0, y1) = (c.x, c.der(), c.y, c.aba());
    let p = Trazado::nuevo();
    p.arco(x0 - 2.0 * e, y0, 2.0 * e, 2.0 * e, 270.0, 90.0);
    p.linea(x0, y0 + e, x0, y1 - r);
    p.arco(x0, y1 - 2.0 * r, 2.0 * r, 2.0 * r, 180.0, -90.0);
    p.linea(x0 + r, y1, x1 - r, y1);
    p.arco(x1 - 2.0 * r, y1 - 2.0 * r, 2.0 * r, 2.0 * r, 90.0, -90.0);
    p.linea(x1, y1 - r, x1, y0 + e);
    p.arco(x1, y0, 2.0 * e, 2.0 * e, 180.0, 90.0);
    p.cerrar();
    p
}

pub struct Img {
    pub p: *mut GpBitmap,
    pub w: f32,
    pub h: f32,
    acento_c: OnceLock<C>,
}
unsafe impl Send for Img {}
unsafe impl Sync for Img {}
impl Drop for Img {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.p as *mut GpImage);
        }
    }
}

impl Img {
    pub fn desde_bytes(datos: &[u8], lado: Option<i32>) -> Option<Img> {
        unsafe {
            let flujo = windows::Win32::UI::Shell::SHCreateMemStream(Some(datos))?;
            let mut tmp: *mut GpBitmap = null_mut();
            if GdipCreateBitmapFromStream(&flujo, &mut tmp) != Ok || tmp.is_null() {
                return None;
            }
            let (mut iw, mut ih) = (0u32, 0u32);
            GdipGetImageWidth(tmp as *mut GpImage, &mut iw);
            GdipGetImageHeight(tmp as *mut GpImage, &mut ih);
            let (dw, dh) = match lado {
                Some(l) => (l, l),
                None => (iw as i32, ih as i32),
            };
            let mut dst: *mut GpBitmap = null_mut();
            let mut resultado = None;
            if iw > 0
                && ih > 0
                && GdipCreateBitmapFromScan0(dw, dh, 0, PF_ARGB, None, &mut dst) == Ok
            {
                let mut g: *mut GpGraphics = null_mut();
                GdipGetImageGraphicsContext(dst as *mut GpImage, &mut g);
                if lado.is_some() {
                    GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                } else {
                    GdipSetInterpolationMode(g, InterpolationMode(5));
                    GdipSetPixelOffsetMode(g, PixelOffsetMode(4));
                }
                GdipDrawImageRectRect(
                    g,
                    tmp as *mut GpImage,
                    0.0,
                    0.0,
                    dw as f32,
                    dh as f32,
                    0.0,
                    0.0,
                    iw as f32,
                    ih as f32,
                    UnitPixel,
                    null(),
                    0,
                    null_mut(),
                );
                GdipDeleteGraphics(g);
                resultado = Some(Img {
                    p: dst,
                    w: dw as f32,
                    h: dh as f32,
                    acento_c: OnceLock::new(),
                });
            }
            GdipDisposeImage(tmp as *mut GpImage);
            drop(flujo);
            resultado
        }
    }

    pub fn desde_bytes_portada(datos: &[u8]) -> Option<Img> {
        unsafe {
            let flujo = windows::Win32::UI::Shell::SHCreateMemStream(Some(datos))?;
            let mut tmp: *mut GpBitmap = null_mut();
            if GdipCreateBitmapFromStream(&flujo, &mut tmp) != Ok || tmp.is_null() {
                return None;
            }
            let (mut iw, mut ih) = (0u32, 0u32);
            GdipGetImageWidth(tmp as *mut GpImage, &mut iw);
            GdipGetImageHeight(tmp as *mut GpImage, &mut ih);
            let mut resultado = None;
            if iw > 0 && ih > 0 {
                let acento = calc_acento(tmp, iw as f32, ih as f32);
                let lado = iw.min(ih) as f32;
                let tope = ((92.0 * escala() * 1.25).ceil() as i32).clamp(96, 256);
                let d = (lado as i32).min(tope);
                let mut dst: *mut GpBitmap = null_mut();
                if GdipCreateBitmapFromScan0(d, d, 0, PF_ARGB, None, &mut dst) == Ok {
                    let mut g: *mut GpGraphics = null_mut();
                    GdipGetImageGraphicsContext(dst as *mut GpImage, &mut g);
                    GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                    GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
                    GdipDrawImageRectRect(
                        g,
                        tmp as *mut GpImage,
                        0.0,
                        0.0,
                        d as f32,
                        d as f32,
                        (iw as f32 - lado) / 2.0,
                        (ih as f32 - lado) / 2.0,
                        lado,
                        lado,
                        UnitPixel,
                        null(),
                        0,
                        null_mut(),
                    );
                    GdipDeleteGraphics(g);
                    let oc = OnceLock::new();
                    let _ = oc.set(acento);
                    resultado = Some(Img {
                        p: dst,
                        w: d as f32,
                        h: d as f32,
                        acento_c: oc,
                    });
                }
            }
            GdipDisposeImage(tmp as *mut GpImage);
            drop(flujo);
            resultado
        }
    }

    pub fn acento(&self) -> C {
        *self
            .acento_c
            .get_or_init(|| calc_acento(self.p, self.w, self.h))
    }
}

fn calc_acento(img: *mut GpBitmap, iw: f32, ih: f32) -> C {
    unsafe {
        let mut b: *mut GpBitmap = null_mut();
        if GdipCreateBitmapFromScan0(12, 12, 0, PF_ARGB, None, &mut b) != Ok {
            return rgb(120, 95, 230);
        }
        let mut g: *mut GpGraphics = null_mut();
        GdipGetImageGraphicsContext(b as *mut GpImage, &mut g);
        GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
        GdipDrawImageRectRect(
            g,
            img as *mut GpImage,
            0.0,
            0.0,
            12.0,
            12.0,
            0.0,
            0.0,
            iw,
            ih,
            UnitPixel,
            null(),
            0,
            null_mut(),
        );
        GdipDeleteGraphics(g);
        let mut mejor = -1.0f32;
        let mut elegido = rgb(128, 128, 128);
        let (mut sr, mut sg, mut sb) = (0i32, 0i32, 0i32);
        for x in 0..12 {
            for y in 0..12 {
                let mut v = 0u32;
                GdipBitmapGetPixel(b, x, y, &mut v);
                let c = C::desde_u(v);
                sr += c.r as i32;
                sg += c.g as i32;
                sb += c.b as i32;
                let puntaje = c.saturation() * (1.0 - (c.brightness() - 0.55).abs());
                if puntaje > mejor {
                    mejor = puntaje;
                    elegido = rgb(c.r, c.g, c.b);
                }
            }
        }
        GdipDisposeImage(b as *mut GpImage);
        if mejor > 0.15 {
            elegido
        } else {
            rgb((sr / 144) as u8, (sg / 144) as u8, (sb / 144) as u8)
        }
    }
}

pub fn acento_de(i: Option<&Img>) -> C {
    match i {
        Some(i) => i.acento(),
        None => rgb(120, 95, 230),
    }
}

pub struct Lienzo {
    pub dc: HDC,
    hbmp: HBITMAP,
    viejo: HGDIOBJ,
    pub bits: *mut c_void,
    pub w: i32,
    pub h: i32,
    bmp: *mut GpBitmap,
    pub g: *mut GpGraphics,
}
impl Lienzo {
    pub fn nuevo(w: i32, h: i32) -> Option<Lienzo> {
        unsafe {
            let (w, h) = (w.max(1), h.max(1));
            let dc = CreateCompatibleDC(None);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            let mut bits: *mut c_void = null_mut();
            let hbmp =
                CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None::<HANDLE>, 0)
                    .ok()?;
            let viejo = SelectObject(dc, hbmp.into());
            let mut bmp: *mut GpBitmap = null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PF_PARGB, Some(bits as *const u8), &mut bmp);
            let mut g: *mut GpGraphics = null_mut();
            GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            Some(Lienzo {
                dc,
                hbmp,
                viejo,
                bits,
                w,
                h,
                bmp,
                g,
            })
        }
    }
    pub fn limpiar(&self) {
        unsafe {
            GdipGraphicsClear(self.g, 0);
        }
    }

    pub fn preparar(&self, escalar: bool, dx: f32, dy: f32) {
        unsafe {
            GdipResetWorldTransform(self.g);
            GdipResetClip(self.g);
            if escalar {
                let s = escala();
                GdipScaleWorldTransform(self.g, s, s, MatrixOrderPrepend);
            }
            if dx != 0.0 || dy != 0.0 {
                GdipTranslateWorldTransform(self.g, dx, dy, MatrixOrderPrepend);
            }
        }
    }
}
impl Drop for Lienzo {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.bmp as *mut GpImage);
            SelectObject(self.dc, self.viejo);
            let _ = DeleteObject(self.hbmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

static mut FUENTES: Vec<(String, u32, *mut GpFont)> = Vec::new();
static mut FORMATOS: [*mut GpStringFormat; 4] = [null_mut(); 4];
static mut FUENTE_ICONOS: &str = "";

pub fn fuente(familia: &str, px: f32) -> *mut GpFont {
    unsafe {
        let lista = &mut *std::ptr::addr_of_mut!(FUENTES);
        for (n, b, f) in lista.iter() {
            if n == familia && *b == px.to_bits() {
                return *f;
            }
        }
        let nombre = w(familia);
        let mut fam: *mut GpFontFamily = null_mut();
        let mut f: *mut GpFont = null_mut();
        if GdipCreateFontFamilyFromName(PCWSTR(nombre.as_ptr()), null_mut(), &mut fam) == Ok {
            GdipCreateFont(fam, px, 0, UnitPixel, &mut f);
            GdipDeleteFontFamily(fam);
        }
        lista.push((familia.to_string(), px.to_bits(), f));
        f
    }
}

fn familia_iconos() -> &'static str {
    unsafe {
        let actual: &str = FUENTE_ICONOS;
        if actual.is_empty() {
            let nombre = w("Segoe Fluent Icons");
            let mut fam: *mut GpFontFamily = null_mut();
            if GdipCreateFontFamilyFromName(PCWSTR(nombre.as_ptr()), null_mut(), &mut fam) == Ok {
                GdipDeleteFontFamily(fam);
                FUENTE_ICONOS = "Segoe Fluent Icons";
            } else {
                FUENTE_ICONOS = "Segoe MDL2 Assets";
            }
        }
        FUENTE_ICONOS
    }
}

fn formato(i: usize) -> *mut GpStringFormat {
    unsafe {
        if FORMATOS[i].is_null() {
            let mut sf: *mut GpStringFormat = null_mut();
            if i == 3 {
                GdipCreateStringFormat(0, 0, &mut sf);
                GdipSetStringFormatAlign(sf, StringAlignmentCenter);
                GdipSetStringFormatLineAlign(sf, StringAlignmentCenter);
            } else {
                GdipCreateStringFormat(StringFormatFlagsNoWrap.0, 0, &mut sf);
                GdipSetStringFormatTrimming(sf, StringTrimmingEllipsisCharacter);
                if i == 1 {
                    GdipSetStringFormatAlign(sf, StringAlignmentFar);
                }
                if i == 2 {
                    GdipSetStringFormatAlign(sf, StringAlignmentCenter);
                }
            }
            FORMATOS[i] = sf;
        }
        FORMATOS[i]
    }
}

pub fn texto(
    g: *mut GpGraphics,
    t: &str,
    f: *mut GpFont,
    c: C,
    rc: R,
    derecha: bool,
    centro: bool,
) {
    if f.is_null() {
        return;
    }
    unsafe {
        let b = Pincel::solido(c);
        let ws: Vec<u16> = t.encode_utf16().collect();
        let rf = rc.f();
        let sf = formato(if derecha {
            1
        } else if centro {
            2
        } else {
            0
        });
        GdipDrawString(g, PCWSTR(ws.as_ptr()), ws.len() as i32, f, &rf, sf, b.0);
    }
}

pub fn glifo(g: *mut GpGraphics, gl: &str, rc: R, px: f32, c: C) {
    let f = fuente(familia_iconos(), px);
    if f.is_null() {
        return;
    }
    unsafe {
        let b = Pincel::solido(c);
        let ws: Vec<u16> = gl.encode_utf16().collect();
        let rf = rc.f();
        GdipDrawString(
            g,
            PCWSTR(ws.as_ptr()),
            ws.len() as i32,
            f,
            &rf,
            formato(3),
            b.0,
        );
    }
}

pub fn rellenar(g: *mut GpGraphics, rc: R, radio: f32, c: C) {
    let p = redondeado(rc, radio);
    let b = Pincel::solido(c);
    unsafe {
        GdipFillPath(g, b.0, p.0);
    }
}
pub fn rellenar_trazado(g: *mut GpGraphics, p: &Trazado, c: C) {
    let b = Pincel::solido(c);
    unsafe {
        GdipFillPath(g, b.0, p.0);
    }
}
pub fn rect_solido(g: *mut GpGraphics, rc: R, c: C) {
    let b = Pincel::solido(c);
    unsafe {
        GdipFillRectangle(g, b.0, rc.x, rc.y, rc.w, rc.h);
    }
}
pub fn rect_degradado(g: *mut GpGraphics, rc: R, relleno: R, c1: C, c2: C, angulo: f32) {
    let b = Pincel::degradado(rc, c1, c2, angulo);
    unsafe {
        GdipFillRectangle(g, b.0, relleno.x, relleno.y, relleno.w, relleno.h);
    }
}
pub fn elipse(g: *mut GpGraphics, rc: R, c: C) {
    let b = Pincel::solido(c);
    unsafe {
        GdipFillEllipse(g, b.0, rc.x, rc.y, rc.w, rc.h);
    }
}
pub fn linea(g: *mut GpGraphics, x1: f32, y1: f32, x2: f32, y2: f32, c: C, ancho: f32) {
    unsafe {
        let mut p: *mut GpPen = null_mut();
        GdipCreatePen1(c.u(), ancho, UnitWorld, &mut p);
        GdipDrawLine(g, p, x1, y1, x2, y2);
        GdipDeletePen(p);
    }
}
pub fn borde(g: *mut GpGraphics, t: &Trazado, c: C, ancho: f32) {
    unsafe {
        let mut p: *mut GpPen = null_mut();
        GdipCreatePen1(c.u(), ancho, UnitWorld, &mut p);
        GdipDrawPath(g, p, t.0);
        GdipDeletePen(p);
    }
}
pub fn clip_rect(g: *mut GpGraphics, rc: R) {
    unsafe {
        GdipSetClipRect(g, rc.x, rc.y, rc.w, rc.h, CombineModeIntersect);
    }
}
pub fn guardar(g: *mut GpGraphics) -> u32 {
    unsafe {
        let mut s = 0u32;
        GdipSaveGraphics(g, &mut s);
        s
    }
}
pub fn restaurar(g: *mut GpGraphics, s: u32) {
    unsafe {
        GdipRestoreGraphics(g, s);
    }
}

pub fn portada(g: *mut GpGraphics, img: Option<&Img>, rc: R, radio: f32) {
    let p = redondeado(rc, radio);
    unsafe {
        match img {
            Some(i) => {
                let lado = i.w.min(i.h);
                let (sx, sy) = ((i.w - lado) / 2.0, (i.h - lado) / 2.0);
                let est = guardar(g);
                GdipSetClipPath(g, p.0, CombineModeIntersect);
                GdipDrawImageRectRect(
                    g,
                    i.p as *mut GpImage,
                    rc.x,
                    rc.y,
                    rc.w,
                    rc.h,
                    sx,
                    sy,
                    lado,
                    lado,
                    UnitPixel,
                    null(),
                    0,
                    null_mut(),
                );
                restaurar(g, est);
            }
            None => {
                let b = Pincel::degradado(rc, rgb(130, 90, 240), rgb(60, 140, 240), 45.0);
                GdipFillPath(g, b.0, p.0);
                glifo(g, G_MUSICA, rc, rc.h * 0.36, BLANCO);
            }
        }
    }
}

pub fn dibujar_lienzo_alfa(g: *mut GpGraphics, src: &Lienzo, x: i32, y: i32, alfa: f32) {
    unsafe {
        let mut ia: *mut GpImageAttributes = null_mut();
        GdipCreateImageAttributes(&mut ia);
        let mut cm = ColorMatrix::default();
        cm.m[0] = 1.0;
        cm.m[6] = 1.0;
        cm.m[12] = 1.0;
        cm.m[18] = alfa;
        cm.m[24] = 1.0;
        GdipSetImageAttributesColorMatrix(
            ia,
            ColorAdjustTypeDefault,
            true,
            &cm,
            null(),
            ColorMatrixFlagsDefault,
        );
        GdipDrawImageRectRect(
            g,
            src.bmp as *mut GpImage,
            x as f32,
            y as f32,
            src.w as f32,
            src.h as f32,
            0.0,
            0.0,
            src.w as f32,
            src.h as f32,
            UnitPixel,
            ia,
            0,
            null_mut(),
        );
        GdipDisposeImageAttributes(ia);
    }
}

pub fn barra(g: *mut GpGraphics, pista: R, frac: f32, color: C, perilla: bool, resaltada: bool) {
    let alto = pista.h;
    rellenar(g, pista, alto / 2.0, argb(55, 255, 255, 255));
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        rellenar(
            g,
            r(pista.x, pista.y, (pista.w * frac).max(alto), alto),
            alto / 2.0,
            color,
        );
    }
    if perilla {
        let cx = pista.x + pista.w * frac;
        let cy = pista.y + alto / 2.0;
        let rr = if resaltada { 6.5 } else { 5.0 };
        elipse(
            g,
            r(cx - rr, cy - rr + 1.0, rr * 2.0, rr * 2.0),
            argb(70, 0, 0, 0),
        );
        elipse(g, r(cx - rr, cy - rr, rr * 2.0, rr * 2.0), BLANCO);
    }
}

pub fn crear_icono() -> windows::Win32::UI::WindowsAndMessaging::HICON {
    unsafe {
        let mut b: *mut GpBitmap = null_mut();
        GdipCreateBitmapFromScan0(32, 32, 0, PF_ARGB, None, &mut b);
        let mut g: *mut GpGraphics = null_mut();
        GdipGetImageGraphicsContext(b as *mut GpImage, &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
        rellenar(g, r(1.0, 8.0, 30.0, 16.0), 8.0, rgb(20, 20, 24));
        glifo(g, G_MUSICA, r(0.0, 8.0, 32.0, 16.0), 11.0, BLANCO);
        GdipDeleteGraphics(g);
        let mut h = Default::default();
        GdipCreateHICONFromBitmap(b, &mut h);
        GdipDisposeImage(b as *mut GpImage);
        h
    }
}
