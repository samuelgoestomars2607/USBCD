//! Monitor-Beschreibung (EDID 1.4, 128 Byte) für den virtuellen Tablet-Monitor.
//!
//! Wozu: Windows wählt die empfohlene Anzeigeskalierung aus der physischen Größe, die ein
//! Monitor meldet. Der Monitor-Treiber meldet sonst eine feste, erfundene Größe – Windows
//! hält das Tablet dann für einen normalen Monitor und bleibt bei 100 %. Mit der echten
//! Größe des Tablets rechnet Windows selbst die passende Skalierung aus, wie bei einem
//! echten Monitor; ändert der Nutzer sie, merkt Windows sich das wie gewohnt.
//!
//! Die Auflösungen, die Windows anbietet, kommen weiter aus vdd_settings.xml.

/// Physische Größe des Tablet-Displays in Millimetern (Querformat: Breite ≥ Höhe).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeMm {
    pub w: u32,
    pub h: u32,
}

/// Grenzen für die Größe in mm (eine Seite 50–500 mm ≈ Diagonale ~3–23″).
pub const MIN_MM: u32 = 50;
pub const MAX_MM: u32 = 500;

/// Größe aus Pixeln und der Pixeldichte, die das Tablet meldet. Nur plausible Werte:
/// beide Richtungen fast gleich dicht (quadratische Pixel), 100–700 Pixel pro Zoll,
/// Diagonale 5–20 Zoll. Sonst None – dann bleibt alles wie bisher (100 %).
pub fn size_from_dpi(w: u32, h: u32, xdpi: f32, ydpi: f32) -> Option<SizeMm> {
    if !(xdpi.is_finite() && ydpi.is_finite()) || xdpi <= 0.0 || ydpi <= 0.0 {
        return None;
    }
    if (xdpi - ydpi).abs() / xdpi.max(ydpi) > 0.1 {
        return None;
    }
    let dpi = f64::from(xdpi + ydpi) / 2.0;
    if !(100.0..=700.0).contains(&dpi) {
        return None;
    }
    let (wi, hi) = (f64::from(w) / dpi, f64::from(h) / dpi);
    let diag = (wi * wi + hi * hi).sqrt();
    if !(5.0..=20.0).contains(&diag) {
        return None;
    }
    let s = SizeMm {
        w: (wi * 25.4).round() as u32,
        h: (hi * 25.4).round() as u32,
    };
    size_ok(s).then_some(s)
}

pub fn size_ok(s: SizeMm) -> bool {
    (MIN_MM..=MAX_MM).contains(&s.w) && (MIN_MM..=MAX_MM).contains(&s.h)
}

/// Diagonale in Zoll (fürs Log).
pub fn diagonal_inch(s: SizeMm) -> f64 {
    (f64::from(s.w).powi(2) + f64::from(s.h).powi(2)).sqrt() / 25.4
}

/// Hersteller-Kürzel aus drei Großbuchstaben (EDID: 5 Bit je Buchstabe).
fn maker(id: &[u8; 3]) -> [u8; 2] {
    let v = id
        .iter()
        .fold(0u16, |a, c| (a << 5) | u16::from(c - b'A' + 1));
    v.to_be_bytes()
}

/// Detaillierte Zeitangabe (18 Byte) für w×h@hz mit verkürzten Austastlücken (wie CVT-RB).
/// None, wenn sie sich nicht darstellen lässt (Seiten > 4095 oder Pixeltakt > 655 MHz).
fn timing(w: u32, h: u32, hz: u32, size: SizeMm) -> Option<[u8; 18]> {
    if w > 4095 || h > 4095 {
        return None;
    }
    let hblank = 160u32;
    // senkrechte Lücke mindestens 460 µs, mindestens 10 Zeilen (Vorlauf 3 + Sync 6 + 1)
    let line_us = 1e6 / (f64::from(hz) * f64::from(h));
    let vblank = ((460.0 / line_us).ceil() as u32).max(10);
    let clock = u64::from(w + hblank) * u64::from(h + vblank) * u64::from(hz) / 10_000;
    if clock == 0 || clock > 65_535 || vblank > 4095 {
        return None;
    }
    let (hfp, hsw, vfp, vsw) = (48u32, 32u32, 3u32, 6u32);
    let mut d = [0u8; 18];
    d[0..2].copy_from_slice(&(clock as u16).to_le_bytes());
    d[2] = (w & 0xFF) as u8;
    d[3] = (hblank & 0xFF) as u8;
    d[4] = (((w >> 8) as u8) << 4) | (hblank >> 8) as u8;
    d[5] = (h & 0xFF) as u8;
    d[6] = (vblank & 0xFF) as u8;
    d[7] = (((h >> 8) as u8) << 4) | (vblank >> 8) as u8;
    d[8] = (hfp & 0xFF) as u8;
    d[9] = (hsw & 0xFF) as u8;
    d[10] = (((vfp & 0xF) << 4) | (vsw & 0xF)) as u8;
    d[11] = 0; // obere Bits der Porch-/Sync-Werte (alle klein)
    d[12] = (size.w & 0xFF) as u8;
    d[13] = (size.h & 0xFF) as u8;
    d[14] = (((size.w >> 8) as u8) << 4) | (size.h >> 8) as u8;
    d[15] = 0;
    d[16] = 0;
    d[17] = 0x1E; // digital getrennt, H+ V+
    Some(d)
}

