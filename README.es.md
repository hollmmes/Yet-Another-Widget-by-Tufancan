<div align="center">

# Monitor de uso de IA

**Un pequeño widget de escritorio que muestra los límites por horas y semanales de tus cuentas de Claude y ChatGPT.**

[Türkçe](README.md) · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · **Español** · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/desktop-en.png" width="760" alt="El widget y el icono de la bandeja en el escritorio">

<img src="docs/images/widget-en.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/detailed-en.png" width="260" alt="Vista detallada">

</div>

## ¿Para qué sirve?
Si tienes varias cuentas de Claude o ChatGPT, ve de un vistazo cuánto te queda en cada una:

- **Uso de 5 horas**: barra, porcentaje y tiempo hasta el reinicio
- **Restante semanal**: se vuelve amarillo y luego rojo cuando queda poco
- **Cuentas ilimitadas**: por ejemplo 4 de ChatGPT + 2 de Claude

## Instalación
1. Descarga **`ai-kullanim-takip.exe`** desde [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest).
2. Ejecútalo: se instala solo y aparece en el **menú Inicio** y en **Configuración → Aplicaciones**. Después puedes borrar el archivo descargado.
3. Pasa el ratón por el widget → **➕** → elige el servicio → inicia sesión en el navegador. Listo.

> La aplicación no está firmada, así que Windows puede avisar la primera vez: **Más información → Ejecutar de todas formas**.

Con Rust instalado: `cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## Funciones
| | |
|---|---|
| 🪟 **Widget de cristal esmerilado** | Siempre visible, arrastra para moverlo, doble clic para la vista detallada |
| 🔔 **Icono en la bandeja** | Anillo de uso junto al reloj; clic para mostrar/ocultar, clic derecho para el menú |
| ➖ **Minimizar** | A la bandeja o a la barra de tareas |
| 🔑 **Inicio de sesión en un clic** | Nunca escribes la contraseña en la app: se inicia sesión en el navegador |
| ↕️ **Tu propio orden** | Arrastra las cuentas en los ajustes |
| 🟢 **Insignia de cuenta activa** | Una insignia **CLI** marca la cuenta con sesión abierta en Codex CLI o Claude Code |
| 🌍 **6 idiomas** | Türkçe, English, 中文, Русский, Español, Deutsch |
| ⬆️ **Actualización automática** | Con un clic, verificada con SHA-256 |
| 🚀 **Iniciar con Windows** | Opcional |

<div align="center">
<img src="docs/images/settings-en.png" width="300" alt="Cuentas"> &nbsp; <img src="docs/images/appearance-en.png" width="300" alt="Apariencia">
</div>

## Hoja de ruta — la «Isla»
El proyecto empezó como un widget de uso de IA. El siguiente paso: una **isla** flotante en la parte superior
central de la pantalla, al estilo de la Dynamic Island de macOS.

| Etapa | Contenido | Estado |
|---|---|---|
| 0 | Widget de uso de IA: varias cuentas, bandeja, 6 idiomas, actualización automática, autoinstalación | ✅ v0.7.1 |
| 1 | **Base de la isla:** cápsula arriba que se abre con animación elástica al pasar el ratón o hacer clic, autoocultar, atajo de teclado, varios monitores | ⏳ siguiente |
| 2 | **Módulos:** uso de IA · 🎵 **Reproductor de música** (título, artista, portada, controles) · 📅 **Reloj, fecha, calendario** · 📝 **Notas rápidas** · ⏱️ **Temporizadores y cronómetro** | planeado |
| 3 | **Sistema:** gráficas de CPU/RAM/red, batería, notificaciones en la isla, descargas, indicador de micrófono/cámara | planeado |
| 4 | **Personalización:** activar y ordenar módulos, temas, plugins | idea |

Inspirado en [notchX](https://github.com/rahozosman/notchX); no tiene licencia, así que no se usa su código: todo se escribe desde cero en Rust.

**Documentación:** [Registro de cambios](CHANGELOG.md) (en turco) · [Notas de desarrollo](docs/GELISTIRME.md) (en turco)

## Privacidad
- Los inicios de sesión se guardan **solo en tu equipo** (`%APPDATA%\AiUsageWidget`).
- La app solo se conecta a Anthropic, OpenAI y GitHub (actualizaciones). Sin anuncios, analítica ni telemetría.
- Los endpoints usados no son oficiales; si los servicios los cambian, puede hacer falta una actualización.

## Ayuda con la traducción
Todos los textos están en un solo archivo: [`src/i18n.rs`](src/i18n.rs). Añade tu idioma a `LANGS`, añade una columna a cada fila y abre un pull request. Los textos que falten se muestran en inglés.

## Código abierto
Licencia MIT, escrito en Rust ([egui](https://github.com/emilk/egui)). Errores e ideas: [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues).
