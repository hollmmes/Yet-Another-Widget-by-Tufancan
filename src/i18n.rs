//! UI translations. To add a language: add it to `LANGS` and a column to every row of `STRINGS`
//! (same order). Missing/empty entries fall back to English.

use std::sync::atomic::{AtomicUsize, Ordering};

/// (code, native name). Column order of `STRINGS`.
pub const LANGS: [(&str, &str); 6] = [
    ("tr", "Türkçe"),
    ("en", "English"),
    ("zh", "中文"),
    ("ru", "Русский"),
    ("es", "Español"),
    ("de", "Deutsch"),
];
const EN: usize = 1;

static CURRENT: AtomicUsize = AtomicUsize::new(EN);

/// `code` = "auto" or one of the codes in `LANGS`.
pub fn set_lang(code: &str) {
    let code = if code == "auto" || code.is_empty() { system_lang() } else { code.to_string() };
    let idx = LANGS.iter().position(|(c, _)| *c == code).unwrap_or(EN);
    CURRENT.store(idx, Ordering::Relaxed);
}

pub fn current_code() -> &'static str {
    LANGS[CURRENT.load(Ordering::Relaxed)].0
}

#[cfg(windows)]
fn system_lang() -> String {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 1 {
        return "en".into();
    }
    let s = String::from_utf16_lossy(&buf[..(n as usize - 1)]);
    s.split('-').next().unwrap_or("en").to_lowercase()
}

#[cfg(not(windows))]
fn system_lang() -> String {
    "en".into()
}

