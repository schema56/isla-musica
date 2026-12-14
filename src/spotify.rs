use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Security::Cryptography::*;

use crate::gfx::{w, Img};
use crate::util::{aleatorio, dir_exe, log, publicar, Evento};

pub const PUERTO: u16 = 8765;
pub const REDIRECT: &str = "http://127.0.0.1:8765/callback";
const PERMISOS: &str = "user-library-read user-library-modify user-read-playback-state user-modify-playback-state user-read-currently-playing playlist-read-private playlist-read-collaborative";

#[derive(Clone, Default)]
pub struct Fila {
    pub uri: String,
    pub titulo: String,
    pub artista: String,
    pub imagen: String,
    pub duracion: f64,
}

pub struct ErrorSp {
    pub codigo: i32,
    pub msg: String,
}

#[derive(Default)]
pub struct Est {
    pub client_id: String,
    refresh: String,
    access: String,
    expira: Option<Instant>,
    pub pista_uri: String,
    pub pista_nombre: String,
    pub contexto_uri: String,
    pub contexto_tipo: String,
    pub album_nombre: String,
    pub album_imagen: String,
    pub me_gusta: bool,
    pub me_gusta_sabido: bool,
    pub sincronizado: Option<Instant>,
    pub lista: Vec<Fila>,
    pub lista_titulo: String,
    pub lista_estado: String,
    pub lista_contexto: String,
    pub es_cola: bool,
    cargando_lista: bool,
    lista_leida: Option<Instant>,
    sin_acceso: HashSet<String>,
    nombres: HashMap<String, String>,
}

static SP: LazyLock<Mutex<Est>> = LazyLock::new(|| Mutex::new(Est::default()));
static TOKEN_LOCK: Mutex<()> = Mutex::new(());
static IMGS: LazyLock<Mutex<(HashMap<String, (Arc<Img>, u64)>, HashSet<String>)>> =
    LazyLock::new(|| Mutex::new((HashMap::new(), HashSet::new())));
static AGENTE: OnceLock<ureq::Agent> = OnceLock::new();

pub fn st() -> std::sync::MutexGuard<'static, Est> {
    SP.lock().unwrap()
}

fn agente() -> &'static ureq::Agent {
    AGENTE.get_or_init(|| {
        let mut b = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(15))
            .max_idle_connections(2);
        if let Ok(c) = native_tls::TlsConnector::new() {
            b = b.tls_connector(Arc::new(c));
        }
        b.build()
    })
}

pub fn conectado() -> bool {
    let s = st();
    !s.client_id.is_empty() && !s.refresh.is_empty()
}
fn avisar() {
    publicar(Evento::SpCambio);
}

fn archivo() -> std::path::PathBuf {
    dir_exe().join("spotify.dat")
}

pub fn cargar() {
    let r = (|| -> Result<(), String> {
        let datos = std::fs::read(archivo()).map_err(|e| e.to_string())?;
        let mut entrada = CRYPT_INTEGER_BLOB {
            cbData: datos.len() as u32,
            pbData: datos.as_ptr() as *mut u8,
        };
        let mut salida = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(&mut entrada, None, None, None, None, 0, &mut salida)
                .map_err(|e| e.message())?;
            let b = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
            let _ = windows::Win32::Foundation::LocalFree(Some(
                windows::Win32::Foundation::HLOCAL(salida.pbData as *mut _),
            ));
            let t = String::from_utf8_lossy(&b).to_string();
            let mut partes = t.split('\n');
            let mut s = st();
            s.client_id = partes.next().unwrap_or("").trim().to_string();
            s.refresh = partes.next().unwrap_or("").trim().to_string();
        }
        Ok(())
    })();
    if let Err(e) = r {
        if archivo().exists() {
            log(&format!("Spotify cargar: {}", e));
        }
    }
}

