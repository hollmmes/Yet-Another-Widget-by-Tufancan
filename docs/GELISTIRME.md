# Geliştirme notları

Bu dosya projenin "hafızası": ne yaptık, neyi neden öyle yaptık, hangi araçları kullandık, nerede tökezledik.
Sürüm sürüm değişiklikler için [CHANGELOG.md](../CHANGELOG.md), hedefler için README'deki **Yol haritası**.

> **Vizyon:** Apple kalitesini Windows'a getirmek. Her özellik sade, akıcı ve "kendiliğinden çalışan" hissi
> vermeli: pürüzsüz animasyonlar, temiz tipografi, sıfır kurulum zahmeti, kullanıcıyı asla şaşırtmayan davranış.
> Bir özellik bu çıtayı geçemiyorsa eklenmez.

- Ad: **Yet Another Widget by Tufancan** (1.0'a kadar "AI Kullanım Takip").
- Repo: https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan (MIT; eski adres yönlendiriyor)
- Platform: Windows 10/11 (x64)
- Durum (v1.0.0): Ada (medya + sözler + video, AI limitleri, fare şarjı, bildirimler, pomodoro) ve klasik widget.
- İç kimlikler 0.x adlarıyla kaldı (veri klasörü `AiUsageWidget`, kurulum klasörü `AiKullanimTakip`,
  kayıt anahtarları, mutex): girişler ve ayarlar sürümler arasında taşınıyor. Bunları değiştirmek geçiş kodu ister.

---

## 1. Teknoloji yığını

| Alan | Kullanılan | Not |
|---|---|---|
| Dil | **Rust** (edition 2024, stable 1.94+) | Tek exe, ~11 MB, kurulum gerektirmez |
| Arayüz | **eframe / egui 0.35**, çizici **glow (OpenGL)** | wgpu Windows'ta saydam pencere çizemiyor (bkz. §6) |
| Buğulu cam | `SetWindowCompositionAttribute` + **ACCENT_ENABLE_ACRYLICBLURBEHIND** (Win10 tarzı) | Win11 backdrop'ları pencere odakta değilken griye dönüyor |
| Köşeler | `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)` | |
| HTTP | **ureq 2** (rustls) | 15 sn zaman aşımı, yönlendirme yok (güncelleyici hariç) |
| JSON | **serde / serde_json** | |
| Zaman | **chrono** | |
| Kripto | **ring** | PKCE (SHA-256 + rastgele), güncelleme doğrulaması |
| Pano | **arboard** | "Adresi yapıştır" |
| Tepsi | **tray-icon 0.27** (+ muda menü) | |
| PNG | **png** | ekran görüntüleri, .ico üretimi |
| Windows API | **windows-sys 0.61** | DWM, GDI (monitör), Threading (mutex/event), Globalization (dil), WindowsAndMessaging (MessageBox) |
| Pencere tutamacı | **raw-window-handle 0.6** | HWND almak için |
| Klasörler | **dirs** | %APPDATA%, %LOCALAPPDATA% |
| Exe kaynakları | **winresource** (build.rs) | simge + sürüm bilgisi, `rc.exe` gerekir (Windows SDK) |
| CI | **GitHub Actions** (`windows-latest`) | etiket → derle → `.exe` + `.sha256` sürüme ekle |
| Araçlar | `gh` CLI, VS Build Tools (MSVC linker, rc.exe) | |

## 2. Dosya yapısı

```
src/
  main.rs        Giriş noktası: komut satırı, tek örnek, kendini kurma, pencere ayarları, yeniden deneme
  app.rs         Arayüz: tablo/kart görünümü, ayarlar (sekmeler), tepsi olayları, arka plan yenileyici,
                 kimlik kilidi, cam efekti, yazı tipleri, başlangıç kaydı, masaüstü demo sahnesi
  app/island.rs  Ada: yay animasyonu, kapsül + omuzlar, sayfalar (Medya/AI/Odak/Bildirimler), anlık durumlar,
                 sürükleme + monitör yerleşimi, pomodoro, bildirimler, video katmanı
  media.rs       Şu an çalan (WinRT GlobalSystemMediaTransportControlsSessionManager) + kontroller
  lyrics.rs      LRCLIB zamanlı sözler (önbellekli)
  video.rs       Video penceresini bulma (PiP / oynatıcı / tarayıcı), oynatıcıyı algılama, DWM thumbnail katmanı
  devices.rs     2.4 GHz alıcı şarjları (ATK/Compx HID sorgusu)
  config.rs      config.json (hesaplar + ayarlar), eski sürümlerden geçiş, MSIX paket klasöründen içe aktarma
  providers/
    mod.rs       Ortak tipler (Window/Kind/Usage), HTTP yardımcıları, hata işaretleri
    claude.rs    Claude kullanımı + token yenileme + kimlik + Claude Code oturumu
    codex.rs     ChatGPT (Codex) kullanımı + token yenileme + kimlik + Codex CLI oturumu
  login.rs       Uygulama içi OAuth girişi (PKCE, localhost geri dönüşü, "adresi yapıştır")
  update.rs      GitHub Releases'tan güncelleme (indir → SHA-256 → exe değiştir → yeniden başlat)
  install.rs     Kendini kurma, Başlat menüsü kısayolu, Uygulamalar kaydı, kaldırma
  instance.rs    Tek örnek (adlandırılmış mutex + "göster" olayı)
  tray.rs        Tepsi simgesi ve menü; halka ve uygulama simgesi çizimi; .ico yazıcı
  i18n.rs        Tüm arayüz metinleri (6 dil), sistem dilini algılama
  demo.rs        --demo sahte veriler, --shot PNG kaydı, örnek masaüstü sahnesi
  log.rs         Kayıt dosyası + çökme yakalama
build.rs         Simge/sürüm bilgisini exe'ye gömer
assets/app.ico   Uygulama simgesi (--write-icon ile yeniden üretilir)
docs/images/     README görselleri (demo modunda üretildi, gerçek hesap yok)
.github/workflows/release.yml   Sürüm derleme
```

## 3. Veriler

### Konumlar
| Ne | Nerede |
|---|---|
| Program | `%LOCALAPPDATA%\Programs\AiKullanimTakip\yet-another-widget.exe` (0.x: `ai-kullanim-takip.exe`) |
| Ayarlar | `%APPDATA%\AiUsageWidget\config.json` |
| Hesap girişleri | `%APPDATA%\AiUsageWidget\accounts\<servis>-<id>\` (CLI'nin kendi dosya biçiminde) |
| Kayıt | `%APPDATA%\AiUsageWidget\yet-another-widget.log` (512 KB'ta döner) |
| Başlangıç | `HKCU\...\CurrentVersion\Run` → `AiUsageWidget` = `"exe" --autostart` |
| Uygulamalar kaydı | `HKCU\...\CurrentVersion\Uninstall\AiKullanimTakip` |
| Başlat menüsü | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\<uygulama adı>.lnk` |
| Tek örnek | mutex `Local\AiKullanimTakip.Instance`, olay `Local\AiKullanimTakip.Show` |

### config.json
- `accounts[]`: `id`, `name`, `provider` (`claude` / `codex`), `source` (`dir` + `path`), `enabled`,
  `identity` (`kullanıcı|çalışma alanı` veya `hesap|organizasyon`)
- `settings`: `refresh_secs`, `always_on_top`, `opacity` (cam tonu), `detailed`, `pos`, `width`, `alert_pct`,
  `sort_by_usage`, `lang` (`auto` / `tr` / `en` / …), `tray`, `taskbar`
- Okunamayan dosya ezilmez; `config.bad.json` olarak yedeklenir. UTF-8 BOM yok sayılır.

### Servisler (resmi olmayan uç noktalar)
| | Claude | ChatGPT (Codex) |
|---|---|---|
| Kullanım | `GET api.anthropic.com/api/oauth/usage` (`anthropic-beta: oauth-2025-04-20`) | `GET chatgpt.com/backend-api/wham/usage` (`ChatGPT-Account-Id`) |
| Alanlar | `five_hour`, `seven_day`, `seven_day_opus`, `seven_day_sonnet` (`utilization`, `resets_at`) | `rate_limit.primary_window` / `secondary_window` (`used_percent`, `reset_at`, `limit_window_seconds`) |
| Giriş | `claude.com/cai/oauth/authorize`, geri dönüş `http://localhost:<rastgele>/callback` | `auth.openai.com/oauth/authorize`, geri dönüş `http://localhost:1455/auth/callback` |
| Token | `platform.claude.com/v1/oauth/token` (JSON) | `auth.openai.com/oauth/token` (form) |
| Profil/kimlik | `api.anthropic.com/api/oauth/profile` → hesap + organizasyon UUID | id_token içindeki `chatgpt_user_id` + `account_id` |
| CLI oturumu | `~/.claude.json` → `oauthAccount` | `~/.codex/auth.json` |
| Dosya | `.credentials.json` → `claudeAiOauth` (+ `aiwAccount`) | `auth.json` → `tokens` (+ `config.toml`: dosyada sakla) |

İstemci kimlikleri ve kapsamlar, kurulu Claude Code ve Codex CLI'lerinin içinden okunarak doğrulandı (`login.rs`).

## 4. Önemli kararlar ve nedenleri

1. **glow, wgpu değil.** eframe 0.35 varsayılan olarak wgpu kullanıyor; o Windows'ta piksel başına saydamlık
   desteklemiyor, pencere simsiyah çıkıyordu.
2. **Win10 acrylic aksanı.** Win11'in Mica/Acrylic backdrop'ları pencere odakta değilken düz griye dönüyor.
   Widget hiç odaklanmadığı için eski `SetWindowCompositionAttribute` yolu seçildi. Belgelenmemiş bir API;
   ileride kırılabilir.
3. **Her hesap kendi girişine sahip.** CLI oturumunu izleyen hesaplar CLI'de kullanıcı değişince sessizce başkasının
   verisini gösterdi. Artık her hesap kendi klasöründe, ilk veride **kimliğine kilitli**.
4. **E-posta değil kimlik.** Aynı kişinin Plus ve Team çalışma alanları aynı e-postayı taşıyor.
5. **Token yenileme dosyaya geri yazılıyor** (CLI'lerin yaptığı gibi). Yenileme token'ı döndüğü için iki ayrı yerde
   aynı token kopyası tutulmuyor.
6. **Kendini kurma.** İndirilen kopya ile kurulu kopya ayrışmasın diye exe hep tek yerden çalışıyor.
7. **Güncelleme:** yalnızca `releases/latest`, SHA-256 eşleşmezse iptal. Çalışan exe silinemediği için
   yeniden adlandırılıp (`.old.exe`) yerine yenisi konuyor; sonraki açılışta eski dosya siliniyor.
8. **Demo modu** README görselleri içindir; gerçek hesap ve masaüstü görüntüsü yayınlanmaz.

## 5. Komut satırı

| Parametre | İş |
|---|---|
| `--check` | Tüm hesapların kullanımını konsola yazar |
| `--settings [hesaplar\|gorunum\|hakkinda]` | Ayarları doğrudan açar |
| `--demo [--detailed] [--desktop] [--lang xx]` | Sahte verilerle açar (ağ yok, hiçbir şey kaydedilmez) |
| `--shot dosya.png` | Pencereyi PNG olarak kaydedip kapanır (demo ile) |
| `--autostart` | Windows açılışı: birkaç saniye bekleyip başlar |
| `--portable` | Kendini kurmadan olduğu yerden çalışır |
| `--uninstall` | Kaldırma (Ayarlar → Uygulamalar bunu çağırır) |
| `--write-icon yol.ico` | Uygulama simgesini üretir |
| `--version` | Sürümü yazar |

Test için ortam değişkenleri: `AIW_APPDIR` (veri klasörü), `AIW_PACKAGES` (paket klasörü kökü).

## 6. Öğrendiklerimiz / tuzaklar

- **MSIX sanallaştırma (en pahalı ders).** Claude masaüstü uygulaması paketli. Onun içinden başlatılan programların
  `%APPDATA%`, `%LOCALAPPDATA%` ve `HKCU` yazmaları paketin `LocalCache` klasörüne yönlendiriliyor. Kullanıcının
  kendi açtığı uygulama bunları görmüyor. Sonuç: girişler "kayboldu", başlangıç kaydı hiç çalışmadı.
  → Giriş testleri **kullanıcının kendi açtığı kopyada** yapılmalı. 0.7.1 eski verileri içe aktarıyor.
- **PowerShell 5.1:** `Set-Content -Encoding utf8` dosyaya BOM ekliyor; `Get-Content` BOM'suz UTF-8'i ANSI okuyor;
  yerel programlara verilen argümandaki çift tırnaklar bozuluyor (git commit mesajı → `-F dosya` kullan).
- **WScript.Shell** kısayol adlarındaki Türkçe harfleri bozuyor (ı → i) → ASCII adla kaydet, sonra yeniden adlandır.
- **egui:** dikey düzende `right_to_left` alt düzeni tüm yüksekliği kaplıyor → pencere kendini büyütüp 4800 px oldu.
  `ui.horizontal` içine sar.
- **Uzun yollar:** derleme klasörü 260 karakter sınırını aşınca linker dosya açamıyor → `CARGO_TARGET_DIR` kısa bir yol.
- **Claude kullanım uç noktası hız sınırı (429).** Sık sorgulanınca uzun süre 429 dönüyor (bkz. açık işler).
- **Windows 11 yeni tepsi simgelerini gizliyor** (^ okunun içi). Kullanıcı sabitlemeli.
- **Win11 acrylic + odak:** yukarıda (karar 2).

## 7. Sürüm çıkarma

1. `Cargo.toml` → `version` artır.
2. Commit (`git commit -F mesaj.txt`), `git tag vX.Y.Z`, `git push && git push origin vX.Y.Z`.
3. Actions etiketi `Cargo.toml` sürümüyle karşılaştırır, derler, `.exe` + `.sha256` ekler.
4. Çalışan widget'lar en geç 6 saatte (veya Ayarlar → Hakkında → Güncellemeleri denetle) güncellemeyi görür.

## 8. Açık işler / bilinen sorunlar

- **Claude 429:** yenileme 1 dakikaya ayarlıyken Claude saatlerce 429 döndürdü. Claude için en az 3 dk aralık ve
  429'da artan bekleme (backoff) eklenmeli.
- `--uninstall` gerçek bir kaldırmayla henüz test edilmedi.
- `v0.6.0` etiketi yanlış commit'te duruyor (sürümü yok); GitHub'dan silinebilir.
- Uygulama imzasız; SmartScreen uyarısı çıkıyor.

## 9. Ada (v1.0) — tasarım notları

Hedef: ekranın üst ortasında duran, macOS'teki Dynamic Island'a benzeyen bir **ada**. İlham kaynağı
[notchX](https://github.com/rahozosman/notchX). O projenin lisansı **yok** ("tüm hakları saklıdır"); bu yüzden
kodu, görselleri veya adı alınmayacak. Fikirler kendi Rust kodumuzla sıfırdan yazılacak.

**Davranış**
- Kapalıyken küçük bir kapsül: saat + AI halkası + çalan şarkı simgesi. Üzerine gelince/tıklayınca yaylı bir
  animasyonla genişler, dışarı tıklayınca/Esc ile kapanır.
- Açıkken yatay sayfalar: **AI** · **Medya** · **Takvim & Saat** · **Notlar** · **Zamanlayıcı** · **Sistem**.
- İsteğe bağlı otomatik gizlenme (ekranın üstüne gelince geri çıkar), kısayol tuşu, çoklu monitör seçimi.
- Kapsülün dışı tıklamayı geçirmeli (alttaki pencereler kullanılabilmeli).

**Teknik plan**
- Arayüz egui'de kalacak; ada için ayrı, saydam, her zaman üstte bir pencere. Tıklama geçirgenliği
  `ViewportCommand::MousePassthrough` ya da pencere bölgesi (`SetWindowRgn`) ile.
- Medya: WinRT `GlobalSystemMediaTransportControlsSessionManager` (Windows'un medya paneliyle aynı API) →
  `windows` crate'i. Başlık, sanatçı, kapak, ilerleme, oynat/duraklat/ileri/geri.
- Sistem: `sysinfo` crate'i (CPU, RAM, ağ), pil için Win32 `GetSystemPowerStatus`.
- Kısayol tuşu: `global-hotkey` crate'i.
- Notlar ve zamanlayıcılar: `%APPDATA%\AiUsageWidget\` altında JSON.
- Bildirimler: adanın kendi içinde (AI limit uyarısı, zamanlayıcı bitti, not hatırlatıcısı).
