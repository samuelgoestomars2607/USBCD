//! Ablauf für ein angestecktes Tablet: App starten → Display-Infos empfangen →
//! virtuellen Monitor mit Tablet-Auflösung/-Bildrate einrichten → Ton umleiten →
//! streamen, bis das Kabel gezogen wird → alles zurückbauen.

use crate::adb::Adb;
use crate::audio::AudioSession;
use crate::auth::{self, AuthError};
use crate::config::Config;
use crate::display;
use crate::i18n::tr;
use crate::ladder::{self, Step};
use crate::nal::Codec;
use crate::proto::{read_frame_max, write_frame, Hello, T_CONFIG, T_HELLO};
use crate::video::{self, CodecSetting, Encoder, StreamEnd, StreamParams};
use anyhow::{bail, Context, Result};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Fehlerarten, an denen `run` erkennt, wie eine Verbindung endete (siehe `Outcome`).
macro_rules! end_reason {
    ($($(#[$m:meta])* $vis:vis $name:ident => $text:literal;)+) => {$(
        $(#[$m])*
        #[derive(Debug)]
        $vis struct $name;
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str($text)
            }
        }
        impl std::error::Error for $name {}
    )+};
}

end_reason! {
    /// Die USBCD-App auf dem Tablet ist nicht geöffnet (z. B. vom Nutzer geschlossen).
    pub AppNotRunning => "USBCD-App ist auf dem Tablet nicht geöffnet";
    /// Verbindung abgerissen (Kabel gezogen, App geschlossen oder kurzer USB-Aussetzer).
    pub Disconnected => "Verbindung zum Tablet getrennt";
    /// Windows zeigt den Tablet-Monitor nicht als eigenen Bildschirm an (z. B. gespiegelt)
    /// und er ließ sich auch nicht gezielt anhängen.
    pub NotExtended => "Tablet-Monitor ist nicht Teil des Desktops (nicht „Erweitern“)";
    /// Kein Decoder des Tablets kann das Bild anzeigen, auch nicht in der kleinsten Stufe.
    pub Unsupported => "Tablet kann das Bild nicht dekodieren";
    /// Im Menü „Tablet ausschalten“ gewählt.
    pub Paused => "Tablet ausgeschaltet";
    /// Die App läuft, kennt aber das Geheimnis dieser USBCD-Sitzung nicht (z. B. von
    /// Hand geöffnet, bevor USBCD lief) → mit Geheimnis neu starten.
    NeedsToken => "App kennt das Sitzungsgeheimnis nicht";
}

pub enum Outcome {
    AppNotRunning,
    Disconnected,
    Paused,
    /// Tablet-Monitor nicht im Desktop (gespiegelt) – Nutzer kann „Erweitern“ wählen
    NotExtended,
    /// keine Übertragungsstufe geht auf diesem Tablet
    Unsupported,
    Failed(anyhow::Error),
}

struct Cleanup<'a> {
    cfg: &'a Config,
    adb: &'a Adb,
    serial: String,
    display_on: bool,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        // Den virtuellen Monitor schaltet die Hauptschleife aus – erst wenn das
        // Tablet wirklich weg ist, nicht bei kurzen USB-Aussetzern (sonst springen Fenster).
        let _ = self.display_on;
        crate::state::set_app_version(0);
        let _ = self.adb.on(
            &self.serial,
            &[
                "forward",
                "--remove",
                &format!("tcp:{}", self.cfg.video_port),
            ],
        );
        let _ = self.adb.on(
            &self.serial,
            &[
                "forward",
                "--remove",
                &format!("tcp:{}", self.cfg.audio_port),
            ],
        );
    }
}

