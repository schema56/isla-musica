use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

static mut EP: Option<IAudioEndpointVolume> = None;

fn ep() -> &'static Option<IAudioEndpointVolume> {
    unsafe { &*std::ptr::addr_of!(EP) }
}

pub fn soltar() {
    unsafe {
        EP = None;
    }
}

pub fn reconectar() {
    unsafe {
        EP = None;
        let r = (|| -> windows::core::Result<IAudioEndpointVolume> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let d = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
        })();
        match r {
            Ok(e) => EP = Some(e),
            Err(e) => crate::util::log(&format!("Volumen: {}", e.message())),
        }
    }
}

pub fn leer() -> (f32, bool) {
    if let Some(e) = ep() {
        unsafe {
            let v = e.GetMasterVolumeLevelScalar();
            let m = e.GetMute();
            if let (Ok(v), Ok(m)) = (v, m) {
                return (v, m.as_bool());
            }
        }
    }
    (-1.0, false)
}

pub fn poner(v: f32) {
    if let Some(e) = ep() {
        unsafe {
            let _ = e.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null());
            let _ = e.SetMute(false, std::ptr::null());
        }
    }
}

pub fn alternar_mudo() {
    if let Some(e) = ep() {
        unsafe {
            if let Ok(m) = e.GetMute() {
                let _ = e.SetMute(!m.as_bool(), std::ptr::null());
            }
        }
    }
}
