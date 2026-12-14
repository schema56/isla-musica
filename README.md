# 🎵 Isla de música

Overlay multimedia para Windows 10/11 inspirado en la *Dynamic Island*, escrito en Rust.

Muestra la canción en reproducción en una píldora en la parte superior de la pantalla. Al pasar el mouse se despliega un panel translúcido con la carátula, los controles de reproducción y la lista de Spotify. Consume alrededor de 5 MB de RAM.

<p align="center">
  <img src="assets/pildora.png" alt="La isla cerrada" width="420"><br>
  <sub>Cerrada: la canción que suena, siempre a la vista</sub>
</p>

<p align="center">
  <img src="assets/panel.png" alt="El panel abierto" width="640"><br>
  <sub>Abierta: carátula, controles, me gusta, lista y volumen</sub>
</p>

---

## Características

- **Atajos globales** (F1, F2 y F3 por defecto) para anterior, pausa y siguiente, activos desde cualquier aplicación.
- **Carátula y colores dinámicos** que se adaptan a cada canción.
- **Integración con Spotify**: guardar en me gusta y ver la lista en reproducción.
- **Control de volumen y progreso** desde el panel.
- **Posición ajustable**: se arrastra horizontalmente y vuelve al centro con doble clic derecho.
- **Ventana de opciones** para transparencia, colores, tamaño, atajos, animaciones y comportamiento.

Compatible con Spotify, navegadores y cualquier reproductor que se integre con los controles multimedia de Windows.

---

## Inicio rápido

No necesitas compilar nada. Requiere Windows 10 u 11.

