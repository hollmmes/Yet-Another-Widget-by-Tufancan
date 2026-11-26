# AI Kullanım Takip

Claude, ChatGPT (Codex) ve Google (Antigravity) aboneliklerinin **saatlik (5 saat)** ve **haftalık**
limitlerini, birden çok hesap için masaüstünde buğulu cam görünümlü küçük bir widget'ta gösteren
Windows uygulaması. Rust ile yazıldı (egui/eframe).

*A small frosted-glass Windows desktop widget that tracks the 5-hour and weekly usage limits of multiple
Claude, ChatGPT (Codex) and Google AI subscriptions.*

## Özellikler
- **Tablo görünümü (varsayılan):** her hesap tek satır — 5 saatlik çubuk + yüzde + sıfırlanmaya kalan süre, haftalık **kalan** yüzde.
  Hesaplar servise göre gruplanır, en çok kullanılan üstte; boştaki hesaplar soluk ve altta. Ayrıntılar satırın üzerine gelince.
- **Ayrıntılı görünüm:** widget'a çift tıkla — plan, e-posta, Claude'da Opus / Sonnet haftalık limitleri.
- Haftalık kalan %30'un altında sarı, %10'un altında kırmızı.
- **Tek tuşla giriş:** ➕ → "ChatGPT hesabı ekle" / "Claude hesabı ekle" → tarayıcıda giriş yap → hesap eklenir.
- Aynı servisten sınırsız hesap (ör. birden çok ChatGPT hesabı).
- Buğulu cam (acrylic), her zaman üstte, sürükle-bırak, sağ tık menüsü.
- Süresi dolan oturumları otomatik yeniler.
- **Otomatik güncelleme:** yeni sürüm çıkınca widget'ta "⬆ güncelle" butonu çıkar; indirir, SHA-256 ile doğrular ve yeniden başlar.
- Windows açılışında başlatma seçeneği.

## Kurulum
**Hazır exe:** [Releases](https://github.com/hollmmes/ai-kullanim-takip/releases/latest) sayfasından
`ai-kullanim-takip.exe` dosyasını indir, kalıcı bir klasöre koy (ör. `%LOCALAPPDATA%\Programs\AiKullanimTakip`) ve çalıştır.
İmzasız olduğu için ilk açılışta SmartScreen uyarısı çıkabilir ("Ek bilgi" → "Yine de çalıştır").

**Cargo ile:**
```powershell
cargo install --git https://github.com/hollmmes/ai-kullanim-takip
ai-kullanim-takip
```

## Kullanım
- Fareyle üzerine gel → **➕** hesap ekle, **🔄** yenile, **⚙** ayarlar, **✖** kapat.
- Başka bir hesap eklerken tarayıcıda o siteden çıkış yap ya da gizli pencere kullan; yoksa aynı hesap tekrar gelir.
- Tarayıcı girişten sonra "siteye ulaşılamıyor" derse adres çubuğundaki `localhost/...code=...` adresini kopyala,
  widget'taki **📋 Adresi yapıştır** butonuna bas.
- Konsolda kontrol: `ai-kullanim-takip.exe --check`

## Nasıl çalışır
Girişler Claude Code ve Codex CLI'lerinin kullandığı OAuth akışıyla yapılır; her hesap
`%APPDATA%\AiUsageWidget\accounts\` altında kendi klasöründe, CLI'nin kendi dosya formatında saklanır
(istersen o klasörü `CLAUDE_CONFIG_DIR` / `CODEX_HOME` olarak CLI'ye de verebilirsin).

| Servis | Uç nokta |
|---|---|
| Claude | `GET api.anthropic.com/api/oauth/usage` |
| ChatGPT | `GET chatgpt.com/backend-api/wham/usage` |
| Google | `cloudcode-pa.googleapis.com` kota uçları (Antigravity girişi) |

> Bunlar resmi olmayan uç noktalardır; servisler değiştirirse bozulabilir. Uygulama hiçbir veriyi bu
> servisler ve GitHub (güncelleme kontrolü) dışında bir yere göndermez. Google'ın Antigravity girişini
> başka uygulamalarda kullanan bazı hesapları askıya aldığı bildirildi — Google kısmını kendi riskinle kullan.

## Geliştirme
```powershell
cargo run --release
```
Yeni sürüm: `Cargo.toml`'daki `version`'ı artır, commit'le, `git tag vX.Y.Z` ve `git push --tags`.
GitHub Actions exe'yi derleyip `.sha256` ile birlikte sürüme ekler; çalışan widget'lar güncellemeyi görür.

## Lisans
MIT
