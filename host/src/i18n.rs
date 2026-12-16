//! Mehrsprachigkeit: Deutsch, wenn Windows auf Deutsch eingestellt ist; Chinesisch, wenn
//! Windows auf Chinesisch eingestellt ist; sonst Englisch.

use std::sync::OnceLock;

static GERMAN: OnceLock<bool> = OnceLock::new();
static CHINESE: OnceLock<bool> = OnceLock::new();

pub fn is_german() -> bool {
    *GERMAN.get_or_init(ui_is_german)
}

pub fn is_chinese() -> bool {
    *CHINESE.get_or_init(ui_is_chinese)
}

#[cfg(windows)]
fn ui_is_german() -> bool {
    // primäre Sprach-ID 0x07 = Deutsch (de-DE, de-AT, de-CH …)
    let lang = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    lang & 0x3ff == 0x07
}

#[cfg(windows)]
fn ui_is_chinese() -> bool {
    // primäre Sprach-ID 0x04 = Chinesisch (zh-CN, zh-TW, zh-HK …)
    let lang = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    lang & 0x3ff == 0x04
}

#[cfg(not(windows))]
fn ui_is_german() -> bool {
    std::env::var("LANG")
        .map(|l| l.starts_with("de"))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn ui_is_chinese() -> bool {
    std::env::var("LANG")
        .map(|l| l.starts_with("zh"))
        .unwrap_or(false)
}

/// Chinesische Übersetzung zu einem deutschen oder englischen Text.
fn zh(txt: &str) -> Option<&'static str> {
    match txt {
        "Als Bildschirm verwenden" => Some("用作屏幕"),
        "Als zweiten Bildschirm verwenden? Dafür wird die USBCD-App darauf installiert." => Some("将其用作第二个屏幕? 这会在其上安装 USBCD 应用。"),
        "Android-Gerät erkannt" => Some("检测到 Android 设备"),
        "Anzeigeeinstellungen …" => Some("显示设置…"),
        "App-Installation fehlgeschlagen" => Some("应用安装失败"),
        "Auf dem Tablet anzeigen" => Some("在平板上显示"),
        "Auf dem Tablet ist nicht genug Speicher frei, um die USBCD-App zu installieren. Bitte in den Einstellungen unter „Speicher“ Platz schaffen, z. B. Apps, Fotos oder Videos löschen, und das Tablet neu anstecken." => Some("平板存储空间不足, 无法安装 USBCD 应用。请在“设置 → 存储”中清理空间, 例如删除应用、照片或视频, 然后重新连接平板。"),
        "Auf dem Tablet „USB-Debugging zulassen?“ mit „Immer von diesem Computer zulassen“ bestätigen." => Some("在平板上确认“允许 USB 调试?”并勾选“始终允许来自此计算机”。"),
        "Autostart ausgeschaltet" => Some("已关闭开机自启"),
        "Autostart eingeschaltet" => Some("已开启开机自启"),
        "Autostart nicht möglich" => Some("无法设置开机自启"),
        "Bildqualität" => Some("画质"),
        "Bildschirme erweitern" => Some("扩展显示器"),
        "Bitte Windows-Taste + P drücken und „Erweitern“ wählen." => Some("请按 Windows 键 + P 并选择“扩展”。"),
        "Bitte die USBCD-App auf dem Tablet installieren (USBCD-Setup erneut ausführen oder Android Studio → Run)." => Some("请在平板上安装 USBCD 应用(重新运行 USBCD 安装程序或 Android Studio → Run)。"),
        "Das Tablet erlaubt keine Installation über USB. Bitte eine offene Abfrage auf dem Tablet bestätigen und in den Entwickleroptionen „Über USB installieren“ einschalten, falls es die Option gibt. Danach das Tablet neu anstecken." => Some("平板不允许通过 USB 安装。请确认平板上打开的询问, 并在开发者选项中开启“通过 USB 安装”(如果存在该选项)。然后重新连接平板。"),
        "Das Tablet hat 5 Minuten lang nicht geantwortet. Bitte nachsehen, ob dort eine Abfrage offen ist, und das Tablet neu anstecken." => Some("平板 5 分钟未响应。请检查平板上是否有未处理的询问, 然后重新连接平板。"),
        "Das Tablet hat 5 Minuten lang nicht geantwortet. Bitte nachsehen, ob dort eine Abfrage offen ist, und „Auto Blocker“ ausschalten (Einstellungen → Sicherheit und Datenschutz → Auto Blocker), dort auch das automatische Wiedereinschalten. Danach das Tablet neu anstecken." => Some("平板 5 分钟未响应。请检查是否有未处理的询问, 并关闭“自动拦截”(设置 → 安全与隐私 → 自动拦截), 同时关闭其自动重新开启。然后重新连接平板。"),
        "Der USBCD-Hilfsdienst läuft nicht – bitte das USBCD-Setup erneut ausführen" => Some("USBCD 辅助服务未运行 – 请重新运行 USBCD 安装程序"),
        "Der virtuelle Monitor erscheint nicht – display_match in usbcd.toml prüfen" => Some("虚拟显示器未出现 – 请检查 usbcd.toml 中的 display_match"),
        "Die App konnte nicht installiert werden. Details: Menü → „Einstellungen und Log öffnen“." => Some("应用未能安装。详情: 菜单 → “打开设置和日志”。"),
        "Die Bildübertragung (FFmpeg) bricht ständig ab – encoder = \"software\" in usbcd.toml testen" => Some("画面传输 (FFmpeg) 频繁中断 – 请在 usbcd.toml 中尝试 encoder = \"software\""),
        "Die Kamera des Tablets läuft nur, während eine App sie benutzt." => Some("平板相机仅在应用使用它时运行。"),
        "Die USBCD-App auf dem Tablet antwortet nicht – ist das Tablet entsperrt?" => Some("平板上的 USBCD 应用无响应 – 平板是否已解锁?"),
        "Die USBCD-App auf dem Tablet ist veraltet – bitte das Tablet neu anstecken, dann wird sie aktualisiert" => Some("平板上的 USBCD 应用已过期 – 请重新连接平板, 它将自动更新"),
        "Die USBCD-App auf dem Tablet lehnt die Anmeldung ab. Bitte die App auf dem Tablet schließen und das Tablet neu anstecken." => Some("平板上的 USBCD 应用拒绝登录。请在平板上关闭该应用, 然后重新连接平板。"),
        "Die USBCD-Kamera konnte nicht angelegt werden" => Some("无法创建 USBCD 相机"),
        "Die mitgelieferte FFmpeg-Version ist zu alt. Bitte das USBCD-Setup neu bauen und installieren." => Some("附带的 FFmpeg 版本过旧。请重新构建并安装 USBCD 安装程序。"),
        "Die vorhandene USBCD-App passt nicht zu dieser Version. Bitte sie auf dem Tablet deinstallieren und das Tablet neu anstecken." => Some("已安装的 USBCD 应用与此版本不匹配。请在平板上卸载它, 然后重新连接平板。"),
        "Einstellungen und Log öffnen" => Some("打开设置和日志"),
        "FFmpeg fehlt. Bitte das USBCD-Setup erneut ausführen." => Some("缺少 FFmpeg。请重新运行 USBCD 安装程序。"),
        "Fehler – Details im Log" => Some("错误 – 详见日志"),
        "Frontkamera (Selfie)" => Some("前置摄像头 (自拍)"),
        "Gerät wird nicht verwendet" => Some("设备不会被使用"),
        "Geräte" => Some("设备"),
        "Hoch (40 Mbit/s)" => Some("高 (40 Mbit/s)"),
        "In Teams, Discord, Zoom oder im Browser als Kamera wählen:" => Some("在 Teams、Discord、Zoom 或浏览器中选择它作为相机:"),
        "Info-Anzeige auf dem Tablet" => Some("平板上的信息显示"),
        "Jetzt aktualisieren" => Some("立即更新"),
        "Kamera des Tablets als Webcam" => Some("将平板相机用作网络摄像头"),
        "Kamera für die Webcam" => Some("网络摄像头使用的相机"),
        "Kamera wird gestartet …" => Some("正在启动相机…"),
        "Kamerazugriff am Tablet verweigert" => Some("平板拒绝相机访问"),
        "Kein Tablet gefunden" => Some("未找到平板"),
        "Linear (Standard)" => Some("线性 (默认)"),
        "Log öffnen" => Some("打开日志"),
        "Menü: Klick auf das USBCD-Symbol in der Taskleiste." => Some("菜单: 单击任务栏中的 USBCD 图标。"),
        "Neu:" => Some("新增:"),
        "Neuer Versuch in 15 s. Details: Menü → „Einstellungen und Log öffnen“." => Some("15 秒后重试。详情: 菜单 → “打开设置和日志”。"),
        "Neues Gerät erkannt" => Some("检测到新设备"),
        "Nie für dieses Gerät" => Some("绝不用于此设备"),
        "Quellcode:" => Some("源代码:"),
        "Radierer, solange gedrückt" => Some("按住时擦除"),
        "Rückkamera" => Some("后置摄像头"),
        "Samsung blockiert die Installation. Bitte „Auto Blocker“ ausschalten (Einstellungen → Sicherheit und Datenschutz → Auto Blocker), dort auch das automatische Wiedereinschalten, und das Tablet neu anstecken." => Some("三星阻止了安装。请关闭“自动拦截”(设置 → 安全与隐私 → 自动拦截), 同时关闭其自动重新开启, 然后重新连接平板。"),
        "Seitentaste des Stifts" => Some("手写笔侧键"),
        "Sicherheitswarnung" => Some("安全警告"),
        "Sicherheitswarnung: Ein fremdes Programm gibt sich als USBCD-Hilfsdienst aus" => Some("安全警告: 有程序冒充 USBCD 辅助服务"),
        "Sicherheitswarnung: Eine andere App auf dem Tablet gibt sich als USBCD aus. Es wurde nichts übertragen. Bitte unbekannte Apps auf dem Tablet prüfen." => Some("安全警告: 平板上的其他应用冒充 USBCD。未传输任何内容。请检查平板上的未知应用。"),
        "Sparsam (10 Mbit/s)" => Some("省流量 (10 Mbit/s)"),
        "Standard (automatisch)" => Some("标准 (自动)"),
        "Stiftdruck" => Some("手写笔压感"),
        "Tablet ausgeschaltet" => Some("平板已关机"),
        "Tablet getrennt" => Some("平板已断开"),
        "Tablet ist noch kein eigener Bildschirm" => Some("平板还不是独立屏幕"),
        "Tablet kann das Bild nicht anzeigen" => Some("平板无法显示画面"),
        "Tablet nicht verbunden" => Some("平板未连接"),
        "Tablet verbunden" => Some("平板已连接"),
        "Tablet wieder einschalten" => Some("重新开启平板"),
        "Tablet wird verbunden …" => Some("正在连接平板…"),
        "Tablet-Anzeige beendet" => Some("平板显示已停止"),
        "Tablet-Helligkeit" => Some("平板亮度"),
        "Tele" => Some("长焦"),
        "Ton zum Tablet übertragen" => Some("向平板传输声音"),
        "Ton übers Tablet: Soundeinstellungen →" => Some("通过平板发声: 声音设置 →"),
        "Touch und Stift am Tablet" => Some("平板上的触控与手写笔"),
        "USBCD beenden" => Some("退出 USBCD"),
        "USBCD läuft" => Some("USBCD 正在运行"),
        "USBCD unterstützen" => Some("支持 USBCD"),
        "USBCD-App fehlt auf dem Tablet" => Some("平板上缺少 USBCD 应用"),
        "USBCD-App wird aktualisiert" => Some("正在更新 USBCD 应用"),
        "USBCD-App wird installiert" => Some("正在安装 USBCD 应用"),
        "USBCD-Update verfügbar" => Some("有可用的 USBCD 更新"),
        "USBCD-Update wird geladen" => Some("正在下载 USBCD 更新"),
        "USBCD: Bildübertragung nicht möglich" => Some("USBCD: 无法传输画面"),
        "USBCD: Erweitern fehlgeschlagen" => Some("USBCD: 扩展失败"),
        "USBCD: Hilfsdienst fehlt" => Some("USBCD: 缺少辅助服务"),
        "Ultraweitwinkel" => Some("超广角"),
        "Um es als Bildschirm zu nutzen: auf dem Gerät „USB-Debugging zulassen?“ bestätigen. Sonst einfach ignorieren." => Some("要将其用作屏幕: 请在设备上确认“允许 USB 调试?”。否则请直接忽略。"),
        "Ungültige Display-Daten vom Tablet" => Some("来自平板的显示数据无效"),
        "Update auf {v} installieren …" => Some("安装更新 {v}…"),
        "Verbunden" => Some("已连接"),
        "Version überspringen" => Some("跳过此版本"),
        "Virtual Display Driver nicht im Geräte-Manager gefunden – USBCD-Setup erneut ausführen" => Some("在设备管理器中未找到 Virtual Display Driver – 请重新运行 USBCD 安装程序"),
        "Was ist neu in {v}?" => Some("{v} 有什么新功能？"),
        "Was ist neu?" => Some("有什么新功能?"),
        "Webcam ausgeschaltet" => Some("网络摄像头已关闭"),
        "Webcam eingeschaltet" => Some("网络摄像头已开启"),
        "Webcam nicht verfügbar" => Some("网络摄像头不可用"),
        "Weich (wenig Kraft nötig)" => Some("轻柔 (需很小的力)"),
        "Wird vorbereitet …" => Some("正在准备…"),
        "Zum Fortsetzen: USBCD-Symbol → „Auf dem Tablet anzeigen“ oder die USBCD-App auf dem Tablet öffnen." => Some("要继续: USBCD 图标 → “在平板上显示”, 或打开平板上的 USBCD 应用。"),
        "als Bildschirm verwenden" => Some("用作屏幕"),
        "kein Tablet-Lautsprecher gefunden – VB-CABLE fehlt, USBCD-Setup erneut ausführen" => Some("未找到平板扬声器 – 缺少 VB-CABLE, 请重新运行 USBCD 安装程序"),
        "nicht gefunden – Virtual Display Driver fehlt – USBCD-Setup erneut ausführen" => Some("未找到 – 缺少 Virtual Display Driver – 请重新运行 USBCD 安装程序"),
        "nie verwenden" => Some("永不使用"),
        "Änderbar jederzeit im USBCD-Menü unter „Geräte“." => Some("可随时在 USBCD 菜单的“设备”下更改。"),
        "Über USBCD" => Some("关于 USBCD"),
        "Über USBCD …" => Some("关于 USBCD…"),
        "Damit die Webcam ein Bild zeigt: am Tablet Einstellungen → Apps → USBCD → Berechtigungen → Kamera erlauben." => Some("请在平板上打开“设置 → 应用 → USBCD → 权限”，允许访问相机，以便网络摄像头显示画面。"),
        "Diese Windows-Version kennt keine virtuellen Kameras (ab Windows 11)" => Some("当前系统不支持虚拟摄像头，需要 Windows 11 或更高版本"),
        "Wieder einschalten: USBCD-Menü › Tablet wieder einschalten" => Some("重新开启：USBCD 菜单 → 重新开启平板"),
        "Tablet per USB-C mit dem PC verbinden" => Some("请通过 USB-C 将平板连接到电脑"),
        "Bitte am Tablet den Kamerazugriff erlauben" => Some("请在平板上允许访问相机"),
        "Kamerazugriff am Tablet nicht erlaubt" => Some("平板未授予相机访问权限"),
        "Tablet: Einstellungen › Apps › USBCD › Berechtigungen › Kamera" => Some("平板：设置 → 应用 → USBCD → 权限 → 相机"),
        "Dieses Tablet hat keine Frontkamera" => Some("此平板没有前置摄像头"),
        "Andere Kamera wählen: USBCD-Menü › Kamera für die Webcam" => Some("切换相机：USBCD 菜单 → 网络摄像头所用相机"),
        "Tablet-Kamera nicht verfügbar" => Some("平板相机不可用"),
        "Vielleicht benutzt eine andere App auf dem Tablet die Kamera" => Some("平板上的其他应用可能正在使用相机"),
        "Ein anderes Programm belegt den Anschluss der USBCD-Webcam. Die Webcam bleibt aus. Bitte unbekannte Programme prüfen." => Some("其他程序占用了 USBCD 的摄像头连接。摄像头将保持关闭，请检查是否有陌生程序运行。"),
        "USBCD Tablet Lautsprecher" => Some("USBCD 平板扬声器"),
        "Neues Gerät erkannt – im Menü unter „Geräte“ bestätigen" => Some("检测到新设备，请在菜单的“设备”中确认"),
        "Bitte das Tablet per USB-C anschließen. Beim ersten Mal am Tablet 7× auf „Buildnummer“ tippen und in den Entwickleroptionen „USB-Debugging“ einschalten. Samsung: „Auto Blocker“ samt automatischem Wiedereinschalten ausschalten." => Some("请通过 USB-C 连接平板。首次连接时，请在平板上连续点按 7 次“版本号”，然后在开发者选项中打开“USB 调试”。三星设备请检查“自动拦截器”和“自动开启”设置。"),
        "Der Tablet-Monitor wurde entfernt." => Some("已移除平板显示器。"),
        "Auf dem Tablet USB-Debugging erlauben" => Some("请在平板上允许 USB 调试"),
        "Tablet erkannt – bitte erlauben" => Some("检测到平板，请授权"),
        "Tablet ausgeschaltet – Menü → „Tablet wieder einschalten“" => Some("平板已关闭，请在菜单中选择“重新开启平板”"),
        "USBCD-App wird auf dem Tablet installiert …" => Some("正在平板上安装 USBCD…"),
        "Einen Moment – die App wird auf das Tablet übertragen." => Some("正在向平板传输应用，请稍候。"),
        "Tablet angeschlossen – USBCD-App fehlt" => Some("平板已连接，尚未安装 USBCD 应用"),
        "Tablet angeschlossen – Anzeige beendet" => Some("平板已连接，已停止显示"),
        "Windows spiegelt die Anzeige oder nutzt nur den PC-Bildschirm. „Bildschirme erweitern“ behebt das – wie Windows-Taste + P → Erweitern." => Some("Windows 正在复制屏幕或仅使用电脑屏幕。请选择“扩展显示器”，也可以按 Windows 键 + P 选择“扩展”。"),
        "Kein Decoder dieses Tablets kann das Bild vom PC dekodieren, auch nicht in kleinerer Auflösung. Details: Menü → „Einstellungen und Log öffnen“." => Some("即使降低分辨率，平板也无法解码电脑画面。详情请查看菜单中的“打开设置和日志”。"),
        "USBCD: Übertragung fehlgeschlagen" => Some("USBCD：传输失败"),
        "Schaltet für USBCD den virtuellen Tablet-Monitor ein und aus. Nimmt nur feste Befehle der installierten USBCD.exe an." => Some("为 USBCD 开启和关闭虚拟平板显示器。仅接受已安装的 USBCD.exe 发出的预定义命令。"),
        "Wartet auf Tablet (per USB-C anschließen)" => Some("等待平板连接（请使用 USB-C）"),
        "USBCD wird ohne jede Gewährleistung bereitgestellt, soweit das Gesetz es zulässt." => Some("在法律允许的范围内，USBCD 不提供任何担保。"),
        "Lizenztexte (auch der mitgelieferten Komponenten) jetzt öffnen?" => Some("现在打开许可协议（含随附组件）吗？"),
        "Maximal (gleichbleibende Qualität, für starke PCs)" => Some("最高画质（恒定质量，适合高性能电脑）"),
        "Standbilder verlustfrei (exakte Farben, für starke PCs)" => Some("静态画面无损传输（色彩准确，适合高性能电脑）"),
        "Hart (feiner bei leichtem Druck)" => Some("偏硬（轻压时控制更精细）"),
        "Rechtsklick (Standard, auch per Klick in der Luft)" => Some("右键单击（默认，支持悬空按键）"),
        "Noch keine Geräte angeschlossen" => Some("尚未连接过设备"),
        "Nativ" => Some("平板原生分辨率"),
        "Windows-Einstellung" => Some("沿用 Windows 设置"),
        "Vollbild strecken" => Some("铺满屏幕（允许拉伸）"),
        "Seitenverhältnis beibehalten" => Some("保持比例（居中显示）"),
        "Tablet mit dem PC-Bildschirm aus- und einschalten" => Some("平板屏幕随电脑屏幕同步开关"),
        "„Nicht stören“ auf dem Tablet, solange es Monitor ist" => Some("用作显示器时开启平板勿扰模式"),
        "Lautstärketasten des Tablets regeln den Tablet-Lautsprecher" => Some("用平板音量键调节平板扬声器音量"),
        "Tablet ausschalten (Bild und Ton)" => Some("关闭平板画面和声音"),
        "Tablet-Auflösung" => Some("平板分辨率"),
        "Bildanpassung" => Some("屏幕适配"),
        "Soundeinstellungen (USBCD Tablet Lautsprecher wählen) …" => Some("声音设置（选择 USBCD 平板扬声器）…"),
        "Beim Anmelden automatisch starten" => Some("登录时自动启动"),
        "Automatisch nach Updates suchen" => Some("自动检查更新"),
        "Die USBCD-Kamera ist aus Windows entfernt." => Some("已从 Windows 移除 USBCD 摄像头。"),
        "USBCD startet nicht mehr automatisch beim Anmelden." => Some("已取消登录时自动启动 USBCD。"),
        "USBCD startet beim Anmelden automatisch." => Some("已设置登录时自动启动 USBCD。"),
        "Version {v} ist erschienen (installiert: {i})." => Some("发现新版本 {v}（当前版本 {i}）。"),
        "USBCD-Update nicht installiert" => Some("未安装 USBCD 更新"),
        "Version {v} wird heruntergeladen und geprüft …" => Some("正在下载并验证版本 {v}…"),
        "Die Signatur konnte nicht geladen werden. Bitte später erneut versuchen." => Some("无法下载签名，请稍后重试。"),
        "Das Setup konnte nicht heruntergeladen werden. Bitte später erneut versuchen." => Some("无法下载安装程序，请稍后重试。"),
        "Das heruntergeladene Setup trägt keine gültige Unterschrift des USBCD-Herausgebers und wurde gelöscht. Bitte melde das im USBCD-Projekt auf GitHub." => Some("下载的安装程序没有有效的 USBCD 发布者签名，已将其删除。请在 GitHub 的 USBCD 项目中报告此问题。"),
        "Das Setup ist nicht neuer als die installierte Version." => Some("安装程序的版本不高于当前版本。"),
        "Das Setup konnte nicht gestartet werden." => Some("无法启动安装程序。"),
        "USBCD ist freie Software unter der GNU General Public License v3.0 oder später. Du darfst es benutzen, weitergeben und verändern." => Some("USBCD 是自由软件，遵循 GNU 通用公共许可证第 3 版或更高版本。你可以使用、分享和修改本软件。"),
        _ => None,
    }
}

/// Text in der Sprache von Windows.
pub fn tr<'a>(de: &'a str, en: &'a str) -> &'a str {
    if is_chinese() {
        if let Some(zh) = zh(de) {
            return zh;
        }
        if let Some(zh) = zh(en) {
            return zh;
        }
    }
    if is_german() {
        de
    } else {
        en
    }
}