fn guardar() {
    let texto = {
        let s = st();
        format!("{}\n{}", s.client_id, s.refresh)
    };
    let datos = texto.into_bytes();
    let mut entrada = CRYPT_INTEGER_BLOB {
        cbData: datos.len() as u32,
        pbData: datos.as_ptr() as *mut u8,
    };
    let mut salida = CRYPT_INTEGER_BLOB::default();
    unsafe {
        match CryptProtectData(
            &mut entrada,
            PCWSTR::null(),
            None,
            None,
            None,
            1,
            &mut salida,
        ) {
            Ok(()) => {
                let b = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize);
                if let Err(e) = std::fs::write(archivo(), b) {
                    log(&format!("Spotify guardar: {}", e));
                }
                let _ = windows::Win32::Foundation::LocalFree(Some(
                    windows::Win32::Foundation::HLOCAL(salida.pbData as *mut _),
                ));
            }
            Err(e) => log(&format!("Spotify guardar: {}", e.message())),
        }
    }
}

pub fn desconectar() {
    {
        let mut s = st();
        s.refresh.clear();
        s.access.clear();
        s.pista_uri.clear();
        s.me_gusta_sabido = false;
        s.lista = Vec::new();
    }
    guardar();
    avisar();
}

fn e(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{:02X}", b));
        }
    }
    o
}
fn desescapar(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                o.push(v);
                i += 3;
                continue;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&o).to_string()
}
fn b64url(b: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        if c.len() > 1 {
            o.push(T[(n >> 6) as usize & 63] as char);
        }
        if c.len() > 2 {
            o.push(T[n as usize & 63] as char);
        }
    }
    o
}
fn aleatorio_letras(n: usize) -> String {
    const L: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    aleatorio(n)
        .iter()
        .map(|x| L[*x as usize % L.len()] as char)
        .collect()
}

fn g<'a>(o: &'a Value, claves: &[&str]) -> Option<&'a Value> {
    let mut v = o;
    for k in claves {
        v = v.get(*k)?;
    }
    if v.is_null() {
        None
    } else {
        Some(v)
    }
}
fn s(o: &Value, claves: &[&str]) -> String {
    match g(o, claves) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Bool(b)) => (if *b { "True" } else { "False" }).to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
fn arr<'a>(o: Option<&'a Value>) -> &'a [Value] {
    o.and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[])
}

fn imagen_chica(imgs: Option<&Value>) -> String {
    let a = arr(imgs);
    match a.last() {
        Some(l) => s(l, &["url"]),
        None => String::new(),
    }
}

fn fila_de(tr: Option<&Value>, imagen: Option<&str>) -> Option<Fila> {
    let tr = tr?;
    if tr.is_null() {
        return None;
    }
    let uri = s(tr, &["uri"]);
    if uri.is_empty() {
        return None;
    }
    let mut f = Fila {
        uri,
        titulo: s(tr, &["name"]),
        ..Default::default()
    };
    let mut artistas: Vec<String> = arr(g(tr, &["artists"]))
        .iter()
        .map(|a| s(a, &["name"]))
        .collect();
    if artistas.is_empty() {
        artistas.push(s(tr, &["show", "name"]));
    }
    f.artista = artistas.join(", ");
    if let Some(d) = g(tr, &["duration_ms"]).and_then(|d| d.as_f64()) {
        f.duracion = d / 1000.0;
    }
    f.imagen = match imagen {
        Some(i) => i.to_string(),
        None => imagen_chica(g(tr, &["album", "images"])),
    };
    if f.imagen.is_empty() {
        f.imagen = imagen_chica(g(tr, &["images"]));
    }
    Some(f)
}

fn leer_error(r: ureq::Response) -> (i32, String) {
    let c = r.status() as i32;
    (c, r.into_string().unwrap_or_default())
}