fn connect_hello(cfg: &Config, launched: bool) -> Result<(TcpStream, Hello)> {
    // Nach dem Starten der App bis zu 20 s warten, sonst nur kurz nachsehen
    let deadline = Instant::now() + Duration::from_millis(if launched { 20_000 } else { 2_500 });
    let mut rejected = 0;
    loop {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", cfg.video_port)) {
            let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
            match auth::handshake(&mut s, auth::token()) {
                Ok(()) => {
                    if let Ok((T_HELLO, payload)) = read_frame_max(&mut s, 64 << 10) {
                        let mut hello: Hello =
                            serde_json::from_slice(&payload).context("HELLO ungültig")?;
                        if let Err(e) = hello.validate() {
                            bail!(
                                "{}: {e}",
                                tr(
                                    "Ungültige Display-Daten vom Tablet",
                                    "Invalid display data from the tablet"
                                )
                            );
                        }
                        let _ = s.set_read_timeout(None);
                        let _ = s.set_nodelay(true);
                        return Ok((s, hello));
                    }
                }
                Err(AuthError::NoApp) => {}
                Err(AuthError::Outdated) => bail!(
                    "{}",
                    tr(
                        "Die USBCD-App auf dem Tablet ist veraltet – bitte das Tablet neu anstecken, dann wird sie aktualisiert",
                        "The USBCD app on the tablet is outdated – please reconnect the tablet so it gets updated"
                    )
                ),
                Err(AuthError::Rejected) => {
                    if !launched {
                        return Err(NeedsToken.into());
                    }
                    // direkt nach dem Start kann die App das neue Geheimnis noch nicht haben
                    rejected += 1;
                    if rejected >= 8 {
                        bail!(
                            "{}",
                            tr(
                                "Die USBCD-App auf dem Tablet lehnt die Anmeldung ab. Bitte die App auf dem Tablet schließen und das Tablet neu anstecken.",
                                "The USBCD app on the tablet rejects the sign-in. Please close the app on the tablet and reconnect the tablet."
                            )
                        );
                    }
                }
                Err(AuthError::Impostor) => bail!(
                    "{}",
                    tr(
                        "Sicherheitswarnung: Eine andere App auf dem Tablet gibt sich als USBCD aus. Es wurde nichts übertragen. Bitte unbekannte Apps auf dem Tablet prüfen.",
                        "Security warning: another app on the tablet pretends to be USBCD. Nothing was transmitted. Please check the tablet for unknown apps."
                    )
                ),
            }
        }
        if crate::state::shutdown() {
            return Err(Disconnected.into());
        }
        if Instant::now() > deadline {
            if !launched {
                return Err(AppNotRunning.into());
            }
            bail!(
                "{}",
                tr(
                    "Die USBCD-App auf dem Tablet antwortet nicht – ist das Tablet entsperrt?",
                    "The USBCD app on the tablet does not respond – is the tablet unlocked?"
                )
            );
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Startet die App und übergibt ihr das Geheimnis dieser USBCD-Sitzung.
fn start_app(cfg: &Config, adb: &Adb, serial: &str) -> Result<()> {
    // ".Connect" darf nur die adb-Shell öffnen – nur darüber nimmt die App das Geheimnis an
    let activity = format!("{}/.Connect", cfg.android_package);
    let token = auth::token_hex();
    let out = adb.on(
        serial,
        &[
            "shell",
            "am",
            "start",
            "-n",
            &activity,
            "--es",
            "usbcd_token",
            &token,
        ],
    )?;
    if out.contains("Error") || out.contains("Exception") {
        bail!("App-Start: {}", out.trim());
    }
    Ok(())
}

/// Wählt Codec und Bildrate anhand der Decoder-Fähigkeiten des Tablets.
pub fn choose(cfg: &Config, hello: &Hello, enc: Encoder) -> (Codec, u32) {
    let target = target_fps(cfg, hello);
    let order: Vec<Codec> = match (cfg.codec, enc) {
        (CodecSetting::Hevc, _) => vec![Codec::Hevc],
        (CodecSetting::Avc, _) | (_, Encoder::Software) => vec![Codec::Avc],
        (CodecSetting::Auto, _) => vec![Codec::Hevc, Codec::Avc],
    };
    let caps = |c: Codec| hello.codecs.get(c.name()).cloned().unwrap_or_default();
    // 1. Codec, der die volle Bildrate schafft
    for &c in &order {
        let k = caps(c);
        if k.supported && k.max_fps + 1.0 >= target as f32 {
            return (c, target);
        }
    }
    // 2. sonst der mit der höchsten möglichen Bildrate
    let best = order
        .iter()
        .copied()
        .filter(|&c| caps(c).supported)
        .max_by(|a, b| caps(*a).max_fps.total_cmp(&caps(*b).max_fps));
    match best {
        Some(c) => (c, (caps(c).max_fps.floor() as u32).clamp(24, target)),
        None => (order[0], target),
    }
}

/// Gewünschte Bildrate: die des Tablet-Displays, ggf. durch max_fps begrenzt.
fn target_fps(cfg: &Config, hello: &Hello) -> u32 {
    let mut target = hello.refresh.round().max(24.0) as u32;
    if cfg.max_fps > 0 {
        target = target.min(cfg.max_fps);
    }
    target
}

fn codec_of(name: &str) -> Codec {
    if name == "hevc" {
        Codec::Hevc
    } else {
        Codec::Avc
    }
}

/// Übertragungsstufen für dieses Tablet, beste zuerst (siehe `ladder`). Ältere App ohne
/// Stufenliste: wie bisher genau eine Stufe, den Decoder wählt die App.
pub fn plan(cfg: &Config, hello: &Hello, enc: Encoder) -> Vec<Step> {
    let software = enc == Encoder::Software;
    let lim = ladder::Limits {
        native: (hello.width, hello.height),
        target_fps: target_fps(cfg, hello),
        allow_hevc: cfg.codec != CodecSetting::Avc && !software,
        allow_avc: cfg.codec != CodecSetting::Hevc || software,
        prefer_avc: cfg.codec == CodecSetting::Avc,
    };
    let steps = if hello.modes.is_empty() {
        Vec::new()
    } else {
        ladder::with_safety_net(ladder::build(&hello.modes, &lim), &lim)
    };
    if !steps.is_empty() {
        return steps;
    }
    let (codec, fps) = choose(cfg, hello, enc);
    vec![Step {
        codec: codec.name().into(),
        decoder: String::new(),
        hw: true,
        width: hello.width,
        height: hello.height,
        fps,
    }]
}

/// Übertragungsgröße höchstens so groß wie die Stufe (gleiches Seitenverhältnis).
fn cap_size(size: (u32, u32), cap: (u32, u32)) -> (u32, u32) {
    if size.0 as u64 * size.1 as u64 > cap.0 as u64 * cap.1 as u64 {
        cap
    } else {
        size
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Gescheiterte Stufen für dieses Tablet merken (`step`: ab hier probieren; None: nichts geht).
fn remember_fallback(serial: &str, step: Option<Step>, sig: &str) {
    let fb = ladder::Fallback {
        step,
        sig: sig.to_string(),
        since: unix_now(),
    };
    crate::config::update(|c| {
        if let Some(d) = c.devices.get_mut(serial) {
            d.stream_fallback = Some(fb.clone());
        }
    });
}

fn forget_fallback(serial: &str) {
    crate::config::update(|c| {
        if let Some(d) = c.devices.get_mut(serial) {
            d.stream_fallback = None;
        }
    });
}

/// Dem Tablet sagen, dass es das Bild nicht anzeigen kann (es zeigt dann einen Hinweis).
fn send_unsupported(sock: &mut std::net::TcpStream) {
    let _ = write_frame(sock, T_CONFIG, br#"{"unsupported":true}"#);
}

/// `launch`: App auf dem Tablet starten (nur direkt nach dem Anstecken bzw. auf
/// Wunsch über das Menü) – sonst nur verbinden, falls sie ohnehin geöffnet ist.
pub fn run(cfg: &Config, adb: &Adb, serial: &str, launch: bool) -> Outcome {
    // Meldungen und Schalter einer früheren Verbindung zählen nicht
    LINK.reset();
    let res = run_inner(cfg, adb, serial, launch);
    LINK.reset();
    match res {
        Ok(()) => Outcome::Disconnected,
        Err(e) if e.downcast_ref::<AppNotRunning>().is_some() => Outcome::AppNotRunning,
        Err(e) if e.downcast_ref::<Disconnected>().is_some() => Outcome::Disconnected,
        Err(e) if e.downcast_ref::<Paused>().is_some() => Outcome::Paused,
        Err(e) if e.downcast_ref::<NotExtended>().is_some() => Outcome::NotExtended,
        Err(e) if e.downcast_ref::<Unsupported>().is_some() => Outcome::Unsupported,
        Err(e) => Outcome::Failed(e),
    }
}

fn run_inner(cfg: &Config, adb: &Adb, serial: &str, launch: bool) -> Result<()> {
    if crate::state::paused() {
        return Err(Paused.into());
    }
    let mut cleanup = Cleanup {
        cfg,
        adb,
        serial: serial.to_string(),
        display_on: false,
    };

    let (mut sock, hello) = connect(cfg, adb, serial, launch)?;
    let name = if hello.name.trim().is_empty() {
        hello.model.clone()
    } else {
        hello.name.clone()
    };
    crate::log!(
        "Tablet: {} – {}x{} @ {:.1} Hz, {} dpi, Decoder: {:?}, {} Stufen gemeldet (App {})",
        hello.model,
        hello.width,
        hello.height,
        hello.refresh,
        hello.density_dpi,
        hello.codecs,
        hello.modes.len(),
        hello.app_version
    );
    crate::state::set_app_version(hello.app_version);
    if cfg.tablet_brightness == 0 && hello.app_version < crate::config::MIN_DEVICE_BRIGHTNESS_APP_VERSION {
        crate::log!(
            "Tablet-App ({}) ist zu alt für „Gerätehelligkeit verwenden“ (nötig: {}) – sende 100 %",
            hello.app_version,
            crate::config::MIN_DEVICE_BRIGHTNESS_APP_VERSION
        );
    }
    let (w, h) = (hello.width, hello.height);
    let hz = hello.refresh.round() as u32;

    // --- virtueller Monitor ---
    // Hintergrundbilder merken, bevor sich die Anordnung ändert
    crate::wallpaper::remember();
    // Echte Größe des Displays: Windows wählt danach selbst die empfohlene Skalierung
    let size = crate::edid::size_from_dpi(w, h, hello.xdpi, hello.ydpi);
    match size {
        Some(s) => crate::log!(
            "Display des Tablets: {:.1}″ ({}×{} mm) – Windows wählt die Skalierung danach",
            crate::edid::diagonal_inch(s),
            s.w,
            s.h
        ),
        None if hello.xdpi > 0.0 => crate::log!(
            "Größe des Tablet-Displays unplausibel ({:.0}/{:.0} Pixel pro Zoll) – Windows-Skalierung wie bisher",
            hello.xdpi,
            hello.ydpi
        ),
        None => {}
    }
    // Ohne Hardware-Encoder rechnet der Prozessor jedes Bild: Windows empfiehlt dann die
    // nächstkleinere Auflösung (das Tablet rechnet hoch). Wählbar bleibt alles.
    let pc = crate::pcinfo::read(cfg);
    crate::log!("{}", crate::pcinfo::line(&pc));
    let light = size.is_some() && pc.encoder == Encoder::Software;
    if light {
        let (lw, lh) = crate::vdd::light_mode(w, h, hz);
        crate::log!(
            "Kein Hardware-Encoder – Windows empfiehlt {lw}x{lh} statt {w}x{h} (flüssiger, das Tablet rechnet hoch)"
        );
    }
    // Auflösung des PC-Bildschirms zusätzlich anbieten: beim Duplizieren nimmt Windows
    // dann diese, statt dem PC-Bildschirm das Seitenverhältnis des Tablets aufzuzwingen
    let pc_res = pc_resolution(cfg);
    let changed = match crate::helper::vdd_on(w, h, hz, size, light, pc_res) {
        // älterer Hilfsdienst kennt Größe, Empfehlung bzw. PC-Auflösung noch nicht: ohne sie
        Err(e) if (size.is_some() || pc_res.is_some()) && e.to_string().contains("ungültig") => {
            crate::log!("Hilfsdienst kennt die Zusatzangaben nicht ({e}) – ohne sie weiter");
            crate::helper::vdd_on(w, h, hz, None, false, None)?
        }
        r => r?,
    };
    if changed {
        crate::log!("Virtueller Monitor auf {w}x{h}@{hz} eingestellt, Treiber neu geladen");
    }
    cleanup.display_on = true;

    let (vd, hmon) = attach_monitor(cfg, w, h, hz)?;
    TOPOLOGY_CHANGED.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Some((mw, mh, mhz)) = display::mode_of(&vd.device_name) {
        crate::log!("Windows-Modus des Tablet-Monitors: {mw}x{mh} @ {mhz} Hz");
    }
    if display::mirrored(&vd) {
        mirrored_notice();
    }
    // in der Windows-Auflösung übertragen; ist sie kleiner, rechnet das Tablet hoch
    let (sw, sh) = stream_size(&vd.device_name, w, h, hz);
    if (sw, sh) != (w, h) {
        crate::log!("Übertragung in {sw}x{sh}, das Tablet rechnet auf {w}x{h} hoch");
    }

    // Windows verliert bei neuen Monitoren gern das Hintergrundbild → wiederherstellen
    crate::wallpaper::restore_later();
    // Position merken, wenn der Nutzer den Monitor verschiebt
    let _layout = LayoutWatcher::start(vd.clone());
    // Touch/Stift vom Tablet annehmen, Laufzeit messen
    let _input = InputReader::start(&sock, vd.clone(), (hello.width, hello.height))?;
    // Tablet-Display mit dem PC-Bildschirm aus- und einschalten
    let _power = PowerWatcher::start(adb, serial);
    let _active = ActiveDevice::set(adb, serial);

    // --- Ton ---
    let audio = if cfg.audio_enabled {
        Some(AudioSession::start(cfg))
    } else {
        None
    };

    // --- Video ---
    // Encoder des Grafikchips, der den Tablet-Monitor zeichnet (Laptops mit zwei Chips);
    // unbekannt → wie bisher der Chip des Hauptbildschirms
    let (encoder, fallback_encoder, capture_gpu) = pick_encoder(cfg, &vd);
    // Übertragungsstufen: beste zuerst; scheitert eine auf dem Tablet, kommt die nächste
    let sig = ladder::signature(hello.app_version, &hello.build);
    let steps = plan(cfg, &hello, encoder);
    let remembered = cfg
        .devices
        .get(serial)
        .and_then(|d| d.stream_fallback.clone());
    let Some(idx) = ladder::start_index(&steps, remembered.as_ref(), &sig, unix_now()) else {
        crate::log!("Gemerkt: dieses Tablet kann das Bild nicht dekodieren (Zeile stream_fallback in usbcd.toml löschen = neu probieren)");
        send_unsupported(&mut sock);
        return Err(Unsupported.into());
    };
    if remembered.is_some() && idx == 0 {
        forget_fallback(serial); // neue App-/Android-Version oder lange her: neu lernen
    }
    if steps.len() > 1 {
        crate::log!(
            "Übertragungsstufen: {}",
            steps
                .iter()
                .map(super::ladder::Step::label)
                .collect::<Vec<_>>()
                .join(" → ")
        );
    }
    if idx > 0 {
        crate::log!(
            "Gemerkt: bessere Stufen scheiterten auf diesem Tablet – beginne mit {}",
            steps[idx].label()
        );
    }
    let step = steps[idx].clone();
    let gen: u32 = 1;
    let codec = codec_of(&step.codec);
    let (sw, sh) = {
        let c = cap_size((sw, sh), (step.width, step.height));
        if c != (sw, sh) {
            crate::log!(
                "Übertragung in {}x{} (größte Stufe, die dieses Tablet schafft), Windows bleibt bei {sw}x{sh}",
                c.0,
                c.1
            );
        }
        c
    };
    let fps = stream_fps(cfg, &hello, &step, (sw, sh));
    log_fps(&step, (sw, sh), fps);
    let bitrate = video::bitrate_for(cfg, sw, sh, fps, codec);
    crate::state::set_status(&format!(
        "{}: {name} · {sw}×{sh} · {fps} Hz",
        crate::i18n::tr("Verbunden", "Connected")
    ));
    crate::notify::once(
        "connected",
        crate::i18n::tr("Tablet verbunden", "Tablet connected"),
        &format!(
            "{name} · {sw}×{sh} · {fps} Hz\n{} „{}“.",
            crate::i18n::tr(
                "Ton übers Tablet: Soundeinstellungen →",
                "Sound on the tablet: Sound settings →"
            ),
            cfg.audio_device_rename
        ),
        Duration::from_secs(120),
    );
    crate::log!(
        "Stream: {codec:?} über {encoder:?}, {sw}x{sh} @ {fps} fps, {} Mbit/s",
        bitrate / 1_000_000
    );

    let params = StreamParams {
        hmonitor: hmon,
        width: sw,
        height: sh,
        fps,
        codec,
        encoder,
        bitrate,
        capture_gpu,
        dup_frames: !sparse_allowed(&cfg_serial_prompt(cfg, serial)),
        // erstes Verbinden dieses Tablets: erst den Dekoder prüfen
        probe: cfg.sparse_frames
            && cfg_serial_prompt(cfg, serial).is_none()
            && video::has_dup_frames(),
        native: is_native(&vd.device_name, sw, sh),
        pixel_exact: is_native(&vd.device_name, sw, sh) && (sw, sh) == (w, h),
    };
    LINK.set_sparse(!params.dup_frames);
    LINK.set_probing(params.probe);
    if params.probe {
        crate::log!("Erstes Verbinden: Dekoder des Tablets wird geprüft");
        // ohne Antwort (z. B. ältere App) nach 6 s normal weiter
        let generation = LINK.next_probe();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(6));
            if LINK.is_current_probe(generation) && LINK.probing() {
                crate::log!("Dekoder-Prüfung ohne Ergebnis – gleichmäßiger Bildstrom");
                LINK.set_probing(false);
                crate::state::request_reconnect();
            }
        });
    }
    if !params.dup_frames {
        crate::log!("Bilder nur bei Änderungen (Dekoder des Tablets gibt jedes Bild sofort aus)");
    }
    let ctx = Ctx {
        serial,
        hello: &hello,
        vd: &vd,
        native: (w, h, hz),
        name: &name,
        fallback_encoder,
        sig,
    };
    let mut live = Live {
        params,
        steps,
        idx,
        step,
        gen,
        cur: cfg.clone(),
        restarts: 0,
        audio,
    };
    loop {
        // erstes Verbinden dieses Tablets: Dekoder wird geprüft, danach ggf. umgestellt –
        // das Tablet zeigt so lange den Verbindungsbildschirm (kein sichtbarer Ruckler)
        let check = live.params.probe;
        let conf = serde_json::json!({
            "codec": live.params.codec.name(),
            "width": live.params.width,
            "height": live.params.height,
            "fps": live.params.fps,
            "check": check,
            "decoder": live.step.decoder,
            "gen": live.gen,
            // nur zum Testen: App lässt diese Stufe absichtlich scheitern
            "test_fail": (live.idx as u32) < live.cur.test_decoder_fail,
        })
        .to_string();
        if write_frame(&mut sock, T_CONFIG, conf.as_bytes()).is_err()
            || video::send_settings(&mut sock).is_err()
        {
            return Err(Disconnected.into());
        }
        crate::state::take_reconnect(); // alte Anfragen verwerfen – diese Übertragung ist frisch
        // … außer der Anzeige-Aufbau hat sich geändert (die Anfrage dazu wäre eben verworfen)
        if TOPOLOGY_CHANGED.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Disconnected.into());
        }
        let started = Instant::now();
        match video::stream(&live.cur, &live.params, &mut sock)? {
            StreamEnd::EncoderExited => {
                // „Nur PC-Bildschirm“ (Windows-Taste + P): Tablet-Bild aus, bis Windows den
                // Tablet-Monitor wieder anzeigt – nicht von selbst wieder erweitern
                std::thread::sleep(Duration::from_millis(300));
                if detached_by_windows() {
                    wait_detached(adb, serial, &mut sock)?;
                }
                live.encoder_exited(&ctx, started)?
            }
            StreamEnd::Restart => live.restart(&ctx, &mut sock)?,
        }
    }
}

