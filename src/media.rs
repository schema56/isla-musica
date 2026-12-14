use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use windows::core::Interface;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::{DataReader, IInputStream, IRandomAccessStreamReference};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use crate::gfx::Img;
use crate::util::{ahora_secs, log, publicar, simular_tecla, Evento};

#[derive(Clone)]
pub struct InfoCancion {
    pub titulo: String,
    pub artista: String,
    pub fuente: String,
    pub portada: Option<Arc<Img>>,
    pub sonando: bool,
    pub posicion: f64,
    pub duracion: f64,
    pub leida_utc: f64,
}

impl InfoCancion {
    pub fn clave(&self) -> String {
        format!("{}|{}", self.titulo, self.artista)
    }
    pub fn tiene_progreso(&self) -> bool {
        self.duracion > 1.0
    }
    pub fn posicion_actual(&self) -> f64 {
        let mut p = self.posicion;
        if self.sonando {
            p += ahora_secs() - self.leida_utc;
        }
        if p < 0.0 {
            p = 0.0;
        }
        if p > self.duracion {
            p = self.duracion;
        }
        p
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Post {
    Ninguno,
    AlLeer { avisar: bool },
    Inicio,
}

pub enum Cmd {
    Leer {
        previa: Option<(String, Option<Arc<Img>>)>,
        post: Post,
    },
    CambiarSesion,
    Boton(usize),
    Buscar(f64),
}

pub fn iniciar() -> Sender<Cmd> {
    let (tx, rx) = channel();
    let tx2 = tx.clone();
    std::thread::spawn(move || ejecutar(rx, tx2));
    tx
}

struct Enganche {
    ses: GlobalSystemMediaTransportControlsSession,
    t1: i64,
    t2: i64,
}

fn ejecutar(rx: Receiver<Cmd>, tx: Sender<Cmd>) {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let mgr = match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|o| o.get())
    {
        Ok(m) => Some(m),
        Err(e) => {
            log(&format!("Inicio: {}", e));
            None
        }
    };
    let mut enganche: Option<Enganche> = None;
    if let Some(m) = &mgr {
        let tx_s = tx.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx_s.send(Cmd::CambiarSesion);
            Ok(())
        }));
        cambiar_sesion(m, &mut enganche);
    }
    publicar(Evento::MediaListo);

    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::CambiarSesion => {
                if let Some(m) = &mgr {
                    cambiar_sesion(m, &mut enganche);
                }
            }
            Cmd::Leer { previa, post } => {
                let info = mgr.as_ref().and_then(|m| {
                    leer(m, previa).unwrap_or_else(|e| {
                        log(&format!("Lectura: {}", e));
                        None
                    })
                });
                publicar(Evento::MediaLeida { info, post });
            }
            Cmd::Boton(i) => {
                let ses = mgr.as_ref().and_then(|m| m.GetCurrentSession().ok());
                match ses {
                    None => simular_tecla(i),
                    Some(s) => {
                        let r: windows::core::Result<bool> = match i {
                            0 => s.TrySkipPreviousAsync().and_then(|o| o.get()),
                            1 => s.TryTogglePlayPauseAsync().and_then(|o| o.get()),
                            _ => s.TrySkipNextAsync().and_then(|o| o.get()),
                        };
                        if let Err(e) = r {
                            log(&format!("Botón: {}", e));
                        }
                    }
                }
                publicar(Evento::BotonHecho);
            }
            Cmd::Buscar(frac) => {
                let r = (|| -> windows::core::Result<()> {
                    let s = match mgr.as_ref().and_then(|m| m.GetCurrentSession().ok()) {
                        Some(s) => s,
                        None => return Ok(()),
                    };
                    let t = s.GetTimelineProperties()?;
                    let ini = t.StartTime()?.Duration;
                    let fin = t.EndTime()?.Duration;
                    let destino = ((fin - ini) as f64 * frac) as i64;
                    let o = s.TryChangePlaybackPositionAsync(ini + destino)?;
                    o.get()?;
                    Ok(())
                })();
                if let Err(e) = r {
                    log(&format!("Buscar: {}", e));
                }
            }
        }
    }
}