fn token() -> Result<String, ErrorSp> {
    {
        let t = st();
        if !t.access.is_empty() && t.expira.map_or(false, |x| Instant::now() < x) {
            return Ok(t.access.clone());
        }
    }
    let _cerrojo = TOKEN_LOCK.lock().unwrap();
    let (cid, refresh) = {
        let t = st();
        if !t.access.is_empty() && t.expira.map_or(false, |x| Instant::now() < x) {
            return Ok(t.access.clone());
        }
        if t.refresh.is_empty() {
            return Err(ErrorSp {
                codigo: 401,
                msg: "Spotify no está conectado".into(),
            });
        }
        (t.client_id.clone(), t.refresh.clone())
    };
    let r = agente()
        .post("https://accounts.spotify.com/api/token")
        .send_form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", &cid),
        ]);
    match r {
        Ok(resp) => {
            let txt = resp.into_string().unwrap_or_default();
            let d: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
            let mut nuevo_refresh = false;
            {
                let mut t = st();
                t.access = s(&d, &["access_token"]);
                let ex = d
                    .get("expires_in")
                    .and_then(|x| x.as_f64())
                    .unwrap_or(3600.0)
                    - 60.0;
                t.expira = Some(Instant::now() + Duration::from_secs_f64(ex.max(1.0)));
                let nr = s(&d, &["refresh_token"]);
                if !nr.is_empty() {
                    t.refresh = nr;
                    nuevo_refresh = true;
                }
            }
            if nuevo_refresh {
                guardar();
            }
            Ok(st().access.clone())
        }
        Err(ureq::Error::Status(_, resp)) => {
            let (codigo, _) = leer_error(resp);
            if codigo == 400 {
                st().refresh.clear();
                guardar();
                avisar();
            }
            Err(ErrorSp {
                codigo,
                msg: "La sesión de Spotify venció; vuelve a conectar".into(),
            })
        }
        Err(ureq::Error::Transport(t)) => Err(ErrorSp {
            codigo: 0,
            msg: t.to_string(),
        }),
    }
}

fn api(metodo: &str, ruta: &str, cuerpo: Option<&str>) -> Result<Value, ErrorSp> {
    let tok = token()?;
    let url = if ruta.starts_with("http") {
        ruta.to_string()
    } else {
        format!("https://api.spotify.com/v1{}", ruta)
    };
    let req = agente()
        .request(metodo, &url)
        .set("Authorization", &format!("Bearer {}", tok));
    let res = match cuerpo {
        Some(c) => req.set("Content-Type", "application/json").send_string(c),
        None if metodo == "PUT" || metodo == "DELETE" || metodo == "POST" => req.send_string(""),
        None => req.call(),
    };
    match res {
        Ok(resp) => {
            let txt = resp.into_string().unwrap_or_default();
            if txt.trim().is_empty() {
                return Ok(Value::Null);
            }
            Ok(serde_json::from_str(&txt).unwrap_or(Value::Null))
        }
        Err(ureq::Error::Status(_, resp)) => {
            let (codigo, txt) = leer_error(resp);
            if codigo == 401 {
                st().access.clear();
            }
            let mut msg = format!("error {}", codigo);
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                let m = s(&v, &["error", "message"]);
                if !m.is_empty() {
                    msg = format!("{} ({})", m, codigo);
                }
            }
            Err(ErrorSp { codigo, msg })
        }
        Err(ureq::Error::Transport(t)) => Err(ErrorSp {
            codigo: 0,
            msg: t.to_string(),
        }),
    }
}

pub fn actualizar_ahora() {
    if !conectado() {
        return;
    }
    match api(
        "GET",
        "/me/player/currently-playing?additional_types=track,episode",
        None,
    ) {
        Ok(d) => {
            st().sincronizado = Some(Instant::now());
            let item = match g(&d, &["item"]) {
                Some(i) => i,
                None => {
                    {
                        let mut t = st();
                        t.pista_uri.clear();
                        t.pista_nombre.clear();
                        t.me_gusta_sabido = false;
                    }
                    avisar();
                    return;
                }
            };
            let uri = s(item, &["uri"]);
            let consultar = {
                let mut t = st();
                t.pista_nombre = s(item, &["name"]);
                t.album_nombre = s(item, &["album", "name"]);
                t.album_imagen = imagen_chica(g(item, &["album", "images"]));
                t.contexto_uri = s(&d, &["context", "uri"]);
                t.contexto_tipo = s(&d, &["context", "type"]);
                if uri != t.pista_uri || !t.me_gusta_sabido {
                    t.pista_uri = uri.clone();
                    t.me_gusta_sabido = false;
                    true
                } else {
                    false
                }
            };
            if consultar {
                if let Ok(r) = api(
                    "GET",
                    &format!("/me/library/contains?uris={}", e(&uri)),
                    None,
                ) {
                    if let Some(Value::Bool(b)) = arr(Some(&r)).first() {
                        let mut t = st();
                        t.me_gusta = *b;
                        t.me_gusta_sabido = true;
                    }
                }
            }
        }
        Err(x) => log(&format!("Spotify ahora: {}", x.msg)),
    }
    avisar();
}