1. Descarga **`IslaMusica.exe`** desde la [última versión](https://github.com/schema56/isla-musica/releases/latest).
2. Guárdalo en una carpeta fija (por ejemplo `Documentos\IslaMusica`), ya que ahí se guardan tus preferencias.
3. Ábrelo con doble clic.

La isla aparece en la parte superior central de la pantalla y agrega un icono en la bandeja del sistema. Pasa el mouse sobre ella para abrir el panel.

> **Aviso de Windows:** el ejecutable no tiene firma digital, por lo que SmartScreen puede mostrar *"Windows protegió su PC"*. Selecciona **Más información → Ejecutar de todas formas**.

> Para iniciarla junto con Windows: **Opciones → General → Iniciar con Windows**.

## Compilar desde el código

Requiere [Rust](https://rustup.rs) (toolchain estable).

```powershell
git clone https://github.com/schema56/isla-musica.git
cd isla-musica
.\build.ps1
.\IslaMusica.exe
```

---

## Atajos

| Acción | Resultado |
|---|---|
| `F1` · `F2` · `F3` | Canción anterior · Pausa/Play · Siguiente |
| Pasar el mouse | Abre el panel |
| Mantener y arrastrar | Mueve la isla horizontalmente |
| Doble clic izquierdo | Abre Spotify |
| Doble clic derecho | Centra la isla |
| Clic en el engranaje | Abre las opciones |

Todos los atajos se pueden cambiar o desactivar en **Opciones → Atajos**.

---

## Conectar Spotify (opcional)

Necesario solo para **me gusta** y la **lista de reproducción**. El resto de funciones no lo requiere.

> Requiere una cuenta **Spotify Premium**.

1. En [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard), selecciona **Create app**.
2. Asigna un nombre y agrega exactamente este **Redirect URI**:
   ```
   http://127.0.0.1:8765/callback
   ```
3. Activa **Web API**, guarda y copia el **Client ID**.
4. En la isla, abre **Opciones → Spotify → Conectar…**, pega el Client ID y autoriza en el navegador.

Las credenciales se guardan cifradas localmente (DPAPI) y no se envían a terceros.

---

## Solución de problemas

<details>
<summary><b><code>cargo</code> no se reconoce como comando</b></summary>

Abre una terminal nueva después de instalar Rust. `build.ps1` también localiza `cargo` aunque no esté en el PATH.
</details>

<details>
<summary><b>PowerShell bloquea la ejecución de <code>build.ps1</code></b></summary>

Ejecuta el script omitiendo la política de ejecución:

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
```
</details>

<details>
<summary><b>Los atajos no responden</b></summary>

Otra aplicación ya registró esa combinación. Asigna otra en **Opciones → Atajos**.
</details>

<details>
<summary><b>El panel no es transparente</b></summary>

Activa **Configuración de Windows → Personalización → Colores → Efectos de transparencia**.
</details>

<details>
<summary><b>No se muestra la canción</b></summary>

El reproductor debe integrarse con los controles multimedia de Windows (los que aparecen al cambiar el volumen). Algunos reproductores antiguos no lo hacen.
</details>

<details>
<summary><b>Spotify sigue mostrando "+" después de dar me gusta</b></summary>

La aplicación de escritorio de Spotify no refresca ese estado. Al reiniciarla, la canción aparece guardada.
</details>

<details>
<summary><b>Con Daily Mix o daylist solo aparece "Próximas"</b></summary>

La API de Spotify no permite leer sus listas generadas automáticamente, por lo que se muestra la cola de reproducción. Las playlists propias se muestran completas.
</details>

<details>
<summary><b>Error al conectar Spotify</b></summary>

- Verifica que el Redirect URI sea **exactamente** `http://127.0.0.1:8765/callback` (con `127.0.0.1`, no `localhost`).
- La cuenta debe ser Premium.
- Para reconectar desde cero, cierra la isla, elimina `spotify.dat` y conecta de nuevo.
</details>

<details>
<summary><b>La isla se oculta en pantalla completa</b></summary>

Es el comportamiento por defecto en juegos y videos. Se desactiva en **Opciones → Comportamiento**.
</details>

<details>
<summary><b>SmartScreen o el antivirus bloquea el ejecutable</b></summary>

El ejecutable no tiene firma digital. En SmartScreen selecciona **Más información → Ejecutar de todas formas**; en el antivirus, agrega una excepción. También puedes compilarlo tú mismo desde el código.
</details>

<details>
<summary><b>El programa no se abre</b></summary>

Solo se permite una instancia. Revisa el icono en la bandeja del sistema, incluida el área de iconos ocultos.
</details>

---

## Desinstalar

1. **Opciones → General →** desactiva **Iniciar con Windows**.
2. Clic derecho en el icono de la bandeja → **Salir**.
3. Borra la carpeta donde guardaste el programa.

---

<details>
<summary><b>Para desarrolladores</b></summary>

### Hecho con

Rust y la API de Windows (GDI+, DWM, controles multimedia de Windows, Core Audio), sin frameworks de interfaz. Spotify se conecta por OAuth con PKCE, sin *client secret*, y el token se cifra con DPAPI.

### Opciones al iniciar

| Opción | Qué hace |
|---|---|
| `-opciones` | Abre la ventana de opciones (`-opciones=N` abre la categoría N, de 0 a 5) |
| `-conectar` | Abre la conexión con Spotify |
| `-prueba` | Muestra el panel unos segundos al iniciar |
| `-probarlista` | Abre el panel con la lista desplegada |
| `-medir` | Mide los cuadros por segundo de las animaciones |

### Archivos

| Archivo | Para qué sirve |
|---|---|
| `src/main.rs` | Inicio, icono de la bandeja y atajos |
| `src/pildora.rs` | La píldora de arriba |
| `src/panel.rs` | El panel abierto |
| `src/opciones.rs` | La ventana de opciones |
| `src/media.rs` | Lee la canción y envía los controles |
| `src/spotify.rs` | Me gusta, lista y conexión con Spotify |
| `src/audio.rs` | Volumen del sistema |
| `src/gfx.rs` | Todo lo que se dibuja |
| `src/cfg.rs` | Guarda tus preferencias en `isla.cfg` |

Las preferencias se guardan en `isla.cfg`, junto al programa, y los errores en `%TEMP%\isla_musica.log`.

</details>