/// Textbeschreibung (Name, Typ 0xFC) – höchstens 13 Zeichen.
fn text(tag: u8, s: &str) -> [u8; 18] {
    let mut d = [0u8; 18];
    d[3] = tag;
    let mut t = [b' '; 13];
    let b = s.as_bytes();
    let n = b.len().min(13);
    t[..n].copy_from_slice(&b[..n]);
    if n < 13 {
        t[n] = b'\n';
    }
    d[5..].copy_from_slice(&t);
    d
}

/// EDID für das Tablet: Name „USBCD Tablet“, echte Größe, native Auflösung als bevorzugte.
/// Die Seriennummer leitet sich aus Auflösung und Größe ab: verschiedene Tablets sind für
/// Windows verschiedene Monitore (eigene Skalierung je Tablet), dasselbe Tablet bleibt gleich.
/// `pref`: Auflösung, die Windows als „empfohlen“ zeigt – normalerweise die native (w, h).
/// Die Kennung (Seriennummer) hängt nur von Tablet und Größe ab, nicht von `pref`.
/// Bewusst ohne Bildrate: Windows erkennt einen Monitor an seiner Beschreibung wieder.
/// Hinge sie von der Bildrate ab, wäre das Tablet nach einem Wechsel (z. B. 60 → 120 Hz
/// auf dem Tablet) für Windows ein neuer Monitor – mit Standard-Anordnung statt der
/// gemerkten. Die Bildraten selbst bietet der Treiber ohnehin über seine Modusliste an.
pub fn build(w: u32, h: u32, size: SizeMm, pref: (u32, u32)) -> [u8; 128] {
    let mut e = [0u8; 128];
    e[0..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
    e[8..10].copy_from_slice(&maker(b"MTT"));
    e[10..12].copy_from_slice(&0x0CD1u16.to_le_bytes());
    let serial = [w, h, size.w, size.h]
        .iter()
        .fold(0x811C_9DC5u32, |a, v| (a ^ v).wrapping_mul(0x0100_0193));
    e[12..16].copy_from_slice(&serial.to_le_bytes());
    e[16] = 0; // Woche unbekannt
    e[17] = 36; // 2026
    e[18] = 1; // EDID 1.4
    e[19] = 4;
    e[20] = 0xA5; // digital, 8 Bit je Farbe, DisplayPort
    e[21] = ((size.w + 5) / 10).clamp(1, 255) as u8; // cm
    e[22] = ((size.h + 5) / 10).clamp(1, 255) as u8;
    e[23] = 120; // Gamma 2,2
    e[24] = 0x04; // sRGB (Bit 1 kommt dazu, wenn es eine bevorzugte Zeitangabe gibt)
    e[25..35].copy_from_slice(&[0xEE, 0x91, 0xA3, 0x54, 0x4C, 0x99, 0x26, 0x0F, 0x50, 0x54]);
    // keine festen Standard-Modi
    for i in (38..54).step_by(2) {
        e[i] = 1;
        e[i + 1] = 1;
    }
    let (pw, ph) = pref;
    let preferred = timing(pw, ph, 60, size).or_else(|| timing(pw, ph, 30, size));
    let mut slot = 54;
    if let Some(t) = preferred {
        e[slot..slot + 18].copy_from_slice(&t);
        slot += 18;
        e[24] |= 0x02; // bevorzugte Zeitangabe = empfohlene Auflösung
    }
    e[slot..slot + 18].copy_from_slice(&text(0xFC, "USBCD Tablet"));
    slot += 18;
    // Grenzen: 24–240 Hz, 1–255 kHz, Pixeltakt bis 2550 MHz
    let mut r = [0u8; 18];
    r[3] = 0xFD;
    r[5..11].copy_from_slice(&[24, 240, 1, 255, 255, 0x01]);
    r[11] = b'\n';
    r[12..].fill(b' ');
    e[slot..slot + 18].copy_from_slice(&r);
    slot += 18;
    while slot < 126 {
        let mut d = [0u8; 18];
        d[3] = 0x10; // leer
        e[slot..slot + 18].copy_from_slice(&d);
        slot += 18;
    }
    e[126] = 0; // keine Erweiterungen
    let sum = e[..127].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    e[127] = 0u8.wrapping_sub(sum);
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Galaxy Tab S6 Lite: 10,4″, 2000×1200, ~224 ppi
    const S6: SizeMm = SizeMm { w: 227, h: 136 };

    #[test]
    fn size_from_tablet_values() {
        let s = size_from_dpi(2000, 1200, 224.0, 224.0).unwrap();
        assert_eq!(s, S6);
        assert!((diagonal_inch(s) - 10.4).abs() < 0.1);
        // leicht verschiedene Richtungen: Mittelwert
        assert!(size_from_dpi(2560, 1600, 274.0, 276.0).is_some());
        // unplausibel: Pixel nicht quadratisch, Unsinn, zu klein, zu groß
        assert_eq!(size_from_dpi(2000, 1200, 160.0, 320.0), None);
        assert_eq!(size_from_dpi(2000, 1200, f32::NAN, 224.0), None);
        assert_eq!(size_from_dpi(2000, 1200, 0.0, 0.0), None);
        assert_eq!(size_from_dpi(1280, 800, 600.0, 600.0), None); // 2,5″
        assert_eq!(size_from_dpi(3840, 2160, 100.0, 100.0), None); // 44″
    }

    #[test]
    fn valid_edid() {
        let e = build(2000, 1200, S6, (2000, 1200));
        assert_eq!(&e[..8], &[0, 255, 255, 255, 255, 255, 255, 0]);
        assert_eq!(e.iter().fold(0u8, |a, b| a.wrapping_add(*b)), 0, "Prüfsumme");
        assert_eq!((e[21], e[22]), (23, 14)); // cm
        // bevorzugte Zeitangabe: 2000×1200, Bildgröße 227×136 mm
        let d = &e[54..72];
        assert_eq!(u32::from(d[2]) | (u32::from(d[4] >> 4) << 8), 2000);
        assert_eq!(u32::from(d[5]) | (u32::from(d[7] >> 4) << 8), 1200);
        assert_eq!(u32::from(d[12]) | (u32::from(d[14] >> 4) << 8), 227);
        assert_eq!(u32::from(d[13]) | (u32::from(d[14] & 0xF) << 8), 136);
        // Bildrate aus Pixeltakt und Gesamtgröße ≈ 60 Hz
        let clock = f64::from(u16::from_le_bytes([d[0], d[1]])) * 10_000.0;
        let ht = 2000.0 + f64::from(d[3]) + f64::from(d[4] & 0xF) * 256.0;
        let vt = 1200.0 + f64::from(d[6]) + f64::from(d[7] & 0xF) * 256.0;
        assert!((clock / (ht * vt) - 60.0).abs() < 0.5);
        // Name steht drin
        assert!(e.windows(12).any(|w| w == b"USBCD Tablet"));
        // Hersteller MTT wie der Treiber selbst
        assert_eq!(&e[8..10], &[0x36, 0x94]);
    }

    #[test]
    fn same_tablet_same_identity() {
        assert_eq!(build(2000, 1200, S6, (2000, 1200)), build(2000, 1200, S6, (2000, 1200)));
        let other = build(2560, 1600, SizeMm { w: 276, h: 172 }, (2560, 1600));
        assert_ne!(&other[12..16], &build(2000, 1200, S6, (2000, 1200))[12..16]);
    }

    #[test]
    fn lighter_recommendation() {
        // ohne Hardware-Encoder: 1600×960 empfohlen, gleiche Kennung wie sonst
        let native = build(2000, 1200, S6, (2000, 1200));
        let e = build(2000, 1200, S6, (1600, 960));
        let d = &e[54..72];
        assert_eq!(u32::from(d[2]) | (u32::from(d[4] >> 4) << 8), 1600);
        assert_eq!(u32::from(d[5]) | (u32::from(d[7] >> 4) << 8), 960);
        assert_eq!(&e[8..18], &native[8..18]);
        assert_eq!(e.iter().fold(0u8, |a, b| a.wrapping_add(*b)), 0);
    }

    #[test]
    fn preferred_timing_always_60hz() {
        // unabhängig von der Bildrate des Tablets: immer dieselbe Beschreibung mit 60 Hz
        let d = &build(2560, 1600, SizeMm { w: 236, h: 148 }, (2560, 1600))[54..72];
        let clock = f64::from(u16::from_le_bytes([d[0], d[1]])) * 10_000.0;
        let h = u32::from(d[2]) | (u32::from(d[4] >> 4) << 8);
        let hb = u32::from(d[3]) | (u32::from(d[4] & 0x0F) << 8);
        let v = u32::from(d[5]) | (u32::from(d[7] >> 4) << 8);
        let vb = u32::from(d[6]) | (u32::from(d[7] & 0x0F) << 8);
        let hz = clock / f64::from((h + hb) * (v + vb));
        assert!((hz - 60.0).abs() < 0.5, "{hz}");
    }

    #[test]
    fn large_or_fast_modes_still_valid() {
        // große Auflösungen: gültige Beschreibung (notfalls mit 30 Hz)
        for (w, h) in [(2960, 1848), (3840, 2400), (4096, 2560), (7680, 4320)] {
            let e = build(w, h, SizeMm { w: 300, h: 190 }, (w, h));
            assert_eq!(e.iter().fold(0u8, |a, b| a.wrapping_add(*b)), 0);
            assert!(e.windows(12).any(|x| x == b"USBCD Tablet"));
        }
    }
}