pub fn alternar_me_gusta() -> Option<String> {
    let (vacia, sabido) = {
        let t = st();
        (t.pista_uri.is_empty(), t.me_gusta_sabido)
    };
    if vacia || !sabido {
        actualizar_ahora();
    }
    let (uri, nuevo) = {
        let mut t = st();
        if t.pista_uri.is_empty() {
            return Some("Spotify no está reproduciendo".into());
        }
        let nuevo = !t.me_gusta;
        t.me_gusta = nuevo;
        t.me_gusta_sabido = true;
        (t.pista_uri.clone(), nuevo)
    };
    avisar();
    match api(
        if nuevo { "PUT" } else { "DELETE" },
        &format!("/me/library?uris={}", e(&uri)),
        None,
    ) {
        Ok(_) => None,
        Err(x) => {
            st().me_gusta = !nuevo;
            avisar();
            log(&format!("Spotify me gusta: {}", x.msg));
            Some(format!("No se pudo: {}", x.msg))
        }
    }
}

const CAMPOS_ITEMS: &str = "next,items(item(uri,name,duration_ms,artists(name),album(images),show(name),images),track(uri,name,duration_ms,artists(name),album(images),show(name),images))";

fn nombre_playlist(id: &str) -> String {
    api("GET", &format!("/playlists/{}?fields=name", id), None)
        .map(|v| s(&v, &["name"]))
        .unwrap_or_default()
}

pub fn cargar_lista() {
    {
        let mut t = st();
        if t.cargando_lista {
            return;
        }
        t.cargando_lista = true;
    }
    let reloj = Instant::now();
    if let Err(x) = cargar_lista_int(&reloj) {
        let mut t = st();
        if t.lista.is_empty() {
            t.lista_estado = format!("No se pudo leer la lista: {}", x.msg);
        }
        drop(t);
        log(&format!("Lista: {}", x.msg));
        avisar();
    }
    st().cargando_lista = false;
    crate::compactar_heap();
}

