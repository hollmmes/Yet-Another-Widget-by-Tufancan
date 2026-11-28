<div align="center">

<img src="assets/icon-256.png" width="96" alt="">

# Yet Another Widget by Tufancan

**Eine Insel im Stil der Dynamic Island für Windows.** Sie sitzt am oberen Bildschirmrand: Musik, Songtexte,
Video, KI-Nutzungslimits, Akkustände, Benachrichtigungen und ein Pomodoro-Timer an einem Ort.

[Türkçe](README.md) · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · **Deutsch**

[![Release](https://img.shields.io/github/v/release/hollmmes/Yet-Another-Widget-by-Tufancan)](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/island-media-en.png" width="600" alt="Offene Insel: aktueller Titel mit synchronem Songtext">

<img src="docs/images/island-ai-en.png" width="400" alt="KI-Limits"> &nbsp; <img src="docs/images/island-focus-en.png" width="400" alt="Pomodoro">

</div>

## Was steckt drin?
| | |
|---|---|
| 🏝️ **Insel** | Schwarze Kapsel am oberen Rand. Beim Darüberfahren öffnet sie sich federnd, beim Wegbewegen schließt sie sich; Klick hält sie offen. Am Rand verschiebbar (rastet in der Mitte ein), Monitor wählbar. |
| 🎵 **Medien** | YouTube Music, Spotify und alles im Windows-Medienfenster: Cover, Titel, Interpret, Fortschritt, Zurück / Abspielen / Weiter. Geschlossen: Cover, Titel und tanzende Balken. |
| 🎤 **Synchrone Songtexte** | Die aktuelle Zeile in der Mitte, sie läuft mit dem Song mit ([LRCLIB](https://lrclib.net)). Per Knopf ein- und ausschaltbar. |
| 📎 **Video** | Die Büroklammer auf dem Cover holt das laufende Video in die Insel, die Steuerung liegt darüber. Am besten mit *Bild im Bild* in YouTube. |
| 🤖 **KI-Limits** | 5-Stunden- und Wochennutzung mehrerer Claude- und ChatGPT-Konten mit Zeit bis zum Zurücksetzen. Geschlossen: die Konten, die gerade in Codex CLI / Claude Code angemeldet sind. |
| 🔋 **Akkustände** | ATK-/Compx-Mäuse mit 2,4-GHz-Empfänger; Warnung bei niedrigem Stand. |
| 🔔 **Benachrichtigungen** | Limit erneuert, Limit fast erreicht, Akku schwach, Pomodoro fertig. Ein **+N**-Abzeichen bleibt, bis du nachsiehst. |
| ⏱️ **Fokus (Pomodoro)** | 25/5, 50/10, 15/3; während er läuft, zeigt die geschlossene Insel die Restzeit. |
| 🪟 **Klassisches Widget** | Das alte Milchglas-Widget gibt es weiterhin. |
| 🌍 **6 Sprachen** · ⬆️ **Auto-Update** · 🚀 **Mit Windows starten** | |

## Installation
1. **`yet-another-widget.exe`** unter [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest) herunterladen.
2. Starten – es installiert sich selbst und erscheint im **Startmenü** und unter **Einstellungen → Apps**.
3. **Einstellungen → Darstellung → Insel-Modus** einschalten. KI-Konten: auf der **KI**-Seite **+** → Dienst wählen → im Browser anmelden.

> Die App ist nicht signiert; Windows kann beim ersten Start warnen: **Weitere Informationen → Trotzdem ausführen**.
>
> **Du nutzt KI-Nutzungsmonitor (0.x)?** Einfach in der App aktualisieren; Anmeldungen und Einstellungen bleiben erhalten.

## Datenschutz
- Anmeldungen und Einstellungen bleiben **auf deinem Computer** (`%APPDATA%\AiUsageWidget`).
- Verbindungen nur zu Anthropic und OpenAI (Limits), GitHub (Updates) und lrclib.net (Songtexte: nur Titel,
  Interpret und Länge). Keine Werbung, Analyse oder Telemetrie.
- Video und Maus-Akku sind rein lokal: das Video ist eine Live-Vorschau von Windows; nichts wird gespeichert oder gesendet.

## Roadmap
| | Status |
|---|---|
| Insel, Medien + Songtexte + Video, KI-Limits, Maus-Akku, Benachrichtigungen, Pomodoro | ✅ 1.0 |
| Bluetooth-Akkustände (Headsets …), weitere Maus-/Headset-Marken | ⏳ als Nächstes |
| Systeminfos (CPU / RAM / Netzwerk), Schnellnotizen, Kalender | geplant |

Inspiriert von [notchX](https://github.com/rahozosman/notchX); ohne Lizenz, daher wird kein Code davon verwendet.

**Doku:** [Änderungsprotokoll](CHANGELOG.md) (Türkisch) · [Entwicklungsnotizen](docs/GELISTIRME.md) (Türkisch)

## Beim Übersetzen helfen
Alle Texte stehen in [`src/i18n.rs`](src/i18n.rs): Sprache zu `LANGS` hinzufügen, jeder Zeile eine Spalte geben, Pull Request öffnen.

## Open Source
MIT-Lizenz, geschrieben in Rust ([egui](https://github.com/emilk/egui)). Fehler und Ideen: [Issues](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/issues).
