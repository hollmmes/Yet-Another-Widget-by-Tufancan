<div align="center">

# KI-Nutzungsmonitor

**Ein kleines Desktop-Widget, das die stündlichen und wöchentlichen Limits deiner Claude- und ChatGPT-Konten anzeigt.**

[Türkçe](README.md) · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · **Deutsch**

[![Release](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/desktop-en.png" width="760" alt="Widget und Infobereich-Symbol auf dem Desktop">

<img src="docs/images/widget-en.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/detailed-en.png" width="260" alt="Detailansicht">

</div>

## Wofür ist das?
Wenn du mehrere Claude- oder ChatGPT-Konten hast, siehst du auf einen Blick, wie viel bei jedem noch übrig ist:

- **5-Stunden-Nutzung** – Balken, Prozent und Zeit bis zum Zurücksetzen
- **Wöchentlich übrig** – wird gelb und dann rot, wenn es knapp wird
- **Beliebig viele Konten** – z. B. 4× ChatGPT + 2× Claude

## Installation
1. Lade **`ai-kullanim-takip.exe`** unter [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest) herunter.
2. Starte sie – sie installiert sich selbst und erscheint im **Startmenü** und unter **Einstellungen → Apps**. Die heruntergeladene Datei kannst du danach löschen.
3. Mit der Maus über das Widget → **➕** → Dienst wählen → im Browser anmelden. Fertig.

> Die App ist nicht signiert, daher kann Windows beim ersten Start warnen: **Weitere Informationen → Trotzdem ausführen**.

Mit installiertem Rust: `cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## Funktionen
| | |
|---|---|
| 🪟 **Milchglas-Widget** | Immer im Vordergrund, per Ziehen verschieben, Doppelklick für die Detailansicht |
| 🔔 **Symbol im Infobereich** | Nutzungsring neben der Uhr; Klick zeigt/verbirgt, Rechtsklick öffnet das Menü |
| ➖ **Minimieren** | In den Infobereich oder die Taskleiste |
| 🔑 **Anmelden mit einem Klick** | Das Passwort gibst du nie in der App ein – die Anmeldung läuft im Browser |
| ↕️ **Eigene Reihenfolge** | Konten in den Einstellungen per Ziehen sortieren |
| 🟢 **Aktives Konto** | Ein **CLI**-Abzeichen markiert das Konto, das gerade in der Codex CLI oder Claude Code angemeldet ist |
| 🌍 **6 Sprachen** | Türkçe, English, 中文, Русский, Español, Deutsch |
| ⬆️ **Automatische Updates** | Mit einem Klick, per SHA-256 geprüft |
| 🚀 **Mit Windows starten** | Optional |

<div align="center">
<img src="docs/images/settings-en.png" width="300" alt="Konten"> &nbsp; <img src="docs/images/appearance-en.png" width="300" alt="Darstellung">
</div>

## Roadmap – die „Insel“
Das Projekt begann als KI-Nutzungs-Widget. Als Nächstes wird daraus eine schwebende **Insel** oben in der
Bildschirmmitte, im Stil der Dynamic Island von macOS.

| Phase | Inhalt | Status |
|---|---|---|
| 0 | KI-Nutzungs-Widget: mehrere Konten, Infobereich, 6 Sprachen, Auto-Update, Selbstinstallation | ✅ v0.7.1 |
| 1 | **Insel-Grundgerüst:** Kapsel oben, öffnet sich federnd bei Hover/Klick, Auto-Ausblenden, Tastenkürzel, mehrere Monitore | ⏳ als Nächstes |
| 2 | **Module:** KI-Nutzung · 🎵 **Musikplayer** (Titel, Interpret, Cover, Steuerung) · 📅 **Uhr, Datum, Kalender** · 📝 **Schnellnotizen** · ⏱️ **Timer & Stoppuhr** | geplant |
| 3 | **System:** CPU/RAM/Netzwerk-Graphen, Akku, Benachrichtigungen in der Insel, Downloads, Mikrofon/Kamera-Anzeige | geplant |
| 4 | **Personalisierung:** Module ein/aus und sortieren, Themes, Plugins | Idee |

Inspiriert von [notchX](https://github.com/rahozosman/notchX); es hat keine Lizenz, daher wird kein Code davon verwendet – alles wird von Grund auf in Rust geschrieben.

**Doku:** [Änderungsprotokoll](CHANGELOG.md) (Türkisch) · [Entwicklungsnotizen](docs/GELISTIRME.md) (Türkisch)

## Datenschutz
- Anmeldungen werden **nur auf deinem Computer** gespeichert (`%APPDATA%\AiUsageWidget`).
- Die App verbindet sich nur mit Anthropic, OpenAI und GitHub (Updates). Keine Werbung, Analyse oder Telemetrie.
- Die verwendeten Endpunkte sind inoffiziell; ändern die Dienste sie, kann ein Update nötig sein.

## Beim Übersetzen helfen
Alle Texte stehen in einer Datei: [`src/i18n.rs`](src/i18n.rs). Sprache zu `LANGS` hinzufügen, jeder Zeile eine Spalte geben und einen Pull Request öffnen. Fehlende Texte erscheinen auf Englisch.

## Open Source
MIT-Lizenz, geschrieben in Rust ([egui](https://github.com/emilk/egui)). Fehler und Ideen: [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues).
