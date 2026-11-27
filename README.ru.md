<div align="center">

# Трекер лимитов ИИ

**Небольшой виджет для рабочего стола: показывает 5-часовые и недельные лимиты ваших аккаунтов Claude и ChatGPT.**

[Türkçe](README.md) · [English](README.en.md) · [中文](README.zh-CN.md) · **Русский** · [Español](README.es.md) · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

<img src="docs/images/desktop-en.png" width="760" alt="Виджет и значок в трее на рабочем столе">

<img src="docs/images/widget-en.png" width="340" alt="Виджет"> &nbsp; <img src="docs/images/detailed-en.png" width="260" alt="Подробный вид">

</div>

## Зачем он нужен?
Если у вас несколько аккаунтов Claude или ChatGPT, вы сразу видите, сколько осталось на каждом:

- **Использование за 5 часов** — полоса, процент и время до сброса
- **Остаток на неделю** — желтеет, затем краснеет по мере расхода
- **Любое количество аккаунтов** — например, 4 ChatGPT + 2 Claude

## Установка
1. Скачайте **`ai-kullanim-takip.exe`** со страницы [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest).
2. Запустите его — программа установится сама и появится в меню **«Пуск»** и в **«Параметры → Приложения»**. Скачанный файл потом можно удалить.
3. Наведите курсор на виджет → **➕** → выберите сервис → войдите в браузере. Готово.

> Программа не подписана, поэтому при первом запуске Windows может предупредить: **Подробнее → Выполнить в любом случае**.

С установленным Rust: `cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## Возможности
| | |
|---|---|
| 🪟 **Виджет «матовое стекло»** | Поверх всех окон, перетаскивается, двойной щелчок — подробный вид |
| 🔔 **Значок в трее** | Кольцо использования у часов; щелчок — показать/скрыть, правый щелчок — меню |
| ➖ **Сворачивание** | В трей или на панель задач |
| 🔑 **Вход в один клик** | Пароль не вводится в приложение — вход выполняется в браузере |
| ↕️ **Свой порядок** | Перетаскивайте аккаунты в настройках |
| 🟢 **Значок активного аккаунта** | Значок **CLI** у аккаунта, который сейчас открыт в Codex CLI или Claude Code |
| 🌍 **6 языков** | Türkçe, English, 中文, Русский, Español, Deutsch |
| ⬆️ **Автообновление** | В один клик, с проверкой SHA-256 |
| 🚀 **Запуск с Windows** | По желанию |

<div align="center">
<img src="docs/images/settings-en.png" width="300" alt="Аккаунты"> &nbsp; <img src="docs/images/appearance-en.png" width="300" alt="Вид">
</div>

## Конфиденциальность
- Данные входа хранятся **только на вашем компьютере** (`%APPDATA%\AiUsageWidget`).
- Приложение обращается только к Anthropic, OpenAI и GitHub (обновления). Без рекламы, аналитики и телеметрии.
- Используемые адреса API неофициальные; если сервисы их изменят, может понадобиться обновление.

## Помощь с переводом
Весь текст интерфейса находится в одном файле: [`src/i18n.rs`](src/i18n.rs). Добавьте язык в `LANGS`, добавьте столбец в каждую строку и откройте pull request. Непереведённые строки показываются на английском.

## Открытый код
Лицензия MIT, написано на Rust ([egui](https://github.com/emilk/egui)). Ошибки и предложения — в [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues).
