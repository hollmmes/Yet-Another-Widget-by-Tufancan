<div align="center">

<img src="assets/icon-256.png" width="96" alt="">

# Yet Another Widget by Tufancan

**A Dynamic-Island-style island for Windows.** It sits at the top edge of the screen: music, lyrics, video,
AI usage limits, device batteries, notifications and a pomodoro timer in one place.

[Türkçe](README.md) · **English** · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/Yet-Another-Widget-by-Tufancan)](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)
![Rust](https://img.shields.io/badge/Rust-open%20source-orange)

<img src="docs/images/island-media-en.png" width="600" alt="Open island: now playing with synced lyrics">

<img src="docs/images/island-ai-en.png" width="400" alt="AI usage limits"> &nbsp; <img src="docs/images/island-focus-en.png" width="400" alt="Pomodoro">

<img src="docs/images/island-closed-en.png" width="420" alt="Closed island: a notification banner">

</div>

## What's inside
| | |
|---|---|
| 🏝️ **Island** | A black capsule hanging from the top edge. Hover and it springs open, move away and it closes; click to keep it open. Drag it along the edge (it snaps to the centre) and pick the monitor. |
| 🎵 **Media** | YouTube Music, Spotify and anything in the Windows media flyout: cover, title, artist, progress, previous / play / next. Closed, it shows the cover, the title and dancing bars. |
| 🎤 **Synced lyrics** | The current line in the middle, moving with the song ([LRCLIB](https://lrclib.net)). One button turns them on or off. |
| 📎 **Video** | The paperclip on the cover brings the video you're watching into the island, with the controls on top. Best with *Picture-in-Picture* in YouTube. |
| 🤖 **AI limits** | 5-hour and weekly usage of several Claude and ChatGPT accounts, with the time until reset. Closed, it shows the accounts signed in to Codex CLI / Claude Code right now. |
| 🔋 **Device batteries** | ATK / Compx mice on a 2.4 GHz receiver; a warning when it runs low. |
| 🔔 **Notifications** | Limit renewed, limit almost used up, battery low, pomodoro done. A **+N** badge on the closed island until you look. |
| ⏱️ **Focus (pomodoro)** | 25/5, 50/10, 15/3; while it runs the closed island shows the time left. |
| 🪟 **Classic widget** | Prefer the old frosted-glass widget? It's still there. |
| 🌍 **6 languages** · ⬆️ **Auto-update** · 🚀 **Start with Windows** | |

## Install
1. Download **`yet-another-widget.exe`** from [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest).
2. Run it. It installs itself and shows up in the **Start menu** and in **Settings → Apps**. You can delete the download afterwards.
3. Turn on **Settings → Appearance → Island mode**. For AI accounts: on the island's **AI** page press **+** → pick the service → sign in in your browser.

> The app isn't signed, so Windows may warn the first time: **More info → Run anyway**.
>
> **Using AI Usage Tracker (0.x)?** Just update from inside the app; your sign-ins and settings carry over.

With Rust installed: `cargo install --git https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan`

## Classic widget
<div align="center">
<img src="docs/images/widget-en.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/settings-en.png" width="260" alt="Settings">
</div>

## Privacy
- Sign-ins and settings stay **on your computer** (`%APPDATA%\AiUsageWidget`).
- The app only talks to Anthropic and OpenAI (usage limits), GitHub (updates) and lrclib.net (lyrics: only the
  title, artist and length are sent). No ads, analytics or telemetry.
- Video and mouse battery are entirely local: the video is a Windows live preview; no image is saved or sent.
- The AI usage endpoints are unofficial; if the services change them an update may be needed.

## Roadmap
| | Status |
|---|---|
| Island, media + lyrics + video, AI limits, mouse battery, notifications, pomodoro | ✅ 1.0 |
| Bluetooth device batteries (headsets, …), more mouse / headset brands | ⏳ next |
| System info (CPU / RAM / network), quick notes, calendar | planned |
| Turn modules on/off and reorder them, themes | idea |

Inspired by [notchX](https://github.com/rahozosman/notchX); it has no license, so none of its code is used —
everything is written from scratch in Rust.

**Docs:** [Changelog](CHANGELOG.md) (Turkish) · [Development notes](docs/GELISTIRME.md) (Turkish)

## Help translate
All texts live in one file: [`src/i18n.rs`](src/i18n.rs). Add your language to `LANGS`, add a column to every row
and open a pull request. Missing texts show in English.

## Open source
MIT licensed, written in Rust ([egui](https://github.com/emilk/egui)). Bugs and ideas:
[Issues](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/issues).

<details>
<summary>For developers</summary>

```powershell
cargo run --release                                  # run
cargo run --release -- --demo --island --portable    # island with fake data (nothing is saved)
yet-another-widget.exe --check                       # print the accounts' usage
yet-another-widget.exe --media                       # print what's playing
yet-another-widget.exe --devices                     # print device batteries
```
New release: bump `version` in `Cargo.toml`, `git tag vX.Y.Z && git push --tags`. GitHub Actions builds the exe and attaches it.
</details>