/// Anschlüsse weiterleiten, App bei Bedarf starten, anmelden und HELLO empfangen.
/// Kennt die App das Sitzungsgeheimnis nicht, wird sie damit neu gestartet.
fn connect(cfg: &Config, adb: &Adb, serial: &str, launch: bool) -> Result<(TcpStream, Hello)> {
    for port in [cfg.video_port, cfg.audio_port] {
        adb.on(
            serial,
            &["forward", &format!("tcp:{port}"), &format!("tcp:{port}")],
        )?;
    }
    if launch {
        start_app(cfg, adb, serial)?;
    }

    Ok(match connect_hello(cfg, launch) {
        Err(e) if e.downcast_ref::<NeedsToken>().is_some() => {
            crate::log!("Tablet-App kennt das Sitzungsgeheimnis nicht – wird damit neu gestartet");
            start_app(cfg, adb, serial)?;
            connect_hello(cfg, true)?
        }
        r => r?,
    })
}

/// Auflösung des Hauptbildschirms (für „Duplizieren“). Gespiegelt ist sie nicht zu
/// sehen – dann die zuletzt gesehene, damit die Liste des Treibers nicht hin und her
/// wechselt (jede Änderung lädt ihn neu).
fn pc_resolution(cfg: &Config) -> Option<(u32, u32)> {
    static LAST: std::sync::Mutex<Option<(u32, u32)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = display::primary_resolution(&cfg.display_match) {
        *last = Some(r);
    }
    *last
}

