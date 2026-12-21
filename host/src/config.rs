use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Auswahl-Einstellung, die in `usbcd.toml` als Text steht (z. B. `encoder = "auto"`).
/// Ein unbekannter Text gilt als Standardwert (wie bisher) und wird im Log vermerkt.
#[macro_export]
macro_rules! text_choice {
    ($name:ident { $($var:ident = $txt:literal),+ $(,)? }) => {
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$var => $txt,)+
                }
            }
        }
        impl std::str::FromStr for $name {
            type Err = ();
            fn from_str(s: &str) -> Result<Self, ()> {
                match s {
                    $($txt => Ok($name::$var),)+
                    _ => Err(()),
                }
            }
        }
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                Ok(text.parse().unwrap_or_else(|_| {
                    let def = $name::default();
                    $crate::log!(
                        "Einstellung {:?} unbekannt – nutze {:?}",
                        text,
                        def.as_str()
                    );
                    def
                }))
            }
        }
    };
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Pfad zu adb.exe ("adb" = aus PATH bzw. Android-SDK automatisch suchen)
    pub adb_path: String,
    /// Pfad zu ffmpeg.exe (FFmpeg 8.0 oder neuer, wegen gfxcapture)
    pub ffmpeg_path: String,
    /// tatsächlich verwendete Programme (ermittelt, nicht gespeichert)
    #[serde(skip)]
    pub adb_exe: String,
    #[serde(skip)]
    pub ffmpeg_exe: String,
    /// Paketname der Tablet-App
    pub android_package: String,
    pub video_port: u16,
    pub audio_port: u16,

    /// "auto" | "nvenc" | "amf" | "qsv" | "software"
    pub encoder: crate::video::EncoderSetting,
    /// "auto" | "hevc" | "avc"
    pub codec: crate::video::CodecSetting,
    /// 0 = automatisch aus Auflösung × Bildrate (Menü „Bildqualität“)
    pub bitrate_mbps: u32,
    /// Bildqualität „Maximal“: gleichbleibende Qualität statt gleichbleibender Datenrate
    /// (NVIDIA), sonst die höchste Datenrate – für starke PCs; Vorrang vor bitrate_mbps
    pub quality_max: bool,
    /// Vorrang für die Bildübertragung: ffmpeg bekommt beim Grafikchip die Stufe „hoch“ und
    /// bei der CPU „höher als normal“ (wie bei Game-Streaming-Servern)
    pub stream_priority: bool,
    /// Standbilder verlustfrei: steht das Bild still, schickt USBCD ein pixelgenaues Bild
    /// hinterher (exakte Farben, scharfe farbige Schrift) – für starke PCs
    pub lossless_stills: bool,
    /// Helligkeit des Tablets in Prozent (0 = Gerätehelligkeit; Menü „Tablet-Helligkeit“)
    pub tablet_brightness: u32,
    /// 0 = keine Begrenzung (Tablet-Maximum)
    pub max_fps: u32,
    pub capture_cursor: bool,

    /// Textstücke, an denen der virtuelle Monitor erkannt wird
    pub display_match: Vec<String>,
    /// Virtuellen Monitor abschalten, solange kein Tablet steckt
    pub disable_display_when_unplugged: bool,

    pub audio_enabled: bool,
    /// Textstücke im Namen des virtuellen Lautsprechers
    pub audio_device_match: Vec<String>,
    /// Beim Anstecken automatisch als Standard-Wiedergabegerät setzen (Standard: nein –
    /// den Tablet-Lautsprecher wählt man selbst in den Windows-Soundeinstellungen)
    pub auto_switch_audio: bool,
    /// Lautsprecher in Windows so benennen (leer = nicht umbenennen)
    pub audio_device_rename: String,
    /// "auto" | "manual" | "off" – wie die Windows-Lautstärke angewendet wird
    pub volume_mode: crate::audio::VolumeMode,
    /// Aufnahmeseite von VB-CABLE („CABLE Output“) ausblenden, damit Programme den
    /// Tablet-Ton nicht als Mikrofon aufnehmen können
    pub hide_cable_output: bool,
    /// Zuletzt genutzte Position des Tablet-Monitors (wird automatisch gemerkt,
    /// wenn du ihn in den Windows-Anzeigeeinstellungen verschiebst)
    pub display_position: Option<crate::display::Placement>,
    /// Touch und S Pen am Tablet steuern Windows
    pub tablet_input: bool,
    /// Druckkurve des S Pen: "soft" (weich – wenig Kraft nötig) | "linear" | "hard" (hart)
    pub pen_pressure: crate::input::PenPressure,
    /// Seitentaste des S Pen: "right_click" (Rechtsklick, auch per Klick in der Luft) |
    /// "eraser" (Radierer, solange gedrückt)
    pub pen_button: crate::input::ButtonMode,
    /// Info-Anzeige (Bilder/s, Datenrate, Laufzeiten) auf dem Tablet
    pub show_stats: bool,
    /// Tablet-Display aus, wenn der PC-Bildschirm ausgeht oder der PC gesperrt wird
    pub follow_pc_power: bool,
    /// Kamera des Tablets als Webcam „USBCD Tablet Webcam“ anbieten (nie als Standard-
    /// kamera; die Tablet-Kamera läuft nur, während eine App sie benutzt). Welche Kamera:
    /// `webcam_camera` beim jeweiligen Gerät, sonst die Frontkamera.
    pub webcam: bool,
    /// „Nicht stören“ auf dem Tablet, solange es als Monitor läuft (braucht einmal die
    /// Erlaubnis auf dem Tablet; danach wird der vorherige Zustand wiederhergestellt)
    pub tablet_dnd: bool,
    /// Lautstärketasten des Tablets regeln den Tablet-Lautsprecher in Windows
    pub tablet_volume_keys: bool,
    /// Bilder nur senden, wenn sich auf dem Tablet-Monitor etwas ändert (spart Grafikkarte,
    /// USB und Tablet-Akku). Nur bei Tablets, deren Dekoder nachweislich jedes Bild sofort
    /// ausgibt – sonst wie bisher ein gleichmäßiger Bildstrom.
    pub sparse_frames: bool,
    /// Täglich bei GitHub nach einer neuen USBCD-Version sehen (Menü „Automatisch nach
    /// Updates suchen“). Installiert wird nur nach Klick und nur mit gültiger Signatur.
    pub update_check: bool,
    /// Diese Version nicht mehr per Benachrichtigung anbieten („Version überspringen“);
    /// im Menü bleibt das Update trotzdem wählbar.
    pub update_skip: String,
    /// Nur zum Testen (steht nicht in usbcd.toml, solange 0): so viele Übertragungsstufen
    /// lässt die App absichtlich scheitern – zeigt das Ausweichen auf einem Tablet, das alles
    /// kann. Dabei wird nichts gemerkt.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub test_decoder_fail: u32,
    /// Bekannte Geräte (Seriennummer → Entscheidung). Unbekannte Geräte werden nie
    /// ungefragt verändert – USBCD fragt erst nach.
    pub devices: std::collections::BTreeMap<String, KnownDevice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnownDevice {
    /// Anzeigename, z. B. „Tab S6 Lite von Samuel“
    pub name: String,
    /// true = als Bildschirm verwenden, false = nie verwenden
    #[serde(rename = "use")]
    pub use_as_display: bool,
    /// Prüfergebnis der App beim ersten Verbinden: gibt der Dekoder jedes Bild sofort aus?
    /// (None = noch nicht geprüft; Zeile löschen = beim nächsten Verbinden neu prüfen)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoder_prompt: Option<bool>,
    /// Bessere Übertragungsstufen sind auf diesem Tablet gescheitert: hier beginnen
    /// (gilt für eine App-/Android-Version und höchstens 14 Tage; Zeile löschen = neu probieren)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_fallback: Option<crate::ladder::Fallback>,
    /// Kamera des Tablets für die Webcam (ID wie Android sie meldet; gewählt im Menü
    /// „Kamera für die Webcam“). Fehlt die Zeile, nimmt USBCD die Frontkamera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webcam_camera: Option<String>,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

impl Default for Config {
    fn default() -> Self {
        Self {
            adb_path: "adb".into(),
            ffmpeg_path: "ffmpeg".into(),
            adb_exe: String::new(),
            ffmpeg_exe: String::new(),
            android_package: "de.samuel.usbcd".into(),
            video_port: 27183,
            audio_port: 27184,
            encoder: Default::default(),
            codec: Default::default(),
            bitrate_mbps: 0,
            quality_max: false,
            stream_priority: true,
            lossless_stills: false,
            tablet_brightness: 100,
            max_fps: 0,
            capture_cursor: true,
            display_match: vec![
                "Virtual Display Driver".into(),
                "MttVDD".into(),
                "MTT1337".into(),
            ],
            disable_display_when_unplugged: true,
            audio_enabled: true,
            audio_device_match: vec![
                "USBCD Tablet".into(),
                "Tablet-Lautsprecher".into(),
                "Tablet Speakers".into(),
                "VB-Audio Virtual Cable".into(),
                "CABLE Input".into(),
                "Virtual Audio Driver".into(),
            ],
            auto_switch_audio: false,
            audio_device_rename: crate::i18n::tr(
                "USBCD Tablet Lautsprecher",
                "USBCD Tablet Speakers",
            )
            .into(),
            volume_mode: Default::default(),
            hide_cable_output: true,
            display_position: None,
            tablet_input: true,
            pen_pressure: Default::default(),
            pen_button: Default::default(),
            show_stats: false,
            follow_pc_power: true,
            webcam: false,
            tablet_dnd: false,
            tablet_volume_keys: true,
            sparse_frames: true,
            update_check: true,
            update_skip: String::new(),
            test_decoder_fail: 0,
            devices: Default::default(),
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Ordner für Konfiguration und Log: %LOCALAPPDATA%\USBCD
/// (die exe selbst liegt schreibgeschützt unter Programme).
pub fn data_dir() -> PathBuf {
    let d = std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("USBCD"))
        .unwrap_or_else(exe_dir);
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Config {
    /// Lädt `usbcd.toml` aus dem Datenordner; legt sie mit Standardwerten an, falls sie fehlt.
    pub fn load() -> Config {
        let path = data_dir().join("usbcd.toml");
        let mut original: Option<String> = None;
        let mut cfg = match std::fs::read_to_string(&path) {
            Ok(s) => match toml::from_str::<Config>(&s) {
                Ok(c) => {
                    original = Some(s);
                    c
                }
                Err(e) => {
                    crate::log!("Konfiguration fehlerhaft ({e}) – nutze Standardwerte");
                    Config::default()
                }
            },
            Err(_) => {
                let c = Config::default();
                if let Ok(s) = toml::to_string_pretty(&c) {
                    let _ = std::fs::write(&path, s);
                }
                c
            }
        };
        cfg.migrate();
        // Datei auf den aktuellen Stand bringen (veraltete Einträge entfernen,
        // neue mit Standardwert ergänzen) – nur wenn sie fehlerfrei gelesen wurde
        if let (Some(old), Ok(new)) = (original, toml::to_string_pretty(&cfg)) {
            if old.replace("\r\n", "\n") != new {
                let _ = std::fs::write(&path, new);
            }
        }
        cfg.resolve_tools();
        cfg
    }

    /// Alte, zu breite Standardwerte ersetzen ("Virtual Display" passte auch auf Parsec).
    fn migrate(&mut self) {
        for m in self.display_match.iter_mut() {
            if m == "Virtual Display" {
                *m = "Virtual Display Driver".into();
            }
        }
        self.display_match.retain(|m| m != "IddSample");
        // Lautsprecher heißt jetzt „USBCD Tablet Lautsprecher“ / „USBCD Tablet Speakers“
        // (alte Standardnamen ersetzen, eigene Namen bleiben)
        if matches!(
            self.audio_device_rename.as_str(),
            "Tablet-Lautsprecher" | "Tablet Speakers"
        ) {
            self.audio_device_rename = Config::default().audio_device_rename;
        }
        if !self.audio_device_match.iter().any(|m| m == "USBCD Tablet") {
            self.audio_device_match.insert(0, "USBCD Tablet".into());
        }
        // Der Paketname landet in adb-Befehlen: nur gültige Android-Paketnamen zulassen
        if !valid_package(&self.android_package) {
            crate::log!(
                "android_package {:?} ungültig – nutze Standard",
                self.android_package
            );
            self.android_package = Config::default().android_package;
        }
    }

    /// Sucht adb/ffmpeg an üblichen Orten, wenn nur der Programmname angegeben ist.
    fn resolve_tools(&mut self) {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let here = exe_dir();
        self.adb_exe = self.adb_path.clone();
        self.ffmpeg_exe = self.ffmpeg_path.clone();
        if self.adb_path == "adb" {
            // adb aus Android Studio bevorzugen: zwei verschiedene adb-Versionen
            // würden sich gegenseitig den Server beenden.
            let candidates = [
                PathBuf::from(&local).join(r"Android\Sdk\platform-tools\adb.exe"),
                here.join("platform-tools").join("adb.exe"),
                here.join("adb.exe"),
            ];
            if let Some(p) = candidates.iter().find(|p| p.exists()) {
                self.adb_exe = p.to_string_lossy().into_owned();
            }
        }
        if self.ffmpeg_path == "ffmpeg" {
            let candidates = [
                here.join("ffmpeg.exe"),
                here.join("ffmpeg").join("bin").join("ffmpeg.exe"),
            ];
            if let Some(p) = candidates.iter().find(|p| p.exists()) {
                self.ffmpeg_exe = p.to_string_lossy().into_owned();
            }
        }
    }
}

static CURRENT: std::sync::Mutex<Option<Config>> = std::sync::Mutex::new(None);

/// Aktuell gültige Einstellungen (nach Änderungen über das Menü).
pub fn current() -> Config {
    let mut g = CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if g.is_none() {
        *g = Some(Config::load());
    }
    g.as_ref().cloned().unwrap_or_default()
}

pub fn set_current(c: Config) {
    *CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
}

/// VersionCode der Tablet-App, ab dem `brightness: -1` (Gerätehelligkeit) unterstützt wird.
pub const MIN_DEVICE_BRIGHTNESS_APP_VERSION: u64 = 30;

impl Config {
    /// Wert für das SETTINGS-Feld `brightness`: `-1.0` (Gerätehelligkeit) nur ab App-Version
    /// 30; ältere Apps klemmen `-1.0` auf 5 %, daher dort `1.0` (100 %) senden.
    pub fn brightness_override_for_app(&self, app_version: u64) -> f32 {
        if self.tablet_brightness == 0 {
            if app_version >= MIN_DEVICE_BRIGHTNESS_APP_VERSION {
                -1.0
            } else {
                1.0
            }
        } else {
            self.tablet_brightness.clamp(5, 100) as f32 / 100.0
        }
    }
}

/// Einstellung ändern und dauerhaft in usbcd.toml speichern.
pub fn update(f: impl FnOnce(&mut Config)) {
    let mut c = current();
    f(&mut c);
    if let Ok(s) = toml::to_string_pretty(&c) {
        let _ = std::fs::write(data_dir().join("usbcd.toml"), s);
    }
    set_current(c);
}

/// Android-Paketname: Teile aus Buchstaben/Ziffern/_ , durch Punkte getrennt.
pub fn valid_package(p: &str) -> bool {
    p.len() <= 128
        && p.split('.').count() >= 2
        && p.split('.').all(|part| {
            let mut c = part.chars();
            c.next().is_some_and(|f| f.is_ascii_alphabetic())
                && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn brightness_defaults_and_app_compat() {
        let new: super::Config = toml::from_str("").unwrap();
        assert_eq!(new.tablet_brightness, 100);
        assert_eq!(new.brightness_override_for_app(29), 1.0);
        assert_eq!(new.brightness_override_for_app(30), 1.0);

        let device: super::Config = toml::from_str("tablet_brightness = 0").unwrap();
        assert_eq!(device.brightness_override_for_app(0), 1.0);
        assert_eq!(device.brightness_override_for_app(29), 1.0);
        assert_eq!(device.brightness_override_for_app(30), -1.0);

        for (saved, expected) in [(1, 0.05), (10, 0.10), (25, 0.25), (100, 1.0), (200, 1.0)] {
            let c: super::Config =
                toml::from_str(&format!("tablet_brightness = {saved}")).unwrap();
            assert_eq!(c.tablet_brightness, saved);
            assert_eq!(c.brightness_override_for_app(29), expected);
            assert_eq!(c.brightness_override_for_app(30), expected);
        }
    }

    #[test]
    fn package_names() {
        assert!(super::valid_package("de.samuel.usbcd"));
        assert!(!super::valid_package("de.samuel.usbcd; reboot"));
        assert!(!super::valid_package("usbcd"));
        assert!(!super::valid_package("de..x"));
        assert!(!super::valid_package("de.1x"));
    }

    /// Die Datei bleibt beim Speichern und Laden gleich; Auswahlwerte stehen als Text darin.
    #[test]
    fn file_round_trip() {
        let d = super::Config::default();
        let s = toml::to_string_pretty(&d).unwrap();
        let back: super::Config = toml::from_str(&s).unwrap();
        assert_eq!(toml::to_string_pretty(&back).unwrap(), s);
        for line in [
            "encoder = \"auto\"",
            "codec = \"auto\"",
            "volume_mode = \"auto\"",
            "pen_pressure = \"linear\"",
            "pen_button = \"right_click\"",
            "video_port = 27183",
            "audio_port = 27184",
            "android_package = \"de.samuel.usbcd\"",
        ] {
            assert!(s.lines().any(|l| l == line), "fehlt in usbcd.toml: {line}");
        }
        assert!(!s.contains("test_decoder_fail"));
    }

    /// Ältere oder von Hand bearbeitete Dateien: unbekannte Einträge stören nicht,
    /// fehlende bekommen den Standardwert, gesetzte Werte bleiben erhalten.
    #[test]
    fn old_files_still_load() {
        let old: super::Config = toml::from_str(
            "encoder = \"nvenc\"\ncodec = \"avc\"\npen_pressure = \"soft\"\npen_button = \"eraser\"\n\
             volume_mode = \"manual\"\nunbekannter_eintrag = 1\n\n[devices.R52N123]\nname = \"Tab\"\nuse = true\n",
        )
        .unwrap();
        assert_eq!(old.encoder, crate::video::EncoderSetting::Nvenc);
        assert_eq!(old.codec, crate::video::CodecSetting::Avc);
        assert_eq!(old.pen_pressure, crate::input::PenPressure::Soft);
        assert_eq!(old.pen_button, crate::input::ButtonMode::Eraser);
        assert_eq!(old.volume_mode, crate::audio::VolumeMode::Manual);
        assert_eq!(old.video_port, 27183);
        assert!(old.devices["R52N123"].use_as_display);
        // entfernte Einträge (früher: ddagrab) stören nicht
        let old: super::Config =
            toml::from_str("capture_method = \"ddagrab\"\nddagrab_output_idx = 2\n").unwrap();
        assert_eq!(old.video_port, 27183);
    }

    /// Unbekannte Auswahlwerte gelten als Standard – der Rest der Datei bleibt gültig.
    #[test]
    fn unknown_choices_fall_back() {
        let c: super::Config = toml::from_str(
            "encoder = \"turbo\"\ncodec = \"vp9\"\nvolume_mode = \"laut\"\n\
             pen_pressure = \"mittel\"\npen_button = \"links\"\nmax_fps = 30\n",
        )
        .unwrap();
        assert_eq!(c.encoder, crate::video::EncoderSetting::Auto);
        assert_eq!(c.codec, crate::video::CodecSetting::Auto);
        assert_eq!(c.volume_mode, crate::audio::VolumeMode::Auto);
        assert_eq!(c.pen_pressure, crate::input::PenPressure::Linear);
        assert_eq!(c.pen_button, crate::input::ButtonMode::RightClick);
        assert_eq!(c.max_fps, 30);
    }
}
