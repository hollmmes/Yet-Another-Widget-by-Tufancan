<div align="center">

<img src="assets/icon-256.png" width="96" alt="">

# Yet Another Widget by Tufancan

**Una isla al estilo Dynamic Island para Windows.** Vive en el borde superior de la pantalla: música, letras,
vídeo, límites de uso de IA, baterías de dispositivos, notificaciones y un pomodoro en un solo lugar.

[Türkçe](README.md) · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · **Español** · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/Yet-Another-Widget-by-Tufancan)](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/island-media-en.png" width="600" alt="Isla abierta: lo que suena con la letra sincronizada">

<img src="docs/images/island-ai-en.png" width="400" alt="Límites de IA"> &nbsp; <img src="docs/images/island-focus-en.png" width="400" alt="Pomodoro">

</div>

## ¿Qué incluye?
| | |
|---|---|
| 🏝️ **Isla** | Una cápsula negra colgando del borde superior. Al pasar el ratón se abre con un rebote; al alejarte se cierra; con un clic se queda abierta. Se arrastra por el borde (se ajusta al centro) y puedes elegir el monitor. |
| 🎵 **Multimedia** | YouTube Music, Spotify y todo lo que aparece en el panel multimedia de Windows: portada, título, artista, progreso, anterior / reproducir / siguiente. Cerrada: portada, título y barras que bailan. |
| 🎤 **Letras sincronizadas** | La línea actual en el centro, avanzando con la canción ([LRCLIB](https://lrclib.net)). Un botón las activa o desactiva. |
| 📎 **Vídeo** | El clip de la portada trae a la isla el vídeo que estás viendo, con los controles encima. Mejor con *imagen en imagen* en YouTube. |
| 🤖 **Límites de IA** | Uso de 5 horas y semanal de varias cuentas de Claude y ChatGPT, con el tiempo hasta el reinicio. Cerrada: las cuentas activas ahora en Codex CLI / Claude Code. |
| 🔋 **Baterías** | Ratones ATK / Compx con receptor de 2,4 GHz; aviso cuando queda poca. |
| 🔔 **Notificaciones** | Límite renovado, límite casi agotado, batería baja, pomodoro terminado. Una insignia **+N** hasta que las mires. |
| ⏱️ **Enfoque (pomodoro)** | 25/5, 50/10, 15/3; mientras corre, la isla cerrada muestra el tiempo restante. |
| 🪟 **Widget clásico** | El widget de cristal esmerilado sigue disponible. |
| 🌍 **6 idiomas** · ⬆️ **Actualización automática** · 🚀 **Iniciar con Windows** | |

## Instalación
1. Descarga **`yet-another-widget.exe`** desde [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest).
2. Ejecútalo: se instala solo y aparece en el **menú Inicio** y en **Configuración → Aplicaciones**.
3. Activa **Ajustes → Apariencia → Modo isla**. Para cuentas de IA: en la página **IA** pulsa **+** → elige el servicio → inicia sesión en el navegador.

> La app no está firmada; Windows puede avisar la primera vez: **Más información → Ejecutar de todas formas**.
>
> **¿Usas Monitor de uso de IA (0.x)?** Actualiza desde la app; tus sesiones y ajustes se conservan.

## Privacidad
- Las sesiones y los ajustes se quedan **en tu equipo** (`%APPDATA%\AiUsageWidget`).
- Solo se conecta a Anthropic y OpenAI (límites), GitHub (actualizaciones) y lrclib.net (letras: solo título,
  artista y duración). Sin anuncios, analítica ni telemetría.
- El vídeo y la batería del ratón son totalmente locales: el vídeo es una vista previa en vivo de Windows; no se guarda ni se envía ninguna imagen.

## Hoja de ruta
| | Estado |
|---|---|
| Isla, multimedia + letras + vídeo, límites de IA, batería del ratón, notificaciones, pomodoro | ✅ 1.0 |
| Baterías Bluetooth (auriculares…), más marcas de ratones / auriculares | ⏳ siguiente |
| Información del sistema (CPU / RAM / red), notas rápidas, calendario | planeado |

Inspirado en [notchX](https://github.com/rahozosman/notchX); no tiene licencia, así que no se usa su código.

**Documentación:** [Registro de cambios](CHANGELOG.md) (en turco) · [Notas de desarrollo](docs/GELISTIRME.md) (en turco)

## Ayuda con la traducción
Todos los textos están en [`src/i18n.rs`](src/i18n.rs): añade tu idioma a `LANGS`, una columna a cada fila y abre un pull request.

## Código abierto
Licencia MIT, escrito en Rust ([egui](https://github.com/emilk/egui)). Errores e ideas: [Issues](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/issues).