/// Windows spiegelt den Tablet-Monitor („Duplizieren“): Das ist erlaubt (manche wollen
/// genau das), aber oft ungewollt – einmal darauf hinweisen, mit Knopf zum Erweitern.
fn mirrored_notice() {
    use crate::i18n::tr;
    crate::log!("Windows spiegelt den Tablet-Monitor („Duplizieren“) – das Tablet zeigt dasselbe wie der PC-Bildschirm");
    crate::notify::once_with(
        "mirrored",
        tr(
            "Tablet zeigt eine Kopie des PC-Bildschirms",
            "The tablet shows a copy of the PC screen",
        ),
        tr(
            "Windows spiegelt die Anzeige („Duplizieren“). Für einen eigenen, zweiten Bildschirm: „Bildschirme erweitern“ – wie Windows-Taste + P → Erweitern.",
            "Windows is mirroring the display (“Duplicate”). For a separate second screen: “Extend displays” – like Windows key + P → Extend.",
        ),
        Duration::from_secs(12 * 3600),
        vec![(
            tr("Bildschirme erweitern", "Extend displays").to_string(),
            "extend".to_string(),
        )],
    );
}

/// Virtuellen Monitor finden, an den Desktop anhängen und auf den Modus des Tablets
/// stellen. Liefert ihn mit seinem Monitor-Handle (für die Aufnahme).
fn attach_monitor(cfg: &Config, w: u32, h: u32, hz: u32) -> Result<(display::VirtualDisplay, u64)> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let vd = loop {
        if let Some(d) = display::find_virtual_display(&cfg.display_match) {
            break d;
        }
        if Instant::now() > deadline {
            bail!(
                "{}",
                crate::i18n::tr(
                    "Der virtuelle Monitor erscheint nicht – display_match in usbcd.toml prüfen",
                    "The virtual monitor does not appear – check display_match in usbcd.toml"
                )
            );
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    crate::log!(
        "Virtueller Monitor: {} ({})",
        vd.device_name,
        vd.description
    );
    // Windows erst selbst anhängen lassen – dabei stellt es die gemerkte Anordnung her
    let mut vd = display::wait_attached(&vd, Duration::from_secs(4));
    if !vd.attached {
        // Gespiegelt oder „Nur PC-Bildschirm“ (häufig bei Laptops): nur den Tablet-Monitor
        // als erweiterten Bildschirm anhängen, die übrigen Bildschirme bleiben unverändert
        match display::attach_extended(&vd) {
            Ok(()) => {
                vd = display::wait_attached(&vd, Duration::from_secs(4));
                crate::log!(
                    "Tablet-Monitor war nicht Teil des Desktops – als erweiterter Bildschirm angehängt: {}",
                    vd.attached
                );
            }
            Err(e) => crate::log!("Tablet-Monitor anhängen: {e:#}"),
        }
    }
    // Gespiegelt hängt das Tablet am Ausgang des PC-Bildschirms: dessen Auflösung und Lage
    // nicht anfassen (sonst bekäme der PC-Bildschirm die Auflösung des Tablets)
    if vd.mirrored {
        crate::log!(
            "Tablet-Monitor wird gespiegelt (an {}) – Auflösung und Lage bleiben, wie Windows sie gewählt hat",
            vd.device_name
        );
        // … außer es ist noch die Tablet-Auflösung, die ältere Versionen dort eingestellt
        // haben: dann bekäme der PC-Bildschirm Balken
        if let Some((cw, ch, _)) = display::mode_of(&vd.device_name) {
            if let Some((pw, ph)) = crate::vdd::mirror_fix((cw, ch), w, h, hz, pc_resolution(cfg)) {
                match display::set_resolution(&vd.device_name, pw, ph) {
                    Ok(()) => crate::log!(
                        "Gespiegelt in {cw}x{ch} (Seitenverhältnis des Tablets, PC-Bildschirm mit Balken) – auf die Auflösung des PC-Bildschirms {pw}x{ph} gestellt"
                    ),
                    Err(e) => crate::log!("Auflösung beim Spiegeln anpassen: {e:#}"),
                }
            }
        }
    }
    // Eine in Windows gewählte kleinere Auflösung im Seitenverhältnis des Tablets bleibt
    // (Windows merkt sie sich), sonst die des Tablets
    let (tw, th, thz) = match display::mode_of(&vd.device_name) {
        Some(m) if vd.attached && crate::vdd::offered_modes(w, h, hz).contains(&m) => m,
        _ => (w, h, hz),
    };
    if vd.mirrored {
        // nichts setzen
    } else if let Err(e) = display::set_mode(&vd, tw, th, thz, cfg.display_position) {
        crate::log!(
            "Modus setzen: {e:#} – aktueller Modus: {:?}",
            display::mode_of(&vd.device_name)
        );
    }

    let deadline = Instant::now() + Duration::from_secs(8);
    let hmon = loop {
        if let Some(hm) = display::hmonitor_for(&vd.device_name) {
            break hm;
        }
        if Instant::now() > deadline {
            crate::log!("{} ist nicht Teil des Desktops", vd.device_name);
            return Err(NotExtended.into());
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    Ok((vd, hmon))
}

/// Encoder des Grafikchips, der den Tablet-Monitor zeichnet (Laptops mit zwei Chips);
/// unbekannt → wie bisher der Chip des Hauptbildschirms.
/// Liefert (Encoder, Encoder des Hauptbildschirms, Grafikchip für die Aufnahme).
fn pick_encoder(cfg: &Config, vd: &display::VirtualDisplay) -> (Encoder, Encoder, Option<u32>) {
    let render = display::render_gpu(&vd.device_name);
    let fallback_encoder = Encoder::pick(cfg, display::primary_gpu_vendor());
    let encoder = match render
        .as_ref()
        .map(|g| display::GpuVendor::from_pci(g.vendor_id))
    {
        Some(v) if v != display::GpuVendor::Unknown => Encoder::pick(cfg, v),
        _ => fallback_encoder,
    };
    let capture_gpu = render
        .as_ref()
        .map(|g| encoder.vendor_id().unwrap_or(g.vendor_id));
    if let Some(g) = &render {
        crate::log!(
            "Grafikchip des Tablet-Monitors: {} (0x{:04x}) → Aufnahme und {encoder:?} dort{}",
            g.name,
            g.vendor_id,
            if encoder != fallback_encoder {
                format!(" (statt {fallback_encoder:?} des Hauptbildschirms)")
            } else {
                String::new()
            }
        );
    }
    (encoder, fallback_encoder, capture_gpu)
}

/// Was sich während einer Verbindung nicht ändert.
struct Ctx<'a> {
    serial: &'a str,
    hello: &'a Hello,
    vd: &'a display::VirtualDisplay,
    /// Auflösung und Bildrate des Tablets
    native: (u32, u32, u32),
    /// Anzeigename des Tablets
    name: &'a str,
    /// Encoder des Hauptbildschirms (Rückfall, wenn der Grafikchip des Tablet-Monitors scheitert)
    fallback_encoder: Encoder,
    /// Signatur von App und Android-Version (für gemerkte Übertragungsstufen)
    sig: String,
}

/// Laufende Übertragung: ändert sich bei Neustarts, neuen Einstellungen und neuen Stufen.
struct Live {
    params: StreamParams,
    steps: Vec<Step>,
    idx: usize,
    step: Step,
    /// zählt die gesendeten Stufen (Meldungen der App gehören zu genau einer)
    gen: u32,
    cur: Config,
    restarts: u32,
    audio: Option<AudioSession>,
}

impl Live {
    /// ffmpeg hat sich beendet: neu starten, nach wiederholten Abbrüchen vorsichtiger.
    fn encoder_exited(&mut self, ctx: &Ctx, started: Instant) -> Result<()> {
        if crate::state::windows_ending() {
            // Windows hat ffmpeg beim Herunterfahren beendet – nicht neu starten
            crate::log!("Windows wird beendet – Bildübertragung nicht neu gestartet");
            return Err(Disconnected.into());
        }
        // ffmpeg endet, weil Windows den Anzeige-Aufbau geändert hat (Duplizieren ↔
        // Erweitern): nicht die alte Aufnahme wiederholen, sondern gleich neu verbinden
        if TOPOLOGY_CHANGED.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Disconnected.into());
        }
        std::thread::sleep(Duration::from_millis(300));
        if let Some(why) = topology_change(ctx.vd, &topology()) {
            // Flag setzen, damit der LayoutWatcher es nicht ein zweites Mal meldet
            if !TOPOLOGY_CHANGED.swap(true, std::sync::atomic::Ordering::SeqCst) {
                crate::log!("Anzeige-Aufbau in Windows geändert ({why}) – Tablet wird neu verbunden");
            }
            return Err(Disconnected.into());
        }
        if started.elapsed() > Duration::from_secs(20) {
            self.restarts = 0;
        }
        self.restarts += 1;
        if self.restarts > 5 {
            bail!(
                "{}",
                crate::i18n::tr(
                    "Die Bildübertragung (FFmpeg) bricht ständig ab – encoder = \"software\" in usbcd.toml testen",
                    "The picture transmission (FFmpeg) keeps stopping – try encoder = \"software\" in usbcd.toml"
                )
            );
        }
        crate::log!("ffmpeg beendet – Neustart ({}/5)", self.restarts);
        // Aufnahme auf dem Grafikchip des Tablet-Monitors klappt nicht → zurück zur
        // bisherigen Wahl (Windows-Standard, Encoder des Hauptbildschirms)
        if self.restarts >= 2 && self.params.capture_gpu.is_some() {
            self.params.capture_gpu = None;
            if ctx.fallback_encoder != Encoder::Software {
                self.params.encoder = ctx.fallback_encoder;
            }
            crate::log!(
                "Aufnahme auf dem Grafikchip des Tablet-Monitors ausgeschaltet – weiter mit {:?}",
                self.params.encoder
            );
        }
        // Hardware-Encoder startet immer wieder nicht → Software-Encoder (nur bei
        // encoder = "auto"; kann nur H.264, deshalb Stufen neu bestimmen)
        if self.restarts >= 4
            && self.params.encoder != Encoder::Software
            && self.cur.encoder == crate::video::EncoderSetting::Auto
        {
            self.params.encoder = Encoder::Software;
            self.params.capture_gpu = None;
            self.steps = plan(&self.cur, ctx.hello, Encoder::Software);
            self.idx = 0;
            self.step = self.steps[0].clone();
            self.gen += 1;
            self.params.codec = codec_of(&self.step.codec);
            self.params.fps = self.step.fps;
            self.restarts = 1;
            crate::log!(
                "Hardware-Encoder startet nicht – weiter mit dem Software-Encoder: {}",
                self.step.label()
            );
        }
        // Einmaliger Absturz bei unverändertem Monitor (z. B. Intel „Invalid
        // FrameType“): sofort neu starten. Sonst kurz warten – Windows kann den
        // Monitor gerade neu anlegen (Anordnung geändert, Grafiktreiber neu gestartet).
        let same_monitor = display::hmonitor_for(&ctx.vd.device_name) == Some(self.params.hmonitor);
        std::thread::sleep(Duration::from_millis(
            if self.restarts == 1 && same_monitor {
                50
            } else {
                800
            },
        ));
        // dann gilt ggf. ein neues Monitor-Handle
        if let Some(hm) = display::hmonitor_for(&ctx.vd.device_name) {
            if hm != self.params.hmonitor {
                crate::log!("Tablet-Monitor neu erkannt");
                self.params.hmonitor = hm;
            }
        }
        resize(
            &mut self.params,
            &self.cur,
            &ctx.vd.device_name,
            ctx.native,
            ctx.hello,
            &self.step,
        );
        Ok(())
    }

    /// Tablet meldet eine gescheiterte Stufe oder neue Einstellungen: übernehmen, ohne
    /// Verbindung und Monitor anzufassen.
    fn restart(&mut self, ctx: &Ctx, sock: &mut TcpStream) -> Result<()> {
        let name = ctx.name;
        // Anzeige-Aufbau in Windows geändert: wie nach kurzem Abziehen neu verbinden – dann
        // wird der Monitor neu angehängt, sein Modus gesetzt und das neue Handle genutzt
        if TOPOLOGY_CHANGED.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Err(Disconnected.into());
        }
        // Tablet meldet: diese Stufe geht nicht → nächste
        if let Some(reason) = LINK.take_failure(self.gen) {
            let failed = self.step.label();
            self.idx += 1;
            if self.idx >= self.steps.len() {
                crate::log!("Tablet kann {failed} nicht anzeigen ({reason}) – keine weitere Stufe");
                if self.cur.test_decoder_fail == 0 {
                    remember_fallback(ctx.serial, None, &ctx.sig);
                }
                send_unsupported(sock);
                return Err(Unsupported.into());
            }
            self.step = self.steps[self.idx].clone();
            self.gen += 1;
            self.params.codec = codec_of(&self.step.codec);
            self.params.fps = self.step.fps;
            if self.cur.test_decoder_fail == 0 {
                remember_fallback(ctx.serial, Some(self.step.clone()), &ctx.sig);
            }
            crate::log!(
                "Tablet kann {failed} nicht anzeigen ({reason}) – weiter mit {}",
                self.step.label()
            );
        }
        // neue Einstellungen übernehmen, ohne Verbindung und Monitor anzufassen
        self.cur = crate::config::current();
        if self.params.probe && !LINK.probing() {
            self.params.probe = false; // Prüfung beendet → normale Bildrate
        }
        let dup = !sparse_allowed(&cfg_serial_prompt(&self.cur, ctx.serial));
        if dup != self.params.dup_frames {
            crate::log!(
                "{}",
                if dup {
                    "Wieder gleichmäßiger Bildstrom (Dekoder hält Bilder fest)"
                } else {
                    "Bilder nur bei Änderungen (Dekoder des Tablets gibt jedes Bild sofort aus)"
                }
            );
            self.params.dup_frames = dup;
            LINK.set_sparse(!dup);
        }
        resize(
            &mut self.params,
            &self.cur,
            &ctx.vd.device_name,
            ctx.native,
            ctx.hello,
            &self.step,
        );
        self.params.bitrate = video::bitrate_for(
            &self.cur,
            self.params.width,
            self.params.height,
            self.params.fps,
            self.params.codec,
        );
        crate::state::set_status(&format!(
            "{}: {name} · {}×{} · {} Hz",
            crate::i18n::tr("Verbunden", "Connected"),
            self.params.width,
            self.params.height,
            self.params.fps
        ));
        if self.cur.audio_enabled != self.audio.is_some() {
            self.audio = None; // alte Ton-Übertragung zuerst beenden
            if self.cur.audio_enabled {
                self.audio = Some(AudioSession::start(&self.cur));
            }
        }
        crate::log!(
            "Neue Einstellungen: {} Mbit/s, Ton {}",
            self.params.bitrate / 1_000_000,
            if self.cur.audio_enabled { "an" } else { "aus" }
        );
        Ok(())
    }
}