/// Translated string for `key` (the key itself if unknown).
pub fn t(key: &'static str) -> &'static str {
    let i = CURRENT.load(Ordering::Relaxed);
    match STRINGS.iter().find(|(k, _)| *k == key) {
        Some((_, row)) if !row[i].is_empty() => row[i],
        Some((_, row)) => row[EN],
        None => key,
    }
}

/// `t` with `{0}` replaced.
pub fn tf(key: &'static str, a: impl std::fmt::Display) -> String {
    t(key).replace("{0}", &a.to_string())
}

#[rustfmt::skip]
static STRINGS: &[(&str, [&str; 6])] = &[
    //                 Türkçe, English, 中文, Русский, Español, Deutsch
    ("app_name", ["AI Kullanım Takip", "AI Usage Tracker", "AI 用量追踪", "Трекер лимитов ИИ", "Monitor de uso de IA", "KI-Nutzungsmonitor"]),
    ("reset_done", ["sıfırlandı", "reset", "已重置", "сброшено", "reiniciado", "zurückgesetzt"]),
    ("u_d", ["g", "d", "天", "д", "d", "T"]),
    ("u_h", ["sa", "h", "时", "ч", "h", "Std"]),
    ("u_m", ["dk", "m", "分", "м", "min", "Min"]),
    ("session_h", ["{0} saat", "{0} h", "{0} 小时", "{0} ч", "{0} h", "{0} Std."]),
    ("days_n", ["{0} gün", "{0} days", "{0} 天", "{0} дн.", "{0} días", "{0} Tage"]),
    ("minutes_n", ["{0} dk", "{0} min", "{0} 分钟", "{0} мин", "{0} min", "{0} Min."]),
    ("weekly", ["Haftalık", "Weekly", "每周", "Неделя", "Semanal", "Wöchentlich"]),
    ("limit", ["Limit", "Limit", "限额", "Лимит", "Límite", "Limit"]),
    ("connected", ["{0} bağlandı", "{0} connected", "{0} 已连接", "{0} подключён", "{0} conectado", "{0} verbunden"]),
    ("cancel", ["iptal", "cancel", "取消", "отмена", "cancelar", "abbrechen"]),
    ("waiting_browser", ["Tarayıcıda giriş bekleniyor", "Waiting for browser sign-in", "等待浏览器登录", "Ожидание входа в браузере", "Esperando inicio de sesión en el navegador", "Warte auf Anmeldung im Browser"]),
    ("sign_in", ["Giriş yap", "Sign in", "登录", "Войти", "Iniciar sesión", "Anmelden"]),
    ("sign_in_tip", ["Tarayıcıda hesabına giriş yap", "Sign in to your account in the browser", "在浏览器中登录你的账号", "Войдите в аккаунт в браузере", "Inicia sesión en tu cuenta en el navegador", "Im Browser beim Konto anmelden"]),
    ("update_btn", ["⬆ v{0} güncelle", "⬆ Update to v{0}", "⬆ 更新到 v{0}", "⬆ Обновить до v{0}", "⬆ Actualizar a v{0}", "⬆ Auf v{0} aktualisieren"]),
    ("update_tip", ["Yeni sürümü indir, doğrula ve yeniden başlat", "Download, verify and restart", "下载、校验并重启", "Скачать, проверить и перезапустить", "Descargar, verificar y reiniciar", "Herunterladen, prüfen und neu starten"]),
    ("updating", ["güncelleniyor…", "updating…", "正在更新…", "обновление…", "actualizando…", "aktualisiere…"]),
    ("update_failed", ["⚠ güncelleme", "⚠ update", "⚠ 更新", "⚠ обновление", "⚠ actualización", "⚠ Update"]),
    ("retry_tip", ["Tekrar denemek için tıkla", "Click to retry", "点击重试", "Нажмите, чтобы повторить", "Haz clic para reintentar", "Klicken zum Wiederholen"]),
    ("settings", ["Ayarlar", "Settings", "设置", "Настройки", "Ajustes", "Einstellungen"]),
    ("close", ["Kapat", "Close", "关闭", "Закрыть", "Cerrar", "Schließen"]),
    ("minimize", ["Simge durumuna küçült", "Minimize", "最小化", "Свернуть", "Minimizar", "Minimieren"]),
    ("refresh_now", ["Şimdi yenile", "Refresh now", "立即刷新", "Обновить сейчас", "Actualizar ahora", "Jetzt aktualisieren"]),
    ("refresh", ["Yenile", "Refresh", "刷新", "Обновить", "Actualizar", "Aktualisieren"]),
    ("add_account", ["Hesap ekle", "Add account", "添加账号", "Добавить аккаунт", "Añadir cuenta", "Konto hinzufügen"]),
    ("add_chatgpt", ["ChatGPT hesabı ekle", "Add ChatGPT account", "添加 ChatGPT 账号", "Добавить аккаунт ChatGPT", "Añadir cuenta de ChatGPT", "ChatGPT-Konto hinzufügen"]),
    ("add_claude", ["Claude hesabı ekle", "Add Claude account", "添加 Claude 账号", "Добавить аккаунт Claude", "Añadir cuenta de Claude", "Claude-Konto hinzufügen"]),
    ("plus_chatgpt", ["+  ChatGPT hesabı", "+  ChatGPT account", "+  ChatGPT 账号", "+  Аккаунт ChatGPT", "+  Cuenta de ChatGPT", "+  ChatGPT-Konto"]),
    ("plus_claude", ["+  Claude hesabı", "+  Claude account", "+  Claude 账号", "+  Аккаунт Claude", "+  Cuenta de Claude", "+  Claude-Konto"]),
    ("detailed_view", ["Ayrıntılı görünüm", "Detailed view", "详细视图", "Подробный вид", "Vista detallada", "Detailansicht"]),
    ("detailed_sub", ["Kart görünümü · widget'a çift tıklayınca da değişir", "Card view · also toggled by double-clicking the widget", "卡片视图 · 双击小组件也可切换", "Карточки · также двойной щелчок по виджету", "Vista de tarjetas · también con doble clic en el widget", "Kartenansicht · auch per Doppelklick aufs Widget"]),
    ("always_on_top", ["Her zaman üstte", "Always on top", "始终置顶", "Поверх всех окон", "Siempre visible", "Immer im Vordergrund"]),
    ("on_top_sub", ["Diğer pencerelerin üzerinde kalsın", "Stay above other windows", "保持在其他窗口之上", "Оставаться поверх других окон", "Mantener sobre otras ventanas", "Über anderen Fenstern bleiben"]),
    ("quit", ["Çıkış", "Quit", "退出", "Выход", "Salir", "Beenden"]),
    ("show_hide", ["Göster / gizle", "Show / hide", "显示 / 隐藏", "Показать / скрыть", "Mostrar / ocultar", "Anzeigen / verbergen"]),
    ("no_accounts", ["Henüz hesap yok", "No accounts yet", "还没有账号", "Аккаунтов пока нет", "Aún no hay cuentas", "Noch keine Konten"]),
    ("add_chatgpt_short", ["ChatGPT ekle", "Add ChatGPT", "添加 ChatGPT", "Добавить ChatGPT", "Añadir ChatGPT", "ChatGPT hinzufügen"]),
    ("add_claude_short", ["Claude ekle", "Add Claude", "添加 Claude", "Добавить Claude", "Añadir Claude", "Claude hinzufügen"]),
    ("login_waiting_for", ["{0} girişi bekleniyor…", "Waiting for {0} sign-in…", "等待 {0} 登录…", "Ожидание входа в {0}…", "Esperando inicio de sesión de {0}…", "Warte auf {0}-Anmeldung…"]),
    ("paste_url", ["📋 Adresi yapıştır", "📋 Paste URL", "📋 粘贴地址", "📋 Вставить адрес", "📋 Pegar URL", "📋 URL einfügen"]),
    ("paste_url_tip", [
        "Tarayıcı \"siteye ulaşılamıyor\" dediyse adres çubuğundaki\nlocalhost/...code=... adresini kopyala ve buna bas",
        "If the browser says \"can't reach this page\", copy the\nlocalhost/...code=... address from the address bar and click this",
        "如果浏览器显示“无法访问此网站”，请复制地址栏中的\nlocalhost/...code=... 地址，然后点击这里",
        "Если браузер пишет «не удаётся получить доступ», скопируйте\nадрес localhost/...code=... из адресной строки и нажмите сюда",
        "Si el navegador dice «no se puede acceder», copia la dirección\nlocalhost/...code=... de la barra y haz clic aquí",
        "Wenn der Browser „nicht erreichbar“ meldet, kopiere die Adresse\nlocalhost/...code=... aus der Adressleiste und klicke hier"]),
    ("no_url_clip", ["Panoda giriş adresi yok — önce tarayıcıdaki adresi kopyala", "No sign-in URL on the clipboard — copy the browser address first", "剪贴板中没有登录地址——请先复制浏览器地址", "В буфере нет адреса входа — сначала скопируйте адрес из браузера", "No hay URL de inicio de sesión en el portapapeles: copia primero la dirección", "Keine Anmelde-URL in der Zwischenablage – zuerst die Browser-Adresse kopieren"]),
    ("last_update", ["Son güncelleme", "Last update", "上次更新", "Последнее обновление", "Última actualización", "Letzte Aktualisierung"]),
    ("updated_at", ["Güncellendi: {0}", "Updated: {0}", "更新于：{0}", "Обновлено: {0}", "Actualizado: {0}", "Aktualisiert: {0}"]),
    ("left_pct", ["kalan %{0}", "{0}% left", "剩余 {0}%", "осталось {0}%", "quedan {0}%", "{0}% übrig"]),
    ("left_pct_short", ["%{0}", "{0}%", "{0}%", "{0}%", "{0}%", "{0}%"]),
    ("used_pct", ["kullanılan %{0}", "{0}% used", "已用 {0}%", "использовано {0}%", "{0}% usado", "{0}% genutzt"]),
    ("loading", ["yükleniyor…", "loading…", "加载中…", "загрузка…", "cargando…", "lädt…"]),
    ("col_week", ["HAFTA", "WEEK", "本周", "НЕДЕЛЯ", "SEMANA", "WOCHE"]),
    ("col_session", ["5 SAAT", "5 HOURS", "5 小时", "5 ЧАСОВ", "5 HORAS", "5 STD."]),
    ("col_week_tip", ["Haftalık kalan · sıfırlanmaya kalan", "Weekly remaining · time until reset", "每周剩余 · 距重置", "Осталось на неделю · до сброса", "Restante semanal · hasta el reinicio", "Wöchentlich übrig · bis zum Zurücksetzen"]),
    ("weekdays", ["Pzt,Sal,Çar,Per,Cum,Cmt,Paz", "Mon,Tue,Wed,Thu,Fri,Sat,Sun", "周一,周二,周三,周四,周五,周六,周日", "Пн,Вт,Ср,Чт,Пт,Сб,Вс", "lun,mar,mié,jue,vie,sáb,dom", "Mo,Di,Mi,Do,Fr,Sa,So"]),
    ("resets_on", ["Sıfırlanma: {0}", "Resets: {0}", "重置时间：{0}", "Сброс: {0}", "Se reinicia: {0}", "Zurückgesetzt: {0}"]),
    ("use_it", ["%{0} hakkın var — sıfırlanmadan kullan, boşa gitmesin", "{0}% left — use it before the reset so it isn't wasted", "还剩 {0}% —— 重置前用掉，别浪费", "Осталось {0}% — используйте до сброса, чтобы не пропало", "Quedan {0}%: úsalo antes del reinicio para no perderlo", "Noch {0}% übrig – vor dem Zurücksetzen nutzen, sonst verfällt es"]),
    ("stale", ["Son veri {0} önce alındı", "Last data from {0} ago", "数据来自 {0} 前", "Данные получены {0} назад", "Datos de hace {0}", "Daten von vor {0}"]),
    ("retry_in", ["{0} sonra tekrar denenecek", "Retrying in {0}", "{0} 后重试", "Повтор через {0}", "Reintento en {0}", "Neuer Versuch in {0}"]),
    ("col_session_tip", ["5 saatlik kullanım · sıfırlanmaya kalan", "5-hour usage · time until reset", "5 小时用量 · 距重置", "Использование за 5 ч · до сброса", "Uso de 5 horas · hasta el reinicio", "5-Std.-Nutzung · bis zum Zurücksetzen"]),
    ("tab_accounts", ["Hesaplar", "Accounts", "账号", "Аккаунты", "Cuentas", "Konten"]),
    ("tab_look", ["Görünüm", "Appearance", "外观", "Вид", "Apariencia", "Darstellung"]),
    ("tab_about", ["Hakkında", "About", "关于", "О программе", "Acerca de", "Über"]),
    ("save", ["Kaydet", "Save", "保存", "Сохранить", "Guardar", "Speichern"]),
    ("discard", ["Vazgeç", "Cancel", "取消", "Отмена", "Cancelar", "Abbrechen"]),
    ("drag_hint", ["⠿ tutamacından sürükleyerek sırala — widget aynı sırayı kullanır.", "Drag the ⠿ handle to reorder — the widget uses the same order.", "拖动 ⠿ 调整顺序——小组件使用相同顺序。", "Перетаскивайте за ⠿, чтобы изменить порядок — виджет использует тот же.", "Arrastra ⠿ para reordenar: el widget usa el mismo orden.", "Am ⠿-Griff ziehen zum Sortieren – das Widget übernimmt die Reihenfolge."]),
    ("drag", ["Sürükle", "Drag", "拖动", "Перетащить", "Arrastrar", "Ziehen"]),
    ("rename_tip", ["Adı değiştirmek için tıkla", "Click to rename", "点击重命名", "Нажмите, чтобы переименовать", "Haz clic para renombrar", "Zum Umbenennen klicken"]),
    ("remove_acc", ["Hesabı kaldır", "Remove account", "移除账号", "Удалить аккаунт", "Eliminar cuenta", "Konto entfernen"]),
    ("relogin", ["Yeniden giriş yap", "Sign in again", "重新登录", "Войти снова", "Volver a iniciar sesión", "Erneut anmelden"]),
    ("show_in_widget", ["Widget'ta göster", "Show in widget", "在小组件中显示", "Показывать в виджете", "Mostrar en el widget", "Im Widget anzeigen"]),
    ("other_account_tip", ["Başka bir hesap eklerken tarayıcıda o siteden çıkış yap ya da gizli pencere kullan; yoksa aynı hesap tekrar gelir.", "To add another account, sign out of that site in your browser or use a private window — otherwise the same account comes back.", "添加其他账号时，请先在浏览器中退出该网站或使用无痕窗口，否则会再次登录同一账号。", "Чтобы добавить другой аккаунт, выйдите из сайта в браузере или используйте приватное окно — иначе вернётся тот же аккаунт.", "Para añadir otra cuenta, cierra sesión en ese sitio o usa una ventana privada; si no, volverá la misma cuenta.", "Für ein weiteres Konto im Browser abmelden oder ein privates Fenster nutzen – sonst kommt dasselbe Konto zurück."]),
    ("g_widget", ["WIDGET", "WIDGET", "小组件", "ВИДЖЕТ", "WIDGET", "WIDGET"]),
    ("g_look", ["GÖRÜNÜM", "APPEARANCE", "外观", "ВИД", "APARIENCIA", "DARSTELLUNG"]),
    ("g_data", ["VERİ", "DATA", "数据", "ДАННЫЕ", "DATOS", "DATEN"]),
    ("sorting", ["Sıralama", "Order", "排序", "Порядок", "Orden", "Reihenfolge"]),
    ("sort_usage", ["En çok kullanılan", "Most used", "最常用", "Самые загруженные", "Más usadas", "Meistgenutzt"]),
    ("sort_mine", ["Benim sıram", "My order", "我的顺序", "Мой порядок", "Mi orden", "Meine Reihenfolge"]),
    ("autostart", ["Windows ile başlat", "Start with Windows", "开机启动", "Запуск с Windows", "Iniciar con Windows", "Mit Windows starten"]),
    ("autostart_sub", ["Oturum açınca widget kendiliğinden açılsın", "Open the widget when you sign in", "登录 Windows 时自动打开", "Открывать виджет при входе в систему", "Abrir el widget al iniciar sesión", "Widget beim Anmelden öffnen"]),
    ("tray", ["Sistem tepsisi simgesi", "Tray icon", "托盘图标", "Значок в трее", "Icono en la bandeja", "Symbol im Infobereich"]),
    ("tray_sub", ["Saatin yanında kullanım halkası · tıkla aç/kapat", "Usage ring next to the clock · click to show/hide", "时钟旁的用量圆环 · 点击显示/隐藏", "Кольцо у часов · щелчок — показать/скрыть", "Anillo junto al reloj · clic para mostrar/ocultar", "Nutzungsring neben der Uhr · Klick zeigt/verbirgt"]),
    ("taskbar", ["Görev çubuğunda göster", "Show in taskbar", "在任务栏显示", "Показывать на панели задач", "Mostrar en la barra de tareas", "In der Taskleiste anzeigen"]),
    ("taskbar_sub", ["Görev çubuğu düğmesi · yeniden açınca etkin", "Taskbar button · applies after restart", "任务栏按钮 · 重启后生效", "Кнопка на панели задач · после перезапуска", "Botón en la barra de tareas · tras reiniciar", "Taskleisten-Schaltfläche · nach Neustart"]),
    ("language", ["Dil", "Language", "语言", "Язык", "Idioma", "Sprache"]),
    ("lang_auto", ["Sistem", "System", "跟随系统", "Системный", "Sistema", "System"]),
    ("glass", ["Cam koyuluğu", "Glass tint", "玻璃色调", "Тон стекла", "Tono del cristal", "Glastönung"]),
    ("width", ["Genişlik", "Width", "宽度", "Ширина", "Ancho", "Breite"]),
    ("refresh_interval", ["Yenileme aralığı", "Refresh interval", "刷新间隔", "Интервал обновления", "Intervalo de actualización", "Aktualisierungsintervall"]),
    ("min_suffix", [" dk", " min", " 分钟", " мин", " min", " Min."]),
    ("alert", ["Uyarı eşiği", "Alert threshold", "警告阈值", "Порог предупреждения", "Umbral de alerta", "Warnschwelle"]),
    ("alert_sub", ["Saatlik kullanım bunu geçince kırmızı", "5-hour usage turns red above this", "5 小时用量超过此值时变红", "Выше этого значения 5-часовое использование красное", "El uso de 5 horas se pone rojo por encima", "Darüber wird die 5-Std.-Nutzung rot"]),
    ("version", ["Sürüm {0}", "Version {0}", "版本 {0}", "Версия {0}", "Versión {0}", "Version {0}"]),
    ("checking", ["denetleniyor…", "checking…", "检查中…", "проверка…", "comprobando…", "prüfe…"]),
    ("up_to_date", ["✓ Güncel", "✓ Up to date", "✓ 已是最新", "✓ Актуальная версия", "✓ Actualizado", "✓ Aktuell"]),
    ("available", ["v{0} mevcut — üstteki butona bas", "v{0} available — use the button at the top", "v{0} 可用——点击顶部按钮", "Доступна v{0} — нажмите кнопку вверху", "v{0} disponible: usa el botón de arriba", "v{0} verfügbar – oben auf die Schaltfläche klicken"]),
    ("check_failed", ["Denetlenemedi", "Couldn't check", "检查失败", "Не удалось проверить", "No se pudo comprobar", "Prüfung fehlgeschlagen"]),
    ("check_updates", ["Güncellemeleri denetle", "Check for updates", "检查更新", "Проверить обновления", "Buscar actualizaciones", "Nach Updates suchen"]),
    ("data_folder", ["Veri klasörü", "Data folder", "数据文件夹", "Папка данных", "Carpeta de datos", "Datenordner"]),
    ("open", ["Aç", "Open", "打开", "Открыть", "Abrir", "Öffnen"]),
    ("privacy", ["Girişler yalnızca bu bilgisayarda saklanır; veriler sadece Anthropic, OpenAI ve güncelleme için GitHub'a gider.", "Sign-ins are stored only on this computer; data goes only to Anthropic, OpenAI and GitHub (updates).", "登录信息只保存在本机；数据只发送到 Anthropic、OpenAI 和 GitHub（更新）。", "Входы хранятся только на этом компьютере; данные уходят только в Anthropic, OpenAI и GitHub (обновления).", "Los inicios de sesión se guardan solo en este equipo; los datos solo van a Anthropic, OpenAI y GitHub (actualizaciones).", "Anmeldungen bleiben auf diesem PC; Daten gehen nur an Anthropic, OpenAI und GitHub (Updates)."]),
    ("open_source", ["Açık kaynak · MIT lisansı", "Open source · MIT license", "开源 · MIT 许可证", "Открытый код · лицензия MIT", "Código abierto · licencia MIT", "Open Source · MIT-Lizenz"]),
    ("login_needed", ["Giriş gerekli", "Sign-in required", "需要登录", "Требуется вход", "Inicio de sesión necesario", "Anmeldung erforderlich"]),
    // Errors
    ("err_auth", ["Oturum geçersiz ya da süresi dolmuş — yeniden giriş yap", "Session invalid or expired — sign in again", "会话无效或已过期——请重新登录", "Сессия недействительна или истекла — войдите снова", "Sesión no válida o caducada: vuelve a iniciar sesión", "Sitzung ungültig oder abgelaufen – erneut anmelden"]),
    ("err_429", ["Hız sınırı (429), sonra tekrar denenecek", "Rate limited (429), will retry", "请求过多 (429)，稍后重试", "Лимит запросов (429), повтор позже", "Límite de solicitudes (429), se reintentará", "Ratenlimit (429), neuer Versuch später"]),
    ("err_conn", ["Bağlantı hatası: {0}", "Connection error: {0}", "连接错误：{0}", "Ошибка соединения: {0}", "Error de conexión: {0}", "Verbindungsfehler: {0}"]),
    ("err_bad_resp", ["Geçersiz yanıt", "Invalid response", "无效响应", "Неверный ответ", "Respuesta no válida", "Ungültige Antwort"]),
    ("err_no_login", ["Giriş bulunamadı — Giriş yap'a bas", "No sign-in found — click Sign in", "未找到登录信息——请点击登录", "Вход не найден — нажмите «Войти»", "No se encontró la sesión: pulsa Iniciar sesión", "Keine Anmeldung gefunden – auf Anmelden klicken"]),
    ("err_refresh", ["Oturum yenilenemedi — yeniden giriş yap", "Couldn't refresh the session — sign in again", "无法刷新会话——请重新登录", "Не удалось обновить сессию — войдите снова", "No se pudo renovar la sesión: vuelve a iniciar sesión", "Sitzung konnte nicht erneuert werden – erneut anmelden"]),
    // Login
    ("lg_folder", ["Klasör oluşturulamadı", "Couldn't create folder", "无法创建文件夹", "Не удалось создать папку", "No se pudo crear la carpeta", "Ordner konnte nicht erstellt werden"]),
    ("lg_port_busy", ["1455 portu meşgul — açık bir `codex login` varsa kapatıp tekrar dene", "Port 1455 is busy — close any running `codex login` and try again", "端口 1455 被占用——请关闭正在运行的 `codex login` 后重试", "Порт 1455 занят — закройте запущенный `codex login` и повторите", "El puerto 1455 está ocupado: cierra cualquier `codex login` y reintenta", "Port 1455 belegt – laufendes `codex login` schließen und erneut versuchen"]),
    ("lg_port", ["Yerel port açılamadı", "Couldn't open a local port", "无法打开本地端口", "Не удалось открыть локальный порт", "No se pudo abrir un puerto local", "Lokaler Port konnte nicht geöffnet werden"]),
    ("lg_token", ["Token alınamadı", "Couldn't get a token", "无法获取令牌", "Не удалось получить токен", "No se pudo obtener el token", "Token konnte nicht abgerufen werden"]),
    ("lg_denied", ["Giriş reddedildi", "Sign-in was denied", "登录被拒绝", "Вход отклонён", "Inicio de sesión denegado", "Anmeldung abgelehnt"]),
    ("lg_state", ["Güvenlik kontrolü tutmadı, tekrar dene", "Security check failed, please try again", "安全校验失败，请重试", "Проверка безопасности не пройдена, повторите", "Falló la comprobación de seguridad, reintenta", "Sicherheitsprüfung fehlgeschlagen, bitte erneut versuchen"]),
    ("lg_timeout", ["Giriş zaman aşımına uğradı (10 dk)", "Sign-in timed out (10 min)", "登录超时（10 分钟）", "Время входа истекло (10 мин)", "Se agotó el tiempo de inicio de sesión (10 min)", "Anmeldung abgelaufen (10 Min.)"]),
    ("lg_done", ["Giriş tamamlandı ✓", "Signed in ✓", "登录成功 ✓", "Вход выполнен ✓", "Sesión iniciada ✓", "Angemeldet ✓"]),
    ("lg_failed", ["Giriş tamamlanamadı", "Sign-in didn't complete", "登录未完成", "Вход не завершён", "No se completó el inicio de sesión", "Anmeldung nicht abgeschlossen"]),
    ("lg_close_tab", ["Bu sekmeyi kapatabilirsin.", "You can close this tab.", "你可以关闭此标签页。", "Эту вкладку можно закрыть.", "Ya puedes cerrar esta pestaña.", "Du kannst diesen Tab schließen."]),
    ("err_identity", ["Bu kaynak artık başka bir hesabı gösteriyor — Giriş yap'a basıp hesabı yeniden bağla", "This source now belongs to a different account — click Sign in to reconnect it", "此来源现在属于另一个账号——请点击登录重新连接", "Источник теперь принадлежит другому аккаунту — нажмите «Войти», чтобы переподключить", "Esta fuente ahora pertenece a otra cuenta: pulsa Iniciar sesión para reconectarla", "Diese Quelle gehört jetzt zu einem anderen Konto – auf Anmelden klicken, um neu zu verbinden"]),
    ("dup_of", ["{0} ile aynı hesap", "Same account as {0}", "与 {0} 是同一账号", "Тот же аккаунт, что и {0}", "Misma cuenta que {0}", "Gleiches Konto wie {0}"]),
    ("dup_tip", ["İki satır aynı kullanıcı ve çalışma alanını gösteriyor. Birini silebilir ya da 🔑 ile başka hesaba bağlayabilirsin.", "Two rows show the same user and workspace. Remove one, or use 🔑 to connect it to another account.", "两行显示的是同一用户和工作区。可以删除其中一个，或用 🔑 连接到其他账号。", "Две строки показывают одного пользователя и рабочее пространство. Удалите одну или подключите её к другому аккаунту через 🔑.", "Dos filas muestran el mismo usuario y espacio de trabajo. Elimina una o usa 🔑 para conectarla a otra cuenta.", "Zwei Zeilen zeigen denselben Nutzer und Workspace. Eine entfernen oder per 🔑 mit einem anderen Konto verbinden."]),
    ("un_confirm", ["AI Kullanım Takip kaldırılsın mı?", "Uninstall AI Usage Tracker?", "要卸载 AI 用量追踪吗？", "Удалить «Трекер лимитов ИИ»?", "¿Desinstalar Monitor de uso de IA?", "KI-Nutzungsmonitor deinstallieren?"]),
    ("un_data", ["Hesap girişleri ve ayarlar da silinsin mi?\n\nHayır dersen yeniden kurduğunda hesapların hazır olur.", "Also delete your sign-ins and settings?\n\nChoose No to keep your accounts for a later reinstall.", "同时删除登录信息和设置吗？\n\n选择“否”可保留账号，方便以后重新安装。", "Удалить также входы и настройки?\n\nНажмите «Нет», чтобы сохранить аккаунты для повторной установки.", "¿Borrar también los inicios de sesión y los ajustes?\n\nElige No para conservar tus cuentas si reinstalas.", "Auch Anmeldungen und Einstellungen löschen?\n\nMit Nein bleiben die Konten für eine spätere Neuinstallation erhalten."]),
    ("cli_badge", ["CLI", "CLI", "CLI", "CLI", "CLI", "CLI"]),
    ("cli_active_codex", ["Codex CLI'de şu an bu hesap açık", "Currently signed in to the Codex CLI", "Codex CLI 当前登录的是此账号", "Сейчас этот аккаунт открыт в Codex CLI", "Esta cuenta tiene la sesión abierta en Codex CLI", "Aktuell in der Codex CLI angemeldet"]),
    ("cli_active_claude", ["Claude Code'da şu an bu hesap açık", "Currently signed in to Claude Code", "Claude Code 当前登录的是此账号", "Сейчас этот аккаунт открыт в Claude Code", "Esta cuenta tiene la sesión abierta en Claude Code", "Aktuell in Claude Code angemeldet"]),
    ("err_no_data", ["Bu hesapta limit bilgisi yok", "No limit data for this account", "该账号没有限额数据", "Нет данных о лимитах", "No hay datos de límites para esta cuenta", "Keine Limitdaten für dieses Konto"]),
];
