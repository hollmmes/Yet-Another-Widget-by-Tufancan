<div align="center">

# AI Kullanım Takip

**Claude ve ChatGPT hesaplarının saatlik ve haftalık limitlerini masaüstünde gösteren küçük widget.**

**Türkçe** · [English](README.en.md) · [中文](README.zh-CN.md) · [Русский](README.ru.md) · [Español](README.es.md) · [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/hollmmes/ai-kullanim-takip?label=s%C3%BCr%C3%BCm)](https://github.com/hollmmes/ai-kullanim-takip/releases/latest)
[![Lisans: MIT](https://img.shields.io/badge/lisans-MIT-green)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)
![Rust](https://img.shields.io/badge/Rust-açık%20kaynak-orange)

<img src="docs/images/desktop-tr.png" width="760" alt="Masaüstünde widget ve tepsi simgesi">

<img src="docs/images/widget-tr.png" width="340" alt="Widget"> &nbsp; <img src="docs/images/detailed-tr.png" width="260" alt="Ayrıntılı görünüm">

</div>

## Ne işe yarar?
Birden fazla Claude veya ChatGPT hesabın varsa hangisinde ne kadar hak kaldığını tek bakışta görürsün:

- **5 saatlik kullanım** — çubuk, yüzde ve sıfırlanmaya kalan süre
- **Haftalık kalan** — azaldıkça sarı, sonra kırmızı olur
- **Sınırsız hesap** — örneğin 4 ChatGPT + 2 Claude

## Kurulum
1. [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest) sayfasından **`ai-kullanim-takip.exe`** dosyasını indir.
2. Çalıştır — kendini kurar; **Başlat menüsünde** ve **Ayarlar → Uygulamalar** listesinde görünür. İndirdiğin dosyayı sonra silebilirsin.
3. Fareyi widget'ın üzerine getir → **➕** → hesabını seç → tarayıcıda giriş yap. Bu kadar.

> Program imzasız olduğu için Windows ilk açılışta uyarı verebilir: **Ek bilgi → Yine de çalıştır**.

Rust kuruluysa: `cargo install --git https://github.com/hollmmes/ai-kullanim-takip`

## Özellikler
| | |
|---|---|
| 🪟 **Buğulu cam widget** | Her zaman üstte, sürükleyerek taşı, çift tıkla ayrıntılı görünüm |
| 🔔 **Sistem tepsisi** | Saatin yanında kullanım halkası; tıkla aç/kapat, sağ tıkla menü |
| ➖ **Simge durumuna küçült** | Tepsiye ya da görev çubuğuna küçülür |
| 🔑 **Tek tıkla giriş** | Şifre uygulamaya girilmez, giriş tarayıcıda yapılır |
| ↕️ **Kendi sıran** | Ayarlarda hesapları sürükleyerek sırala |
| 🟢 **Aktif hesap rozeti** | Codex CLI ya da Claude Code'da şu an açık olan hesabın yanında **CLI** rozeti |
| 🌍 **6 dil** | Türkçe, English, 中文, Русский, Español, Deutsch |
| ⬆️ **Otomatik güncelleme** | Yeni sürüm çıkınca tek tıkla güncellenir (SHA-256 doğrulamalı) |
| 🚀 **Windows ile başlat** | İstersen açılışta kendiliğinden gelir |

<div align="center">
<img src="docs/images/settings-tr.png" width="300" alt="Hesaplar"> &nbsp; <img src="docs/images/appearance-tr.png" width="300" alt="Görünüm">
</div>

## Yol haritası — "Ada"
Bu proje bir AI kullanım widget'ı olarak başladı; sıradaki hedef onu ekranın üst ortasında yüzen,
macOS'teki Dynamic Island'a benzeyen bir **ada**ya dönüştürmek.

| Aşama | İçerik | Durum |
|---|---|---|
| 0 | AI kullanım widget'ı: çoklu hesap, tepsi, 6 dil, otomatik güncelleme, kendini kurma | ✅ v0.7.1 |
| 1 | **Ada iskeleti:** üstte kapsül, üzerine gelince/tıklayınca yaylı animasyonla açılır, otomatik gizlenme, kısayol tuşu, çoklu monitör | ⏳ sırada |
| 2 | **Modüller:** AI kullanımı · 🎵 **Müzik çalar** (şarkı, sanatçı, kapak, oynat/duraklat/ileri/geri) · 📅 **Saat, tarih, takvim** · 📝 **Hızlı not** · ⏱️ **Zamanlayıcı ve kronometre** | planlandı |
| 3 | **Sistem:** CPU/RAM/ağ grafikleri, pil, ada içi bildirimler (limit doldu, zamanlayıcı bitti, not hatırlatıcısı), indirmeler, mikrofon/kamera göstergesi | planlandı |
| 4 | **Kişiselleştirme:** modülleri aç/kapat ve sırala, temalar, eklenti yapısı | fikir |

Fikir kaynağı [notchX](https://github.com/rahozosman/notchX); o projenin lisansı olmadığı için kodu kullanılmıyor,
her şey Rust ile sıfırdan yazılıyor. Teknik plan: [docs/GELISTIRME.md](docs/GELISTIRME.md#9-ada-v10--tasarım-notları).

**Belgeler:** [Değişiklik günlüğü](CHANGELOG.md) · [Geliştirme notları](docs/GELISTIRME.md)

## Gizlilik
- Girişler **sadece senin bilgisayarında** saklanır (`%APPDATA%\AiUsageWidget`).
- Uygulama yalnızca Anthropic'e, OpenAI'a ve güncelleme için GitHub'a bağlanır. Reklam, analiz, telemetri yok.
- Kullanılan uç noktalar resmi değildir; servisler değiştirirse bir güncelleme gerekebilir.

## Çeviriye katkı
Yeni bir dil eklemek ya da çeviriyi düzeltmek kolay: tüm metinler tek dosyada, [`src/i18n.rs`](src/i18n.rs).
Dili `LANGS` listesine ekle, her satıra bir sütun ekle, pull request aç. Eksik metinler İngilizce görünür.

## Açık kaynak
MIT lisanslı, Rust ile yazıldı ([egui](https://github.com/emilk/egui)). Hata bildirimi ve öneriler için [Issues](https://github.com/hollmmes/ai-kullanim-takip/issues).

<details>
<summary>Geliştiriciler için</summary>

```powershell
cargo run --release                  # çalıştır
cargo run --release -- --demo        # sahte verilerle dene (internet yok, hiçbir şey kaydedilmez)
ai-kullanim-takip.exe --check        # hesapların kullanımını konsola yaz
```
Yeni sürüm: `Cargo.toml` → `version` artır, `git tag vX.Y.Z && git push --tags`. GitHub Actions exe'yi derleyip sürüme ekler.
</details>