/// Prüfergebnis des Tablet-Dekoders für dieses Gerät (None = noch nicht geprüft).
fn cfg_serial_prompt(cfg: &Config, serial: &str) -> Option<bool> {
    cfg.devices.get(serial).and_then(|d| d.decoder_prompt)
}

/// „Nur bei Änderungen“ nur, wenn eingeschaltet und der Dekoder nachweislich jedes Bild
/// sofort ausgibt – sonst bliebe das letzte Bild hängen, bis das nächste kommt.
fn sparse_allowed(prompt: &Option<bool>) -> bool {
    crate::config::current().sparse_frames && *prompt == Some(true)
}

/// Zustand der laufenden Verbindung, den mehrere Threads teilen: die Videoschleife, der
/// Eingabe-Thread (Meldungen des Tablets) und der Zeitgeber der Dekoder-Prüfung. Alles an
/// einem Ort statt verstreuter Schalter; zurückgesetzt zu Beginn und am Ende jeder Verbindung,
/// damit nichts aus einer früheren Verbindung nachwirkt.
pub(crate) struct Link {
    /// Läuft gerade die Dekoder-Prüfung (erstes Verbinden eines Tablets)?
    probing: std::sync::atomic::AtomicBool,
    /// Bilder nur bei Änderungen (statt gleichmäßigem Bildstrom)?
    sparse: std::sync::atomic::AtomicBool,
    /// Zählt Prüfungen und Verbindungen: ein Zeitgeber wirkt nur in seiner eigenen
    probe_gen: std::sync::atomic::AtomicU64,
    /// Letzte Meldung „diese Stufe geht nicht“: (Nummer der Einstellung, Grund)
    decoder_fail: std::sync::Mutex<Option<(u32, String)>>,
}

pub(crate) static LINK: Link = Link {
    probing: std::sync::atomic::AtomicBool::new(false),
    sparse: std::sync::atomic::AtomicBool::new(false),
    probe_gen: std::sync::atomic::AtomicU64::new(0),
    decoder_fail: std::sync::Mutex::new(None),
};