fn cargar_lista_int(reloj: &Instant) -> Result<(), ErrorSp> {
    let viejo = st()
        .sincronizado
        .map_or(true, |t| t.elapsed().as_secs_f64() > 8.0);
    if viejo {
        actualizar_ahora();
    }
    let (contexto, tipo, album_nombre, album_imagen) = {
        let t = st();
        (
            t.contexto_uri.clone(),
            t.contexto_tipo.clone(),
            t.album_nombre.clone(),
            t.album_imagen.clone(),
        )
    };
    {
        let mut t = st();
        let mismo = !contexto.is_empty() && contexto == t.lista_contexto && !t.lista.is_empty();

        if mismo
            && !t.es_cola
            && t.lista_leida
                .map_or(false, |x| x.elapsed().as_secs_f64() < 180.0)
        {
            return Ok(());
        }
        if !mismo || t.lista.is_empty() {
            t.lista_estado = "Cargando…".into();
            if !mismo {
                t.lista = Vec::new();
            }
            drop(t);
            avisar();
        }
    }

    let mut filas: Vec<Fila> = Vec::new();
    let mut titulo = String::new();
    let mut ctx = String::new();
    let mut cola = false;
    let id = contexto.rsplit(':').next().unwrap_or("").to_string();
    let sin_acceso = st().sin_acceso.contains(&contexto);

    if tipo == "playlist" && !sin_acceso {
        let conocido = st().nombres.contains_key(&contexto);
        let mut t_nombre = if conocido {
            None
        } else {
            let id2 = id.clone();
            Some(std::thread::spawn(move || nombre_playlist(&id2)))
        };
        let r: Result<(), ErrorSp> = (|| {
            let mut url = format!(
                "/playlists/{}/items?limit=100&additional_types=track,episode&fields={}",
                id,
                e(CAMPOS_ITEMS)
            );
            let mut primera = true;
            while !url.is_empty() && filas.len() < 600 {
                let pg = api("GET", &url, None)?;
                for it in arr(g(&pg, &["items"])) {
                    if let Some(f) = fila_de(g(it, &["item"]).or_else(|| g(it, &["track"])), None) {
                        filas.push(f);
                    }
                }
                url = s(&pg, &["next"]);
                if primera {
                    primera = false;
                    if let Some(h) = t_nombre.take() {
                        let n = h.join().unwrap_or_default();
                        st().nombres.insert(contexto.clone(), n);
                    }
                    titulo = {
                        let t = st();
                        match t.nombres.get(&contexto) {
                            Some(n) if !n.is_empty() => n.clone(),
                            _ => "Playlist".into(),
                        }
                    };
                    publicar_lista(filas.clone(), &titulo, &contexto, false);
                }
            }
            Ok(())
        })();
        match r {
            Ok(()) => ctx = contexto.clone(),
            Err(x) => {
                log(&format!("Spotify playlist: {}", x.msg));
                if x.codigo == 404 || x.codigo == 403 {
                    st().sin_acceso.insert(contexto.clone());
                }
                filas.clear();
            }
        }
        if let Some(h) = t_nombre.take() {
            let n = h.join().unwrap_or_default();
            st().nombres.insert(contexto.clone(), n);
        }
    } else if tipo == "album" {
        let r: Result<(), ErrorSp> = (|| {
            let mut url = format!("/albums/{}/tracks?limit=50", id);
            while !url.is_empty() && filas.len() < 300 {
                let pg = api("GET", &url, None)?;
                for tr in arr(g(&pg, &["items"])) {
                    if let Some(f) = fila_de(Some(tr), Some(&album_imagen)) {
                        filas.push(f);
                    }
                }
                url = s(&pg, &["next"]);
            }
            Ok(())
        })();
        match r {
            Ok(()) => {
                titulo = if album_nombre.is_empty() {
                    "Álbum".into()
                } else {
                    album_nombre.clone()
                };
                ctx = contexto.clone();
            }
            Err(x) => {
                log(&format!("Spotify álbum: {}", x.msg));
                filas.clear();
            }
        }
    }

    if filas.is_empty() {
        if tipo == "playlist" && !st().nombres.contains_key(&contexto) {
            let n = nombre_playlist(&id);
            st().nombres.insert(contexto.clone(), n);
        }
        let q = api("GET", "/me/player/queue", None)?;
        if let Some(a) = fila_de(g(&q, &["currently_playing"]), None) {
            filas.push(a);
        }
        for tr in arr(g(&q, &["queue"])) {
            if let Some(f) = fila_de(Some(tr), None) {
                filas.push(f);
            }
        }
        let nombre = st().nombres.get(&contexto).cloned().unwrap_or_default();
        titulo = format!(
            "{}Próximas",
            if nombre.is_empty() {
                String::new()
            } else {
                format!("{}  ·  ", nombre)
            }
        );
        ctx = contexto.clone();
        cola = true;
    }

    let n = filas.len();
    publicar_lista(filas, &titulo, &ctx, cola);
    st().lista_leida = Some(Instant::now());
    log(&format!(
        "Lista: tipo={} titulo={} filas={} en {} ms",
        tipo,
        titulo,
        n,
        reloj.elapsed().as_millis()
    ));
    Ok(())
}

fn publicar_lista(filas: Vec<Fila>, titulo: &str, ctx: &str, cola: bool) {
    let urls: Vec<String> = filas.iter().take(14).map(|f| f.imagen.clone()).collect();
    {
        let mut t = st();
        if ctx != t.lista_contexto {
            limpiar_imagenes();
        }
        t.lista_estado = if filas.is_empty() {
            "No hay canciones para mostrar".into()
        } else {
            String::new()
        };
        t.lista = filas;
        t.lista_titulo = titulo.to_string();
        t.lista_contexto = ctx.to_string();
        t.es_cola = cola;
    }

    for u in urls {
        imagen(&u);
    }
    avisar();
}

pub fn reproducir(f: &Fila) -> Option<String> {
    let lc = st().lista_contexto.clone();
    let cuerpo = if !lc.is_empty() {
        json!({"context_uri": lc, "offset": {"uri": f.uri}}).to_string()
    } else {
        json!({"uris": [f.uri]}).to_string()
    };
    let mapear = |x: ErrorSp| -> String {
        if x.codigo == 404 {
            "Abre Spotify para reproducir".into()
        } else if x.codigo == 403 {
            "Spotify no dejó reproducir".into()
        } else {
            x.msg
        }
    };
    let mut sola = false;
    if let Err(x) = api("PUT", "/me/player/play", Some(&cuerpo)) {
        if x.codigo == 404 || lc.is_empty() {
            return Some(mapear(x));
        }
        sola = true;
    }
    if sola {
        if let Err(x) = api(
            "PUT",
            "/me/player/play",
            Some(&json!({"uris": [f.uri]}).to_string()),
        ) {
            return Some(mapear(x));
        }
    }
    {
        let mut t = st();
        t.pista_uri = f.uri.clone();
        t.me_gusta_sabido = false;
    }
    avisar();
    None
}

