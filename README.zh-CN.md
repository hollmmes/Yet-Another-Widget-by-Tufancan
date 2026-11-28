<div align="center">

<img src="assets/icon-256.png" width="96" alt="">

# Yet Another Widget by Tufancan

**Windows 上的灵动岛。** 它停在屏幕顶部边缘：音乐、歌词、视频、AI 用量额度、设备电量、通知和番茄钟，集中在一处。

[Türkçe](README.md) · [English](README.en.md) · **中文** · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/Yet-Another-Widget-by-Tufancan)](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/island-media-en.png" width="600" alt="展开的灵动岛：正在播放和同步歌词">

<img src="docs/images/island-ai-en.png" width="400" alt="AI 额度"> &nbsp; <img src="docs/images/island-focus-en.png" width="400" alt="番茄钟">

</div>

## 功能
| | |
|---|---|
| 🏝️ **灵动岛** | 挂在屏幕顶部边缘的黑色胶囊。鼠标悬停时弹性展开，移开后收起；点击可保持展开。可沿边缘左右拖动（靠近中间会吸附），可选择显示器。 |
| 🎵 **媒体** | YouTube Music、Spotify 以及 Windows 媒体面板中的一切：封面、标题、艺人、进度、上一首 / 播放 / 下一首。收起时显示封面、标题和跳动的音柱。 |
| 🎤 **同步歌词** | 当前唱到的一行在中间，随歌曲滚动（[LRCLIB](https://lrclib.net)）。一键开关。 |
| 📎 **视频** | 点封面上的回形针，正在看的视频就进入灵动岛，控制按钮浮在上面。在 YouTube 中使用*画中画*效果最好。 |
| 🤖 **AI 额度** | 多个 Claude 和 ChatGPT 账号的 5 小时与每周用量及重置倒计时。收起时显示 Codex CLI / Claude Code 当前登录的账号。 |
| 🔋 **设备电量** | 使用 2.4 GHz 接收器的 ATK / Compx 鼠标；电量低时提醒。 |
| 🔔 **通知** | 额度已重置、额度快用完、电量低、番茄钟结束。收起的灵动岛上会一直显示 **+N**，直到你查看。 |
| ⏱️ **专注（番茄钟）** | 25/5、50/10、15/3；计时时收起的灵动岛显示剩余时间。 |
| 🪟 **经典小组件** | 仍可使用原来的毛玻璃小组件。 |
| 🌍 **6 种语言** · ⬆️ **自动更新** · 🚀 **开机启动** | |

## 安装
1. 在 [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest) 下载 **`yet-another-widget.exe`**。
2. 运行，它会自动安装，并出现在**开始菜单**和**设置 → 应用**中。
3. 打开**设置 → 外观 → 灵动岛模式**。AI 账号：在 **AI** 页点 **+** → 选择服务 → 在浏览器中登录。

> 程序未签名，首次运行时 Windows 可能提示：**更多信息 → 仍要运行**。
>
> **正在使用 AI 用量追踪（0.x）？** 在应用内更新即可，登录信息和设置都会保留。

## 隐私
- 登录信息和设置**只保存在你的电脑上**（`%APPDATA%\AiUsageWidget`）。
- 只连接 Anthropic 和 OpenAI（额度）、GitHub（更新）以及 lrclib.net（歌词：只发送标题、艺人和时长）。没有广告、分析或遥测。
- 视频和鼠标电量完全在本地：视频是 Windows 的实时预览，不保存、不发送任何画面。

## 路线图
| | 状态 |
|---|---|
| 灵动岛、媒体 + 歌词 + 视频、AI 额度、鼠标电量、通知、番茄钟 | ✅ 1.0 |
| 蓝牙设备电量（耳机等）、更多鼠标 / 耳机品牌 | ⏳ 下一步 |
| 系统信息（CPU / 内存 / 网络）、快速笔记、日历 | 计划中 |

灵感来自 [notchX](https://github.com/rahozosman/notchX)；它没有许可证，因此未使用其任何代码。

**文档：** [更新日志](CHANGELOG.md)（土耳其语）· [开发笔记](docs/GELISTIRME.md)（土耳其语）

## 帮助翻译
所有文字都在 [`src/i18n.rs`](src/i18n.rs)：把语言加入 `LANGS`，为每行加一列，然后提交 pull request。

## 开源
MIT 许可证，使用 Rust 编写（[egui](https://github.com/emilk/egui)）。问题与建议：[Issues](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/issues)。
