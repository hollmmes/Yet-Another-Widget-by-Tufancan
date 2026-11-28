<div align="center">

<img src="assets/icon-256.png" width="96" alt="">

# Yet Another Widget by Tufancan

**Windows için Dynamic Island tarzı bir ada.** Ekranın üst kenarında durur; müzik, şarkı sözleri, video,
AI kullanım limitleri, cihaz şarjları, bildirimler ve pomodoro tek yerde.

**Türkçe** · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/hollmmes/Yet-Another-Widget-by-Tufancan?label=s%C3%BCr%C3%BCm)](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest)
[![Lisans: MIT](https://img.shields.io/badge/lisans-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)
![Rust](https://img.shields.io/badge/Rust-açık%20kaynak-orange)

<img src="docs/images/island-media-tr.png" width="600" alt="Açık ada: çalan şarkı ve zamanlı sözler">

<img src="docs/images/island-ai-tr.png" width="400" alt="AI kullanım limitleri"> &nbsp; <img src="docs/images/island-focus-tr.png" width="400" alt="Pomodoro">

<img src="docs/images/island-closed-tr.png" width="420" alt="Kapalı ada: bildirim bandı">

</div>

## Neler var?
| | |
|---|---|
| 🏝️ **Ada** | Ekranın üst kenarına yapışık siyah kapsül. Üzerine gelince yaylı bir animasyonla açılır, uzaklaşınca kapanır; tıklayınca açık kalır. Kenar boyunca sağa sola sürüklenir, ortaya yaklaşınca ortaya yapışır, istediğin monitörü seçebilirsin. |
| 🎵 **Medya** | YouTube Müzik, Spotify ve Windows'un medya panelinde görünen her şey: kapak, şarkı, sanatçı, ilerleme, önceki / oynat / sonraki. Kapalıyken kapak, şarkı adı ve dans eden çubuklar. |
| 🎤 **Zamanlı şarkı sözleri** | Söylenen satır ortada, şarkıyla birlikte kayar ([LRCLIB](https://lrclib.net)). Tek tuşla açılıp kapanır. |
| 📎 **Video** | Kapaktaki ataçla izlediğin video adanın içine gelir; kontroller videonun üstünde durur. En iyi sonuç için YouTube'da *resim içinde resim*. |
| 🤖 **AI limitleri** | Birden çok Claude ve ChatGPT hesabının 5 saatlik ve haftalık kullanımı, sıfırlanmaya kalan süre. Kapalıyken Codex CLI / Claude Code'da o an açık olan hesaplar. |
| 🔋 **Cihaz şarjları** | 2.4 GHz alıcılı ATK / Compx farelerin şarjı; azalınca uyarı. |
| 🔔 **Bildirimler** | Limit yenilendi, limite yaklaşıldı, şarj azaldı, pomodoro bitti. Bakana kadar kapalı adada **+N** rozeti. |
| ⏱️ **Odak (pomodoro)** | 25/5, 50/10, 15/3; çalışırken kapalı ada kalan süreyi gösterir. |
| 🪟 **Klasik widget** | Ada yerine eski buğulu cam widget'ı da seçebilirsin. |
| 🌍 **6 dil** · ⬆️ **Otomatik güncelleme** · 🚀 **Windows ile başlat** | |

## Kurulum
1. [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases/latest) sayfasından **`yet-another-widget.exe`** dosyasını indir.
2. Çalıştır. Kendini kurar; **Başlat menüsünde** ve **Ayarlar → Uygulamalar** listesinde görünür. İndirdiğin dosyayı sonra silebilirsin.
3. **Ayarlar → Görünüm → Ada modu**'nu aç. AI hesapları için: adanın **AI** sayfasında **+** → hesabını seç → tarayıcıda giriş yap.

> Program imzasız olduğu için Windows ilk açılışta uyarı verebilir: **Ek bilgi → Yine de çalıştır**.
>
> **AI Kullanım Takip (0.x) kullanıyorsan** uygulamanın içinden güncellemen yeterli; girişlerin ve ayarların korunur.

Rust kuruluysa: `cargo install --git https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan`

## Klasik widget
<div align="center">
<img src="docs/images/widget-tr.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/settings-tr.png" width="260" alt="Ayarlar">
</div>

## Gizlilik
- Girişler ve ayarlar **sadece senin bilgisayarında** saklanır (`%APPDATA%\AiUsageWidget`).
- Uygulama yalnızca şunlara bağlanır: Anthropic ve OpenAI (kullanım limitleri), GitHub (güncelleme),
  lrclib.net (şarkı sözleri — yalnızca şarkı adı, sanatçı ve süre gider). Reklam, analiz, telemetri yok.
- Video ve fare şarjı tamamen yerel: video Windows'un canlı önizlemesiyle gösterilir, hiçbir görüntü kaydedilmez ya da gönderilmez.
- AI limitleri için kullanılan uç noktalar resmi değildir; servisler değiştirirse bir güncelleme gerekebilir.

## Yol haritası
| | Durum |
|---|---|
| Ada, medya + sözler + video, AI limitleri, fare şarjı, bildirimler, pomodoro | ✅ 1.0 |
| Bluetooth cihaz şarjları (kulaklık vb.), daha fazla fare / kulaklık markası | ⏳ sırada |
| Sistem bilgisi (CPU / RAM / ağ), hızlı notlar, takvim | planlandı |
| Modülleri aç/kapat ve sırala, temalar | fikir |

Fikir kaynağı [notchX](https://github.com/rahozosman/notchX); o projenin lisansı olmadığı için kodu kullanılmadı,
her şey Rust ile sıfırdan yazıldı.

**Belgeler:** [Değişiklik günlüğü](CHANGELOG.md) · [Geliştirme notları](docs/GELISTIRME.md)

## Çeviriye katkı
Tüm metinler tek dosyada: [`src/i18n.rs`](src/i18n.rs). Dili `LANGS` listesine ekle, her satıra bir sütun ekle,
pull request aç. Eksik metinler İngilizce görünür.

## Açık kaynak
MIT lisanslı, Rust ile yazıldı ([egui](https://github.com/emilk/egui)). Hata ve öneriler için
[Issues](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/issues).

<details>
<summary>Geliştiriciler için</summary>

```powershell
cargo run --release                                  # çalıştır
cargo run --release -- --demo --island --portable    # sahte verilerle ada (hiçbir şey kaydedilmez)
yet-another-widget.exe --check                       # hesapların kullanımını konsola yaz
yet-another-widget.exe --media                       # şu an çalanı yaz
yet-another-widget.exe --devices                     # cihaz şarjlarını yaz
```
Yeni sürüm: `Cargo.toml` → `version` artır, `git tag vX.Y.Z && git push --tags`. GitHub Actions exe'yi derleyip sürüme ekler.
</details>
