<div align="center">

# AI Usage Tracker

**A small desktop widget that shows the hourly and weekly limits of your Claude and ChatGPT accounts.**

[Türkçe](README.md) · **English** · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)
![Rust](https://img.shields.io/badge/Rust-open%20source-orange)

<img src="docs/images/desktop-en.png" width="760" alt="The widget and tray icon on a desktop">

<img src="docs/images/widget-en.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/detailed-en.png" width="260" alt="Detailed view">

</div>

## What does it do?
If you have several Claude or ChatGPT accounts, see at a glance how much is left on each:

- **5-hour usage** — bar, percentage and time until reset
- **Weekly remaining** — turns yellow, then red as it runs low
- **Unlimited accounts** — e.g. 4 ChatGPT + 2 Claude

## Install
1. Download **`ai-kullanim-takip.exe`** from [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest).
2. Run it — it installs itself and shows up in the **Start menu** and in **Settings → Apps**. You can delete the downloaded file afterwards.
3. Hover the widget → **➕** → pick a service → sign in in your browser. Done.

> The app isn't code-signed, so Windows may warn on first launch: **More info → Run anyway**.

With Rust installed: `cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## Features
| | |
|---|---|
| 🪟 **Frosted-glass widget** | Always on top, drag to move, double-click for the detailed view |
| 🔔 **Tray icon** | Usage ring next to the clock; click to show/hide, right-click for a menu |
| ➖ **Minimize** | To the tray or the taskbar |
| 🔑 **One-click sign-in** | You never type a password into the app — sign-in happens in your browser |
| ↕️ **Your own order** | Drag accounts in settings to reorder |
| 🟢 **Active account badge** | A **CLI** badge marks the account currently signed in to the Codex CLI or Claude Code |
| 🌍 **6 languages** | Türkçe, English, 中文, Русский, Español, Deutsch |
| ⬆️ **Auto-update** | One click when a new version is out (SHA-256 verified) |
| 🚀 **Start with Windows** | Optional |

<div align="center">
<img src="docs/images/settings-en.png" width="300" alt="Accounts"> &nbsp; <img src="docs/images/appearance-en.png" width="300" alt="Appearance">
</div>

## Roadmap — the "Island"
This project started as an AI usage widget. Next, it becomes a floating **island** at the top-center of the screen,
in the spirit of macOS's Dynamic Island.

| Stage | Scope | Status |
|---|---|---|
| 0 | AI usage widget: multiple accounts, tray, 6 languages, auto-update, self-install | ✅ v0.7.1 |
| 1 | **Island shell:** pill at the top that springs open on hover/click, auto-hide, hotkey, multi-monitor | ⏳ next |
| 2 | **Modules:** AI usage · 🎵 **Music player** (title, artist, cover, play/pause/next/prev) · 📅 **Clock, date, calendar** · 📝 **Quick notes** · ⏱️ **Timers & stopwatch** | planned |
| 3 | **System:** CPU/RAM/network graphs, battery, in-island notifications (limit reached, timer done, note reminder), downloads, mic/camera indicator | planned |
| 4 | **Personalization:** enable/reorder modules, themes, plugin structure | idea |

Inspired by [notchX](https://github.com/rahozosman/notchX); it has no license, so none of its code is used —
everything is written from scratch in Rust. Technical plan (Turkish): [docs/GELISTIRME.md](docs/GELISTIRME.md).

**Docs:** [Changelog](CHANGELOG.md) (Turkish) · [Development notes](docs/GELISTIRME.md) (Turkish)

## Privacy
- Sign-ins are stored **only on your computer** (`%APPDATA%\AiUsageWidget`).
- The app only talks to Anthropic, OpenAI and GitHub (for updates). No ads, analytics or telemetry.
- The usage endpoints are unofficial; if a service changes them, an update may be needed.

## Help translate
All UI text lives in one file: [`src/i18n.rs`](src/i18n.rs). Add your language to `LANGS`, add a column to every row
and open a pull request. Missing strings fall back to English.

## Open source
MIT licensed, written in Rust ([egui](https://github.com/emilk/egui)). Bugs and ideas: [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues).

<details>
<summary>For developers</summary>

```powershell
cargo run --release                  # run
cargo run --release -- --demo        # try with fake data (no network, nothing saved)
ai-kullanim-takip.exe --check        # print every account's usage to the console
```
New release: bump `version` in `Cargo.toml`, then `git tag vX.Y.Z && git push --tags`. GitHub Actions builds the exe and attaches it.
</details>
