# Değişiklik günlüğü

Her sürümde neyin değiştiğini ve neden değiştiğini anlatır. Teknik ayrıntılar ve alınan dersler için
[docs/GELISTIRME.md](docs/GELISTIRME.md) dosyasına bak. Sürümler [Releases](https://github.com/hollmmes/Yet-Another-Widget-by-Tufancan/releases) sayfasında.

---

## 1.0.0 — 2026-11-28
**Yeni ad: Yet Another Widget by Tufancan.** Uygulama artık yalnızca bir AI kullanım widget'ı değil;
ekranın üst kenarında duran, Dynamic Island tarzı bir **ada**.

**Ad ve dağıtım**
- Ad, simge (üstte asılı ada kapsülü), exe (`yet-another-widget.exe`) ve GitHub deposu
  (`hollmmes/Yet-Another-Widget-by-Tufancan`) değişti. Ayar ve giriş klasörü, kayıt defteri anahtarları ve
  kurulum klasörü aynı kaldı: 0.x'ten gelenlerin hesapları ve ayarları korunuyor.
- 0.x sürümleri güncellemeyi eski adla (`ai-kullanim-takip.exe`) arıyor; sürüme aynı exe bu adla da
  ekleniyor. Güncellenen kopya kendini yeni adla yeniden kuruyor, eski exe ve Başlat menüsü kısayolu siliniyor.

**Ada (Ayarlar → Görünüm → Ada modu)**
- Ekranın üst kenarına yapışık siyah kapsül; iki yanda içe kıvrılan "omuzlar" animasyon sırasında hızla
  orantılı uzuyor (balçık etkisi). Üzerine gelince yaylı bir animasyonla açılıyor, uzaklaşınca kapanıyor;
  tıklayınca açık kalıyor, başka yere tıklayınca ya da Esc'e basınca kapanıyor. Kapanırken önce yazılar
  kayboluyor, sonra kapsül küçülüyor.
- Kenar boyunca sağa sola (ve başka monitöre) sürüklenebiliyor, ortaya yaklaşınca yapışıyor; ayarlardan
  monitör seçilebiliyor. Kapsülün dışındaki alan tıklamayı alttaki pencerelere geçiriyor.
- Sayfalar: **Medya**, **AI**, **Odak**; zil ile **Bildirimler**. Ayarlar adanın içinde açılıyor.
- **Medya:** Windows'un medya paneliyle aynı kaynak (YouTube Müzik, Spotify, …): kapak, şarkı, sanatçı,
  ilerleme (kapağın renginde), önceki / oynat-duraklat / sonraki.
- **Şarkı sözleri:** LRCLIB'den (lrclib.net) zamanlı sözler; söylenen satır ortada, satırdan satıra kayıyor.
  Kontrollerin yanındaki butonla açılıp kapanıyor (ayar olarak saklanıyor). Sunucuya yalnızca şarkı adı,
  sanatçı ve süre gidiyor.
- **Video (kapaktaki ataç):** videoyu oynatan pencere Windows'un canlı önizlemesiyle (DWM thumbnail) adanın
  arkasındaki ayrı bir pencerede gösteriliyor; ada o bölgede şeffaf, kontroller videonun üstünde. Ataç açıkken
  ada kendiliğinden kapanmıyor. Kaynak: resim-içinde-resim penceresi (en iyisi), oynatıcı uygulamalar
  (pencerenin tamamı) ya da tarayıcı sekmesi (sayfa alanı UI Automation ile, oynatıcı pencerenin
  görüntüsünden arka plan rengine göre bulunuyor; olmazsa YouTube'un sayfa düzeninden hesaplanıyor).
- **Anlık durumlar (kapalıyken):** müzik çalarken kapak + şarkı + dans eden çubuklar; pomodoro çalışırken
  halka + kalan süre; yoksa saat ve Codex CLI / Claude Code'da o an açık hesapların 5 saatlik kullanımı.
- **Bildirimler:** limit yenilendi (5 saatlik / haftalık), limite yaklaşıldı, şarj azaldı, pomodoro bitti.
  Önce 5 sn'lik bant, sonra bakılana kadar kırmızı **+N** rozeti; tıklayınca doğrudan liste açılıyor.
- **Odak (pomodoro):** 25/5, 50/10, 15/3; başlat/duraklat, sıfırla, atla, tur sayacı.
- **Cihaz şarjları:** ATK / Compx fare alıcıları (hub.atk.pro'nun kullandığı salt-okur sorgu, 90 sn'de bir).
  Havit Fuxi-H3 kulaklığın alıcısı (Weltrend/XiiSound 040B:0897) şarjı hiçbir şekilde bildirmiyor.
- Teknik: sabit, saydam pencere; imleç `GetCursorPos` ile okunuyor, kapsül dışındayken `MousePassthrough`.
  Boşta işlemci kullanımı bir çekirdeğin %1'inin altında. Mod değişince uygulama kendini yeniden başlatıyor.
- Hata ayıklama: `--media` (şu an çalan), `--devices` (cihaz şarjları).

**Düzeltmeler**
- Ada modunda ayarları kaydetmek buğulu cam efektini bütün pencereye uyguluyordu.
- Adanın üstünde birkaç piksellik boşluk kalıyordu (artık pencerenin değil içerik alanının köşesi hizalanıyor).
- Güncellemeden sonra yeni süreç, kapanmakta olan eskisini "zaten açık" sanabiliyordu.

## 0.7.2 — 2026-11-28
**Claude haftalık verisi takılı kalmasın, haftalık sıfırlanma görünsün.**
- Claude'un kullanım servisi sık sorulunca 429 (hız sınırı) veriyor. Widget 2 dakikada bir sormaya devam ettiği için
  hiç taze veri alamıyor, eski haftalık rakamı göstermeye devam ediyordu (Claude'da yenilenmiş hak widget'ta görünmüyordu).
  Artık Claude en sık 5 dakikada bir soruluyor. 429 gelirse 5 → 10 → 20 → 40 → 60 dakika bekleniyor, sunucunun
  istediği bekleme süresine de uyuluyor. Elle yenile her zaman hemen soruyor.
- Veri eskiyse ⚠ işaretinin üstüne gelince son verinin ne zaman alındığı ve ne zaman tekrar deneneceği yazıyor.
- Tabloda HAFTA sütununun yanına **haftalık sıfırlanmaya kalan süre** eklendi. Üstüne gelince tam gün ve saat görünüyor.
- Sıfırlanmaya 24 saatten az kalmışsa ve hâlâ %15'ten fazla hak varsa haftalık değer yeşile dönüyor:
  "sıfırlanmadan kullan, boşa gitmesin".
- Tablo en az 380 piksel genişliğinde (yeni sütun için).

## 0.7.1 — 2026-11-28
**Kaybolan girişleri geri getirme.**
- Claude masaüstü uygulaması paketli (MSIX) bir uygulama. Onun içinden başlatılan bir kopya, AppData'ya yazdıklarını
  `%LOCALAPPDATA%\Packages\<paket>\LocalCache\Roaming\AiUsageWidget` klasörüne yazıyordu. Kullanıcının normal açtığı
  kopya bu klasörü göremediği için bütün girişler kaybolmuş gibi görünüyordu.
- Uygulama ilk açılışta bu klasörü arıyor ve olmayan hesapları (hiç hesap yoksa ayarları da) gerçek klasöre taşıyor.
  Bir kez çalışıyor, kopya hesap oluşturmuyor, paketin içinden çalışırken hiçbir şey yapmıyor.

## 0.7.0 — 2026-11-27
**Kendini kuran uygulama, Başlat menüsü, simge.**
- Exe nereden açılırsa açılsın (ör. İndirilenler) kendini `%LOCALAPPDATA%\Programs\AiKullanimTakip` klasörüne kuruyor
  ve oradan başlıyor. Böylece bilgisayarda hep tek ve güncel bir kopya oluyor. Widget zaten açıksa öne getiriliyor.
- Başlat menüsü kısayolu ve **Ayarlar → Uygulamalar** kaydı (sürüm, simge, yayıncı) eklendi.
- `--uninstall`: onay ister, hesap verilerinin de silinip silinmeyeceğini sorar; kısayolu, başlangıç kaydını ve
  program klasörünü kaldırır.
- Uygulama simgesi eklendi (koyu karo üzerinde yeşil kullanım halkası). `build.rs` ile exe'ye gömülüyor.

## 0.6.2 — 2026-11-27
**Windows ile güvenilir başlama, kayıt dosyası.**
- Kayıt dosyası eklendi: `%APPDATA%\AiUsageWidget\ai-kullanim-takip.log` (başlangıç, hatalar, çökmeler; token yok).
- Başlangıç kaydı `--autostart` ile çalışıyor ve oturum açıldıktan sonra birkaç saniye bekliyor.
- Pencere açılamazsa uygulama kendini 5 kereye kadar yeniden başlatıyor.
- Kayıtlı konum hiçbir monitörde değilse pencere ana ekranda açılıyor.
- Tepsi simgesi oluşturulamazsa 10 saniyede bir yeniden deneniyor.

## 0.6.1 — 2026-11-27
**Sadece eklenen hesaplar ve "aktif hesap" rozeti.**
- CLI oturumunu izleyen "varsayılan" hesap türü kaldırıldı. Böyle eski bir hesap kendi boş klasörüne taşınıyor ve
  "Giriş yap" diyor.
- **CLI rozeti:** Codex CLI'de veya Claude Code'da şu an açık olan hesabın yanında gösteriliyor.
  Eşleştirme kimlikle yapılıyor (kullanıcı + çalışma alanı / hesap + organizasyon).
- Yeni girişler e-postaya göre değil kimliğe göre eşleşiyor. Böylece aynı kişinin Plus ve Team çalışma alanları
  birbirinin üzerine yazmıyor.
- İlk kurulum artık boş başlıyor.
- *Not:* `v0.6.0` etiketi yanlışlıkla eski commit'e konmuştu. CI'daki sürüm kontrolü bunu yakaladığı için o etiketin
  bir sürümü yok.

## 0.5.1 — 2026-11-26
**Kimlik kilidi.**
- CLI'yi izleyen bir hesap, CLI'de kullanıcı değişince sessizce başka birinin verisini gösteriyordu. Hesaplar artık
  ilk veride kimliklerine kilitleniyor; başka bir kimliğin verisini göstermiyor.
- Aynı hesabı gösteren iki satır **⧉** işaretiyle uyarılıyor.

## 0.5.0 — 2026-11-26
**Altı dil, sistem tepsisi, yeni README.**
- Arayüz Türkçe, İngilizce, Çince, Rusça, İspanyolca ve Almanca. Tüm metinler `src/i18n.rs` dosyasında; Çince için
  Microsoft YaHei yazı tipi yedek olarak yükleniyor.
- Tepsi simgesi: en yoğun hesabın 5 saatlik kullanımını gösteren halka; sol tık aç/kapat, sağ tık menü.
- Simge durumuna küçültme ve isteğe bağlı görev çubuğu düğmesi.
- Tek örnek: uygulama ikinci kez açılınca mevcut pencere öne geliyor.
- `--demo` (sahte verili deneme modu) ve `--shot` (temiz ekran görüntüsü) eklendi. README görselleri bunlarla üretildi.
- README 6 dilde yeniden yazıldı; örnek masaüstü görseli eklendi (`--demo --desktop`).
- Eski (v0.4 öncesi) ayar dosyalarında dil Türkçe kalıyor; yeni kurulumlar Windows dilini izliyor.

## 0.4.0 — 2026-11-26
**Ayarlar yeniden tasarlandı.**
- Sekmeler (Hesaplar / Görünüm / Hakkında), hesap kartları, sürükleyerek sıralama, aç-kapa düğmeleri.
- Widget ayarlardaki sırayı izliyor; istenirse "en çok kullanılan önce".
- Google (Antigravity) ve gelişmiş klasör/token formu kaldırıldı.

## 0.3.0 — 2026-11-26
**Tek satırlık tablo görünümü.**
- Her hesap bir satır: 5 saatlik çubuk, yüzde, sıfırlanmaya kalan süre, haftalık kalan. Servise göre gruplu.
- Ayrıntılar fareyle üzerine gelince; çift tıkla ayrıntılı kart görünümü. Yükseklik ~550 px'ten ~230 px'e indi.

## 0.2.1 — 2026-11-26
- Windows ile başlat kaydı, exe taşındığında kendini güncelliyor. Güncelleme sisteminin ilk gerçek testi bu sürümle yapıldı.

## 0.2.0 — 2026-11-26
**İlk yayın.**
- Buğulu cam görünüm (Win10 tarzı acrylic + OpenGL saydamlık).
- Uygulama içinden giriş: tarayıcıda OAuth (PKCE) ile ChatGPT ve Claude; birden çok hesap.
- Saatlik çubuk + haftalık **kalan** yüzde; ayrıntılı kart görünümü.
- "Adresi yapıştır" yedeği (localhost yönlendirmesi ulaşmazsa).
- GitHub'dan otomatik güncelleme (SHA-256 doğrulamalı), GitHub Actions ile sürüm derleme.

## 0.1 — 2026-11-26 (yayınlanmadı)
- İlk prototip: egui penceresi; Claude Code ve Codex CLI'nin giriş dosyalarını okuyarak 5 saatlik ve haftalık
  kullanımı gösterme. Pencere opaktı, giriş CLI'ye bağlıydı.