impl Link {
    pub fn probing(&self) -> bool {
        self.probing.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn set_probing(&self, on: bool) {
        self.probing.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn sparse(&self) -> bool {
        self.sparse.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn set_sparse(&self, on: bool) {
        self.sparse.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    /// Neue Prüfung beginnen; liefert ihre Nummer für den Zeitgeber.
    fn next_probe(&self) -> u64 {
        self.probe_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }

    fn is_current_probe(&self, n: u64) -> bool {
        self.probe_gen.load(std::sync::atomic::Ordering::SeqCst) == n
    }

    fn report_failure(&self, gen: u32, reason: String) {
        if let Ok(mut g) = self.decoder_fail.lock() {
            *g = Some((gen, reason));
        }
    }

    /// Meldung für die laufende Einstellung abholen (ältere Meldungen verfallen).
    fn take_failure(&self, gen: u32) -> Option<String> {
        let mut g = self.decoder_fail.lock().ok()?;
        match g.take() {
            Some((n, reason)) if n == gen => Some(reason),
            _ => None,
        }
    }

    /// Alles auf Anfang; laufende Zeitgeber verlieren ihre Wirkung.
    fn reset(&self) {
        self.set_probing(false);
        self.set_sparse(false);
        self.next_probe();
        if let Ok(mut g) = self.decoder_fail.lock() {
            *g = None;
        }
    }
}

/// Tablet meldet, ob sein Dekoder jedes Bild sofort ausgibt.
///
/// Entschieden wird einmal, bei der Prüfung beim ersten Verbinden (5 Bilder/s, eindeutig
/// messbar). Danach zählt nur noch „hält Bilder fest“ als Sicherung: hing im Betrieb ein
/// Bild, geht es zurück zum gleichmäßigen Bildstrom – nie von selbst wieder zurück.
fn on_decoder_report(p: &[u8]) {
    let Ok(j) = serde_json::from_slice::<serde_json::Value>(p) else {
        return;
    };
    if let Some(reason) = j.get("failed").and_then(|v| v.as_str()) {
        // diese Stufe geht auf dem Tablet nicht – der Übertragungs-Thread nimmt die nächste
        let gen = j
            .get("gen")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;
        let reason: String = reason
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        LINK.report_failure(gen, reason);
        crate::state::request_reconnect();
        return;
    }
    let Some(prompt) = j.get("prompt").and_then(serde_json::Value::as_bool) else {
        return;
    };
    let Some(serial) = ACTIVE
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(_, s)| s.clone()))
    else {
        return;
    };
    let store = |prompt: bool| {
        crate::config::update(|c| {
            if let Some(d) = c.devices.get_mut(&serial) {
                d.decoder_prompt = Some(prompt);
            }
        });
    };
    if LINK.probing() {
        crate::log!(
            "Dekoder des Tablets geprüft: {}",
            if prompt {
                "gibt jedes Bild sofort aus"
            } else {
                "hält Bilder fest"
            }
        );
        store(prompt);
        LINK.set_probing(false);
        crate::state::request_reconnect(); // Prüfung beenden, passende Übertragungsart
    } else if !prompt && LINK.sparse() {
        crate::log!("Ein Bild hing im Dekoder – zurück zum gleichmäßigen Bildstrom");
        store(false);
        crate::state::request_reconnect();
    }
}

/// Tablet wartet auf ein Schlüsselbild. Bei „nur bei Änderungen“ käme bei stillem Bild
/// keins → Encoder neu starten (beginnt mit einem Schlüsselbild); höchstens 1× je Sekunde.
fn on_key_request() {
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    if !LINK.sparse() {
        return; // gleichmäßiger Bildstrom: Schlüsselbild kommt ohnehin spätestens nach 2 s
    }
    let Ok(mut last) = LAST.lock() else { return };
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
        return;
    }
    *last = Some(Instant::now());
    crate::log!("Tablet braucht ein Schlüsselbild – Encoder neu gestartet");
    crate::state::request_reconnect();
}

/// Übertragungsgröße: die in Windows gewählte Auflösung, wenn sie zu den angebotenen
/// (Seitenverhältnis des Tablets) gehört – das Tablet rechnet sie dann hoch –, sonst die
/// des Tablets (ffmpeg skaliert).
fn stream_size(device: &str, w: u32, h: u32, hz: u32) -> (u32, u32) {
    match display::mode_of(device) {
        Some((mw, mh, _))
            if crate::vdd::offered_modes(w, h, hz)
                .iter()
                .any(|&(ow, oh, _)| (ow, oh) == (mw, mh)) =>
        {
            (mw, mh)
        }
        _ => (w, h),
    }
}

/// Nach einem Auflösungswechsel in Windows: Übertragungsgröße (und automatische
/// Bitrate) anpassen; das Tablet bekommt die neue Größe mit der nächsten CONFIG.
fn resize(
    params: &mut StreamParams,
    cfg: &Config,
    device: &str,
    tablet: (u32, u32, u32),
    hello: &Hello,
    step: &Step,
) {
    let (sw, sh) = cap_size(
        stream_size(device, tablet.0, tablet.1, tablet.2),
        (step.width, step.height),
    );
    params.native = is_native(device, sw, sh);
    params.pixel_exact = params.native && (sw, sh) == (tablet.0, tablet.1);
    // Bildrate passend zur Größe (kleinere Windows-Auflösung → oft mehr Bilder möglich)
    let fps = stream_fps(cfg, hello, step, (sw, sh));
    if (sw, sh) == (params.width, params.height) && fps == params.fps {
        return;
    }
    if (sw, sh) != (params.width, params.height) {
        crate::log!(
            "Auflösung des Tablet-Monitors: {sw}x{sh} (vorher {}x{})",
            params.width,
            params.height
        );
    }
    if fps != params.fps {
        log_fps(step, (sw, sh), fps);
    }
    params.fps = fps;
    params.width = sw;
    params.height = sh;
    params.bitrate = video::bitrate_for(cfg, sw, sh, params.fps, params.codec);
}

/// Bildrate für eine Übertragung in `size` mit der Stufe `step`: was der Decoder bei
/// dieser Größe schafft (höchstens Bildwiederholrate bzw. max_fps), nie weniger als die Stufe.
fn stream_fps(cfg: &Config, hello: &Hello, step: &Step, size: (u32, u32)) -> u32 {
    ladder::fps_for_size(&hello.modes, step, size, target_fps(cfg, hello))
}

/// Log-Zeile, wenn die Bildrate über der der Stufe liegt.
fn log_fps(step: &Step, size: (u32, u32), fps: u32) {
    if fps > step.fps {
        crate::log!(
            "Bildrate bei {}x{}: {fps} statt {} – der Decoder schafft bei dieser Größe mehr",
            size.0,
            size.1,
            step.fps
        );
    }
}

/// Hat der Tablet-Monitor genau die Übertragungsgröße? (dann muss nichts skaliert werden)
fn is_native(device: &str, w: u32, h: u32) -> bool {
    matches!(display::mode_of(device), Some((mw, mh, _)) if (mw, mh) == (w, h))
}

/// Liest, was das Tablet auf der Video-Verbindung zurückschickt: Touch/Stift, PONG,
/// Lautstärketasten und die Bilder der Tablet-Kamera (Webcam).
/// So lange darf das Tablet schweigen, nachdem es auf den ersten PING geantwortet hat
/// (es antwortet sonst jede Sekunde).
const IDLE: Duration = Duration::from_secs(30);

struct InputReader {
    sock: TcpStream,
}

impl InputReader {
    /// `tablet`: Größe des Tablet-Displays (Touch/Stift auf den Bildbereich umrechnen).
    fn start(sock: &TcpStream, vd: display::VirtualDisplay, tablet: (u32, u32)) -> Result<Self> {
        let mut rd = sock.try_clone().context("Video-Verbindung")?;
        let keep = sock.try_clone().context("Video-Verbindung")?;
        crate::camera::session_started();
        std::thread::spawn(move || {
            let mut injector: Option<crate::input::Injector> = None;
            // Wächter wie in der App: Sobald das Tablet auf den ersten PING geantwortet hat,
            // meldet es sich mindestens jede Sekunde. Kommt IDLE lang gar nichts, hängt die
            // Gegenstelle – Verbindung beenden statt ewig zu warten.
            let mut watchdog = false;
            loop {
                // angemeldet: Kamerabilder (Schlüsselbilder) dürfen größer sein
                let (t, p) = match crate::proto::read_frame_max(&mut rd, 2 << 20) {
                    Ok(frame) => frame,
                    Err(e) => {
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                        ) {
                            crate::log!(
                                "Tablet meldet sich seit {} s nicht – Verbindung wird beendet",
                                IDLE.as_secs()
                            );
                        }
                        break;
                    }
                };
                if !watchdog && t == crate::proto::T_PONG {
                    watchdog = true;
                    let _ = rd.set_read_timeout(Some(IDLE));
                }
                match t {
                    crate::proto::T_INPUT => {
                        let c = crate::config::current();
                        if !c.tablet_input {
                            injector = None; // ausgeschaltet: offene Berührungen beenden
                            continue;
                        }
                        if let Some(mut ev) = crate::input::parse(&p) {
                            if let crate::input::Event::Pen(pen) = &mut ev {
                                pen.pressure =
                                    crate::input::pressure_curve(pen.pressure, c.pen_pressure);
                            }
                            let inj = injector
                                .get_or_insert_with(|| crate::input::Injector::new(vd.clone(), tablet));
                            inj.set_button_mode(c.pen_button);
                            inj.handle(ev);
                        }
                    }
                    crate::proto::T_PONG => video::on_pong(&p),
                    crate::proto::T_CAM_STATE => crate::camera::on_tablet_state(&p),
                    crate::proto::T_CAM_DATA => crate::camera::on_tablet_data(&p),
                    crate::proto::T_CAM_LIST => crate::camera::on_tablet_cameras(&p),
                    crate::proto::T_VOLUME_KEY => crate::audio::volume_key(&p),
                    crate::proto::T_DECODER => on_decoder_report(&p),
                    crate::proto::T_KEY_REQUEST => on_key_request(),
                    crate::proto::T_SELFTEST => match crate::proto::self_test_lines(&p) {
                        Some(lines) if !lines.is_empty() => {
                            crate::log!("Tablet-Selbsttest:\n{}", lines.join("\n"));
                        }
                        _ => crate::log!("Tablet-Selbsttest unlesbar ({} Bytes) – ignoriert", p.len()),
                    },
                    _ => {}
                }
            }
            // Verbindung schließen: auch ein hängender Schreibvorgang der Übertragung bricht
            // dann ab, die Sitzung endet und die Tablet-Erkennung verbindet neu
            let _ = rd.shutdown(std::net::Shutdown::Both);
            crate::camera::session_ended();
        });
        Ok(InputReader { sock: keep })
    }
}