pub fn imagen(url: &str) -> Option<Arc<Img>> {
    if url.is_empty() {
        return None;
    }
    let mut m = IMGS.lock().unwrap();
    *ULTIMO_USO.lock().unwrap() = Some(Instant::now());
    let tick = USO.fetch_add(1, Ordering::Relaxed);
    if let Some(i) = m.0.get_mut(url) {
        i.1 = tick;
        return Some(i.0.clone());
    }
    if m.1.insert(url.to_string()) {
        encolar(url.to_string());
    }
    None
}

static USO: AtomicU64 = AtomicU64::new(0);
static ULTIMO_USO: Mutex<Option<Instant>> = Mutex::new(None);
const MAX_IMGS: usize = 100;

fn recortar_imagenes(m: &mut (HashMap<String, (Arc<Img>, u64)>, HashSet<String>)) {
    while m.0.len() > MAX_IMGS {
        let viejo = m.0.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone());
        match viejo {
            Some(k) => {
                m.0.remove(&k);
                m.1.remove(&k);
            }
            None => break,
        }
    }
}

pub fn soltar_imagenes_inactivas() {
    let inactivo = ULTIMO_USO
        .lock()
        .unwrap()
        .map_or(true, |t| t.elapsed().as_secs() >= 90);
    if !inactivo {
        return;
    }
    let hay = {
        let m = IMGS.lock().unwrap();
        !m.0.is_empty() || !m.1.is_empty()
    };
    if hay {
        limpiar_imagenes();
        crate::compactar_heap();
    }
}

static COLA: LazyLock<(Mutex<(VecDeque<String>, usize)>, Condvar)> =
    LazyLock::new(|| (Mutex::new((VecDeque::new(), 0)), Condvar::new()));
const TRABAJADORES: usize = 2;

fn encolar(u: String) {
    let mut c = COLA.0.lock().unwrap();
    c.0.push_back(u);
    if c.1 < TRABAJADORES {
        if std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(trabajador)
            .is_ok()
        {
            c.1 += 1;
        }
    }
    COLA.1.notify_one();
}

fn trabajador() {
    loop {
        let url = {
            let mut c = COLA.0.lock().unwrap();
            loop {
                if let Some(u) = c.0.pop_front() {
                    break Some(u);
                }
                let (g, r) = COLA.1.wait_timeout(c, Duration::from_secs(10)).unwrap();
                c = g;
                if r.timed_out() && c.0.is_empty() {
                    c.1 -= 1;
                    break None;
                }
            }
        };
        match url {
            Some(u) => descargar(&u),
            None => {
                crate::compactar_heap();
                return;
            }
        }
    }
}

fn descargar(url: &str) {
    let r = agente().get(url).call();
    if let Ok(resp) = r {
        let mut datos = Vec::new();
        if resp
            .into_reader()
            .take(4_000_000)
            .read_to_end(&mut datos)
            .is_ok()
        {
            if let Some(i) = Img::desde_bytes(&datos, Some(48)) {
                let mut m = IMGS.lock().unwrap();
                let tick = USO.fetch_add(1, Ordering::Relaxed);
                m.0.insert(url.to_string(), (Arc::new(i), tick));
                recortar_imagenes(&mut m);
                drop(m);
                avisar();
            }
        }
    }
}

fn limpiar_imagenes() {
    let mut m = IMGS.lock().unwrap();
    m.0.clear();
    m.1.clear();
    COLA.0.lock().unwrap().0.clear();
}