fn cambiar_sesion(
    m: &GlobalSystemMediaTransportControlsSessionManager,
    enganche: &mut Option<Enganche>,
) {
    if let Some(e) = enganche.take() {
        let _ = e.ses.RemoveMediaPropertiesChanged(e.t1);
        let _ = e.ses.RemovePlaybackInfoChanged(e.t2);
    }
    if let Ok(s) = m.GetCurrentSession() {
        let t1 = s
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                publicar(Evento::Props);
                Ok(())
            }))
            .unwrap_or(0);
        let t2 = s
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                publicar(Evento::Estado);
                Ok(())
            }))
            .unwrap_or(0);
        *enganche = Some(Enganche { ses: s, t1, t2 });
    }
    publicar(Evento::Sesion);
}

fn leer(
    m: &GlobalSystemMediaTransportControlsSessionManager,
    previa: Option<(String, Option<Arc<Img>>)>,
) -> windows::core::Result<Option<InfoCancion>> {
    let s = match m.GetCurrentSession() {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    let p = s.TryGetMediaPropertiesAsync()?.get()?;
    let titulo = p.Title()?.to_string();
    let artista = p.Artist()?.to_string();
    let fuente = nombre_app(&s.SourceAppUserModelId()?.to_string());
    let sonando = s.GetPlaybackInfo()?.PlaybackStatus()?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;

    let t = s.GetTimelineProperties()?;
    let ini = t.StartTime()?.Duration;
    let fin = t.EndTime()?.Duration;
    let pos = t.Position()?.Duration;
    let duracion = (fin - ini) as f64 / 1e7;
    let posicion = (pos - ini) as f64 / 1e7;
    let ahora = ahora_secs();
    let mut leida = (t.LastUpdatedTime()?.UniversalTime - 116_444_736_000_000_000) as f64 / 1e7;
    if leida < 946_684_800.0 || leida > ahora {
        leida = ahora;
    }

    let mut c = InfoCancion {
        titulo,
        artista,
        fuente,
        portada: None,
        sonando,
        posicion,
        duracion,
        leida_utc: leida,
    };

    match previa {
        Some((clave, Some(img))) if clave == c.clave() => c.portada = Some(img),
        _ => {
            if let Ok(th) = p.Thumbnail() {
                match cargar_portada(&th) {
                    Ok(i) => c.portada = i.map(Arc::new),
                    Err(e) => log(&format!("Carátula: {}", e)),
                }
            }
        }
    }
    Ok(Some(c))
}

fn cargar_portada(th: &IRandomAccessStreamReference) -> windows::core::Result<Option<Img>> {
    let st = th.OpenReadAsync()?.get()?;
    let tam = st.Size()? as u32;
    if tam == 0 || tam > 40_000_000 {
        return Ok(None);
    }
    let ins: IInputStream = st.cast()?;
    let rd = DataReader::CreateDataReader(&ins)?;
    rd.LoadAsync(tam)?.get()?;
    let mut buf = vec![0u8; tam as usize];
    rd.ReadBytes(&mut buf)?;
    let _ = rd.DetachStream();
    Ok(Img::desde_bytes_portada(&buf))
}

pub fn nombre_app(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    let l = id.to_lowercase();
    if l.contains("spotify") {
        return "Spotify".into();
    }
    if l.contains("chrome") {
        return "Chrome".into();
    }
    if l.contains("msedge") {
        return "Edge".into();
    }
    if l.contains("firefox") || l.contains("308046b0af4a39cb") {
        return "Firefox".into();
    }
    if l.contains("opera") {
        return "Opera".into();
    }
    if l.contains("brave") {
        return "Brave".into();
    }
    if l.contains("zunemusic") || l.contains("mediaplayer") {
        return "Reproductor multimedia".into();
    }
    if l.contains("vlc") {
        return "VLC".into();
    }
    let mut n = id.to_string();
    if let Some(i) = n.rfind(|c| c == '\\' || c == '/') {
        n = n[i + 1..].to_string();
    }
    if let Some(i) = n.find('!') {
        n = n[i + 1..].to_string();
    }
    if n.to_lowercase().ends_with(".exe") {
        n.truncate(n.len() - 4);
    }
    let mut ch = n.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
        None => n,
    }
}