impl Drop for InputReader {
    fn drop(&mut self) {
        // Verbindung wirklich schließen: Unter Windows hält sonst die Kopie im Lese-Thread
        // sie offen, und das Tablet wartet ewig auf der alten Verbindung. Both schickt
        // ein FIN – das Tablet schließt, dadurch endet auch der Lese-Thread.
        let _ = self.sock.shutdown(std::net::Shutdown::Both);
    }
}

/// Schaltet das Tablet-Display aus, wenn der PC-Bildschirm ausgeht oder der PC
/// gesperrt wird, und wieder ein, wenn er zurückkommt. Bild und Ton laufen weiter.
/// Gerade verbundenes Tablet (adb-Pfad, Seriennummer) – fürs Herunterfahren.
static ACTIVE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// Seriennummer des gerade verbundenen Tablets (z. B. für die Kamera-Auswahl je Gerät).
pub fn active_serial() -> Option<String> {
    ACTIVE
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(_, s)| s.clone()))
}

struct ActiveDevice;

impl ActiveDevice {
    fn set(adb: &Adb, serial: &str) -> Self {
        if let Ok(mut g) = ACTIVE.lock() {
            *g = Some((adb.path.clone(), serial.to_string()));
        }
        ActiveDevice
    }
}

impl Drop for ActiveDevice {
    fn drop(&mut self) {
        if let Ok(mut g) = ACTIVE.lock() {
            *g = None;
        }
    }
}