pub fn conectar(client_id: &str) -> Option<String> {
    let verificador = aleatorio_letras(64);
    let desafio = b64url(&Sha256::digest(verificador.as_bytes()));
    let estado = aleatorio_letras(16);

    let escucha = match TcpListener::bind(("127.0.0.1", PUERTO)) {
        Ok(l) => l,
        Err(x) => return Some(format!("No se pudo abrir el puerto {}: {}", PUERTO, x)),
    };
    let _ = escucha.set_nonblocking(true);
    let url = format!("https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
                      e(client_id), e(REDIRECT), desafio, estado, e(PERMISOS));
    abrir_url(&url);

    let mut codigo: Option<String> = None;
    let mut error: Option<String> = None;
    let limite = Instant::now() + Duration::from_secs(300);
    while codigo.is_none() && error.is_none() {
        if Instant::now() > limite {
            return Some("Se acabó el tiempo de espera (5 min).".into());
        }
        let mut cli = match escucha.accept() {
            Ok((c, _)) => c,
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let _ = cli.set_nonblocking(false);
        let _ = cli.set_read_timeout(Some(Duration::from_secs(5)));
        let pedido = leer_pedido(&mut cli);
        let ruta = pedido
            .lines()
            .next()
            .unwrap_or("")
            .split(' ')
            .nth(1)
            .unwrap_or("")
            .to_string();
        let html: String;
        if ruta.starts_with("/callback") {
            let q = consulta(&ruta);
            if q.get("state") != Some(&estado) {
                error = Some("La respuesta no coincide; intenta de nuevo.".into());
            } else if let Some(v) = q.get("error") {
                error = Some(if v == "access_denied" {
                    "Cancelaste la autorización.".into()
                } else {
                    format!("Spotify respondió: {}", v)
                });
            } else if let Some(v) = q.get("code") {
                codigo = Some(v.clone());
            } else {
                error = Some("Spotify no envió el código.".into());
            }
            html = if codigo.is_some() {
                "Listo: la isla ya est&aacute; conectada a Spotify. Puedes cerrar esta pesta&ntilde;a.".into()
            } else {
                format!(
                    "No se pudo conectar: {}",
                    error
                        .clone()
                        .unwrap_or_default()
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                )
            };
        } else {
            html = String::new();
        }
        let cuerpo = format!("<!doctype html><meta charset=utf-8><body style=\"font-family:Segoe UI;background:#121214;color:#fff;display:flex;height:90vh;align-items:center;justify-content:center;font-size:20px\">{}</body>", html);
        let resp = format!("HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                           if html.is_empty() { "404 Not Found" } else { "200 OK" }, cuerpo.len(), cuerpo);
        let _ = cli.write_all(resp.as_bytes());
    }
    if let Some(x) = error {
        return Some(x);
    }
    drop(escucha);

    let r = agente()
        .post("https://accounts.spotify.com/api/token")
        .send_form(&[
            ("grant_type", "authorization_code"),
            ("code", &codigo.unwrap()),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id),
            ("code_verifier", &verificador),
        ]);
    match r {
        Ok(resp) => {
            let txt = resp.into_string().unwrap_or_default();
            let d: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
            {
                let mut t = st();
                t.client_id = client_id.to_string();
                t.access = s(&d, &["access_token"]);
                t.refresh = s(&d, &["refresh_token"]);
                let ex = d
                    .get("expires_in")
                    .and_then(|x| x.as_f64())
                    .unwrap_or(3600.0)
                    - 60.0;
                t.expira = Some(Instant::now() + Duration::from_secs_f64(ex.max(1.0)));
            }
            guardar();
            avisar();
            None
        }
        Err(ureq::Error::Status(_, resp)) => {
            let (_, txt) = leer_error(resp);
            Some(format!("Error al pedir el token: {}", txt))
        }
        Err(ureq::Error::Transport(t)) => Some(format!("Error: {}", t)),
    }
}

fn leer_pedido(cli: &mut std::net::TcpStream) -> String {
    let mut buf = vec![0u8; 16384];
    let mut total = 0;
    while total < buf.len() {
        match cli.read(&mut buf[total..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                total += n;
                if buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
        }
    }
    String::from_utf8_lossy(&buf[..total]).to_string()
}

fn consulta(ruta: &str) -> HashMap<String, String> {
    let mut q = HashMap::new();
    if let Some(i) = ruta.find('?') {
        for par in ruta[i + 1..].split('&') {
            if let Some(j) = par.find('=') {
                if j == 0 {
                    continue;
                }
                q.insert(
                    desescapar(&par[..j]),
                    desescapar(&par[j + 1..].replace('+', " ")),
                );
            }
        }
    }
    q
}

pub fn abrir_url(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let u = w(url);
    let op = w("open");
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(u.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}
