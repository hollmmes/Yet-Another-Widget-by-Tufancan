<div align="center">

# AI 用量追踪

**一个在桌面上显示 Claude 和 ChatGPT 账号每小时与每周限额的小组件。**

[Türkçe](README.md) · [English](README.en.md) · **中文** · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/desktop-en.png" width="760" alt="桌面上的小组件和托盘图标">

<img src="docs/images/widget-en.png" width="340" alt="小组件"> &nbsp; <img src="docs/images/detailed-en.png" width="260" alt="详细视图">

</div>

## 它能做什么？
如果你有多个 Claude 或 ChatGPT 账号，一眼就能看到每个账号还剩多少额度：

- **5 小时用量** —— 进度条、百分比和距离重置的时间
- **本周剩余** —— 额度变少时变黄，再变红
- **账号数量不限** —— 例如 4 个 ChatGPT + 2 个 Claude

## 安装
1. 从 [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest) 下载 **`ai-kullanim-takip.exe`**。
2. 放到一个固定的文件夹（例如 `%LOCALAPPDATA%\Programs\AiKullanimTakip`）并运行。
3. 鼠标移到小组件上 → **➕** → 选择服务 → 在浏览器中登录。完成。

> 程序没有代码签名，Windows 首次运行时可能会提示：**更多信息 → 仍要运行**。

已安装 Rust：`cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## 功能
| | |
|---|---|
| 🪟 **毛玻璃小组件** | 始终置顶，拖动移动，双击切换详细视图 |
| 🔔 **托盘图标** | 时钟旁的用量圆环；单击显示/隐藏，右键打开菜单 |
| ➖ **最小化** | 最小化到托盘或任务栏 |
| 🔑 **一键登录** | 不在应用中输入密码，登录在浏览器中完成 |
| ↕️ **自定义顺序** | 在设置中拖动账号排序 |
| 🟢 **当前账号标记** | 在 Codex CLI 或 Claude Code 当前登录的账号旁显示 **CLI** 标记 |
| 🌍 **6 种语言** | Türkçe、English、中文、Русский、Español、Deutsch |
| ⬆️ **自动更新** | 新版本发布后一键更新（SHA-256 校验） |
| 🚀 **开机启动** | 可选 |

<div align="center">
<img src="docs/images/settings-en.png" width="300" alt="账号"> &nbsp; <img src="docs/images/appearance-en.png" width="300" alt="外观">
</div>

## 隐私
- 登录信息**只保存在你的电脑上**（`%APPDATA%\AiUsageWidget`）。
- 应用只连接 Anthropic、OpenAI 和 GitHub（用于更新）。没有广告、统计或遥测。
- 使用的接口不是官方公开接口；如果服务方修改，可能需要更新应用。

## 参与翻译
所有界面文字都在一个文件里：[`src/i18n.rs`](src/i18n.rs)。在 `LANGS` 中添加语言，为每一行添加一列，然后提交 Pull Request。缺失的文字会显示英文。

## 开源
MIT 许可证，使用 Rust 编写（[egui](https://github.com/emilk/egui)）。问题与建议请提交 [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues)。