static SLEPT_FOR_ENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Windows fragt, ob es herunterfahren / neu starten / abmelden darf (`closing_us`: nur
/// USBCD selbst soll schließen, z. B. für ein Update). Ab jetzt startet USBCD keine
/// Hilfsprogramme mehr, und mit „Tablet mit dem PC-Bildschirm aus- und einschalten“ geht
/// das Tablet-Display gleich aus – jetzt funktioniert Windows noch voll. Das geht direkt über
/// den adb-Dienst, ohne ein neues Programm zu starten. Höchstens 1,5 s.
pub fn system_ending_soon(closing_us: bool) {
    use std::sync::atomic::Ordering;
    if crate::state::windows_ending() {
        return; // Windows fragt manchmal mehrfach
    }
    crate::state::set_windows_ending(true);
    if closing_us {
        return;
    }
    let Some((_, serial)) = ACTIVE.lock().ok().and_then(|g| g.clone()) else {
        return;
    };
    if !crate::config::current().follow_pc_power {
        return;
    }
    match Adb::shell_direct(
        &serial,
        "input keyevent KEYCODE_SLEEP",
        Duration::from_millis(1500),
    ) {
        Ok(_) => {
            SLEPT_FOR_ENDING.store(true, Ordering::SeqCst);
            crate::log!("Windows wird beendet – Tablet-Display aus");
        }
        Err(e) => {
            crate::log!("Windows wird beendet – Tablet-Display ließ sich nicht ausschalten: {e:#}")
        }
    }
}

/// Windows fährt jetzt wirklich herunter: Übertragung beenden (das Tablet zeigt dann den
/// Wartebildschirm, falls es nicht schon aus ist).
pub fn system_ending() {
    crate::state::set_windows_ending(true);
    crate::state::request_end_session();
}

/// Herunterfahren abgebrochen (anderes Programm oder Nutzer): alles läuft weiter, ein
/// ausgeschaltetes Tablet-Display wieder einschalten.
pub fn system_ending_cancelled() {
    use std::sync::atomic::Ordering;
    crate::state::set_windows_ending(false);
    if !SLEPT_FOR_ENDING.swap(false, Ordering::SeqCst) {
        return;
    }
    crate::log!("Herunterfahren abgebrochen – Tablet-Display wieder an");
    if let Some((_, serial)) = ACTIVE.lock().ok().and_then(|g| g.clone()) {
        std::thread::spawn(move || {
            let _ = Adb::shell_direct(
                &serial,
                "input keyevent KEYCODE_WAKEUP",
                Duration::from_secs(2),
            );
        });
    }
}

struct PowerWatcher {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl PowerWatcher {
    fn start(adb: &Adb, serial: &str) -> Self {
        use std::sync::atomic::Ordering;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        let adb = Adb {
            path: adb.path.clone(),
        };
        let serial = serial.to_string();
        std::thread::spawn(move || {
            let mut dark = false;
            while !flag.load(Ordering::Relaxed) && !crate::state::shutdown() {
                let want = crate::state::pc_dark() && crate::config::current().follow_pc_power;
                if want != dark {
                    dark = want;
                    let key = if dark {
                        "KEYCODE_SLEEP"
                    } else {
                        "KEYCODE_WAKEUP"
                    };
                    match adb.on(&serial, &["shell", "input", "keyevent", key]) {
                        Ok(_) => crate::log!(
                            "Tablet-Display {}",
                            if dark {
                                "aus (PC-Bildschirm aus/gesperrt)"
                            } else {
                                "wieder an"
                            }
                        ),
                        Err(e) => crate::log!("Tablet-Display schalten: {e:#}"),
                    }
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            // Verbindung endet, während das Tablet dunkel ist: nicht dunkel lassen
            if dark && !crate::state::shutdown() && !crate::state::paused() {
                let _ = adb.on(&serial, &["shell", "input", "keyevent", "KEYCODE_WAKEUP"]);
            }
        });
        PowerWatcher { stop }
    }
}

impl Drop for PowerWatcher {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Hat Windows den Tablet-Monitor während der Verbindung abgehängt („Nur PC-Bildschirm“)?
/// Er ist dann noch da, aber nicht Teil des Desktops.
fn detached_by_windows() -> bool {
    display::find_virtual_display(&crate::config::current().display_match)
        .is_some_and(|d| !d.attached && !d.mirrored)
}

/// „Nur PC-Bildschirm“: Das Tablet-Display geht aus, die Verbindung bleibt (Ping, damit
/// die App sie hält). Zeigt Windows den Tablet-Monitor wieder an (Erweitern oder
/// Duplizieren), geht das Display an und es wird neu verbunden. Endet immer mit Err.
fn wait_detached(adb: &Adb, serial: &str, sock: &mut TcpStream) -> Result<()> {
    crate::log!(
        "Windows zeigt nur den PC-Bildschirm – Tablet-Bild aus, bis der Tablet-Monitor wieder angezeigt wird (Windows-Taste + P)"
    );
    let key = |k: &str| {
        if let Err(e) = adb.on(serial, &["shell", "input", "keyevent", k]) {
            crate::log!("Tablet-Display schalten: {e:#}");
        }
    };
    key("KEYCODE_SLEEP");
    let mut last_ping = Instant::now();
    let end: anyhow::Error = loop {
        std::thread::sleep(Duration::from_millis(500));
        if crate::state::shutdown() || crate::state::take_end_session() {
            break Disconnected.into();
        }
        if crate::state::paused() {
            // „Tablet ausschalten“: Display bleibt aus
            return Err(Paused.into());
        }
        if last_ping.elapsed() >= Duration::from_secs(1) {
            last_ping = Instant::now();
            if crate::video::send_ping(sock).is_err() {
                break Disconnected.into();
            }
        }
        if !detached_by_windows() {
            crate::log!("Tablet-Monitor wird wieder angezeigt – Tablet wird neu verbunden");
            break Disconnected.into();
        }
    };
    if !crate::state::shutdown() {
        key("KEYCODE_WAKEUP");
    }
    Err(end)
}

/// Wo hängt der Tablet-Monitor jetzt: (Ausgang, gespiegelt); None = gerade nicht zu finden.
fn topology() -> Option<(String, bool)> {
    display::find_virtual_display(&crate::config::current().display_match)
        .map(|d| (d.device_name.to_ascii_uppercase(), d.mirrored))
}

/// Grund, neu zu verbinden, wenn der Tablet-Monitor jetzt woanders hängt als beim Start
/// der Verbindung (Duplizieren ↔ Erweitern). Ist er gar nicht zu finden (Tablet
/// ausgeschaltet, „Nur PC-Bildschirm“), regelt das der übrige Ablauf.
fn topology_change(vd: &display::VirtualDisplay, now: &Option<(String, bool)>) -> Option<&'static str> {
    let (dev, mirrored) = now.as_ref()?;
    if *mirrored && !vd.mirrored {
        Some("jetzt gespiegelt")
    } else if !*mirrored && vd.mirrored {
        Some("nicht mehr gespiegelt")
    } else if !dev.eq_ignore_ascii_case(&vd.device_name) {
        Some("Monitor neu angelegt")
    } else {
        None
    }
}

/// Vom LayoutWatcher gesetzt: Anzeige-Aufbau geändert → Verbindung neu aufbauen
/// (Monitor neu anhängen und Modus setzen wie beim Anstecken).
static TOPOLOGY_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Merkt sich während der Verbindung, wo der Tablet-Monitor in Windows liegt, damit
/// er beim nächsten Anstecken (auch nach einem Neustart) wieder dort erscheint.
/// Bemerkt außerdem einen geänderten Anzeige-Aufbau (siehe `TOPOLOGY_CHANGED`).
struct LayoutWatcher {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl LayoutWatcher {
    fn start(vd: display::VirtualDisplay) -> Self {
        use std::sync::atomic::Ordering;
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            // erst warten, bis Windows und USBCD mit dem Anordnen fertig sind
            let mut last = None;
            let mut size: Option<(u32, u32)> = None;
            // Lage direkt nach dem Verbinden. Liegt das Tablet dann nicht an der gemerkten
            // Stelle (Windows hat sie nicht übernommen und sie passte nicht), ist das eine
            // Notlösung – die soll die Wunsch-Position nicht überschreiben. Gemerkt wird
            // dann erst, wenn der Nutzer das Tablet selbst verschiebt.
            let mut initial = None;
            let mut free = false;
            let mut waited = 0;
            // Ausgang des Tablet-Monitors und „gespiegelt“; ändert sich das gegenüber dem
            // Start der Verbindung (Windows-Taste + P), wird neu verbunden
            let mut topo_last: Option<Option<(String, bool)>> = None;
            while !flag.load(Ordering::Relaxed) && !crate::state::shutdown() {
                std::thread::sleep(Duration::from_millis(500));
                waited += 1;
                if waited < 10 || waited % 4 != 0 {
                    continue;
                }
                // Anzeige-Aufbau geändert (z. B. „Duplizieren“ ↔ „Erweitern“)? Erst
                // übernehmen, wenn zwei Abfragen hintereinander gleich sind
                let topo = topology();
                if topo_last == Some(topo.clone()) {
                    if let Some(why) = topology_change(&vd, &topo) {
                        if !TOPOLOGY_CHANGED.swap(true, Ordering::SeqCst) {
                            crate::log!("Anzeige-Aufbau in Windows geändert ({why}) – Tablet wird neu verbunden");
                            crate::state::request_reconnect();
                        }
                    }
                }
                let mirrored_now = topo.as_ref().is_some_and(|t| t.1) || vd.mirrored;
                topo_last = Some(topo);
                let Some(p) = display::current_placement(&vd) else {
                    last = None;
                    continue;
                };
                // Auflösung in Windows geändert → Übertragung auf die neue Größe umstellen
                if last == Some(p) {
                    let now = (p.width, p.height);
                    if size.is_some_and(|s| s != now) {
                        crate::state::request_reconnect();
                    }
                    size = Some(now);
                }
                if last == Some(p) {
                    let saved = crate::config::current().display_position;
                    match initial {
                        None => {
                            initial = Some(p);
                            free = saved.is_none_or(|s| s == p);
                            if !free {
                                crate::log!(
                                    "Tablet-Monitor liegt nicht an der gemerkten Stelle – die gemerkte bleibt, bis du ihn verschiebst"
                                );
                            }
                        }
                        Some(i) if i != p => free = true,
                        _ => {}
                    }
                }
                // erst übernehmen, wenn zwei Abfragen hintereinander gleich sind; gespiegelt
                // liegt das Tablet auf einem anderen Bildschirm – diese Lage nicht merken
                if free
                    && !mirrored_now
                    && last == Some(p)
                    && crate::config::current().display_position != Some(p)
                {
                    if flag.load(Ordering::Relaxed) {
                        break;
                    }
                    crate::config::update(|c| c.display_position = Some(p));
                    crate::log!(
                        "Position des Tablet-Monitors gemerkt: {},{} ({}x{})",
                        p.x,
                        p.y,
                        p.width,
                        p.height
                    );
                }
                last = Some(p);
            }
        });
        LayoutWatcher { stop }
    }
}

impl Drop for LayoutWatcher {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::CodecCaps;

    fn hello(hevc: f32, avc: f32) -> Hello {
        let mut h = Hello {
            width: 2560,
            height: 1600,
            refresh: 120.0,
            ..Default::default()
        };
        h.codecs.insert(
            "hevc".into(),
            CodecCaps {
                supported: hevc > 0.0,
                max_fps: hevc,
                ..Default::default()
            },
        );
        h.codecs.insert(
            "avc".into(),
            CodecCaps {
                supported: avc > 0.0,
                max_fps: avc,
                ..Default::default()
            },
        );
        h
    }

    /// Zustand der Verbindung: Meldungen gelten nur für die eigene Einstellung,
    /// nach dem Zurücksetzen wirkt nichts aus der alten Verbindung nach.
    #[test]
    fn link_state() {
        use super::LINK;
        LINK.reset();
        LINK.report_failure(1, "alt".into());
        assert_eq!(LINK.take_failure(2), None);
        LINK.report_failure(3, "neu".into());
        assert_eq!(LINK.take_failure(3).as_deref(), Some("neu"));
        assert_eq!(LINK.take_failure(3), None);
        let p = LINK.next_probe();
        LINK.set_probing(true);
        LINK.set_sparse(true);
        LINK.report_failure(4, "x".into());
        assert!(LINK.is_current_probe(p));
        LINK.reset();
        assert!(!LINK.is_current_probe(p) && !LINK.probing() && !LINK.sparse());
        assert_eq!(LINK.take_failure(4), None);
    }

    #[test]
    fn prefers_hevc_at_full_rate() {
        let c = Config::default();
        assert_eq!(
            choose(&c, &hello(120.0, 60.0), Encoder::Nvenc),
            (Codec::Hevc, 120)
        );
        assert_eq!(
            choose(&c, &hello(60.0, 120.0), Encoder::Nvenc),
            (Codec::Avc, 120)
        );
        assert_eq!(
            choose(&c, &hello(90.0, 60.0), Encoder::Nvenc),
            (Codec::Hevc, 90)
        );
        assert_eq!(
            choose(&c, &hello(120.0, 60.0), Encoder::Software),
            (Codec::Avc, 60)
        );
    }
}
