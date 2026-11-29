//! Autostart beim Anmelden – ohne Administratorrechte.
//!
//! Bevorzugt über eine Aufgabe in der Windows-Aufgabenplanung („USBCD Autostart-<SID>“),
//! die direkt bei der Anmeldung startet. Einträge unter
//! HKCU\Software\Microsoft\Windows\CurrentVersion\Run bremst Windows dagegen absichtlich
//! aus (rund 10 s plus Warten auf Leerlauf). Lässt sich die Aufgabe nicht anlegen, bleibt
//! der Run-Eintrag als Rückfall; ein vorhandener Run-Eintrag wird beim Start umgestellt.

use crate::win::wide;
use anyhow::{bail, Context, Result};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::Duration;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Hier merkt sich Windows, ob ein Autostart im Task-Manager deaktiviert wurde.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "USBCD";
/// Namensanfang der Aufgabe; dahinter die SID des Nutzers, damit sich mehrere
/// Windows-Konten auf einem Rechner nicht in die Quere kommen.
const TASK_PREFIX: &str = "USBCD Autostart-";
/// Startargument: USBCD wurde durch den Autostart gestartet (für die Zeit im Log).
pub const LOGON_ARG: &str = "--logon";
/// schtasks antwortet normalerweise in Bruchteilen einer Sekunde.
const LIMIT: Duration = Duration::from_secs(15);

fn exe() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.to_string_lossy().trim_start_matches(r"\\?\").to_string()
}

pub fn command_line() -> String {
    format!("\"{}\" {LOGON_ARG}", exe())
}

// --- öffentliche Schnittstelle ---

/// Ist der Autostart eingerichtet (Aufgabe oder Run-Eintrag) und nicht abgeschaltet?
pub fn enabled() -> bool {
    task_enabled() || run_enabled()
}

pub fn enable() -> Result<()> {
    match create_task() {
        Ok(()) => {
            remove_run();
            crate::log!("Autostart eingerichtet (Aufgabenplanung): {}", command_line());
            Ok(())
        }
        Err(e) if current_task().is_some_and(|x| xml_enabled(&x) && runs_exe(&x, &exe())) => {
            // z. B. beim Update: Windows lässt die Aufgabe nicht erneuern, die vorhandene
            // startet aber schon genau dieses Programm – also behalten
            remove_run();
            crate::log!(
                "Autostart: Aufgabe ließ sich nicht erneuern ({e:#}) – die vorhandene bleibt, sie startet USBCD wie bisher"
            );
            Ok(())
        }
        Err(e) => {
            crate::log!(
                "Autostart über die Aufgabenplanung nicht möglich ({e:#}) – Rückfall auf den Autostart-Eintrag"
            );
            enable_run()
        }
    }
}

pub fn disable() {
    delete_task();
    remove_run();
    crate::log!("Autostart entfernt");
}

/// Beim Programmstart: einen Run-Eintrag (ältere Version oder früherer Rückfall) auf die
/// Aufgabe umstellen. Liefert, ob der Autostart an ist.
pub fn check() -> bool {
    if task_enabled() {
        if run_present() {
            remove_run();
        }
        return true;
    }
    if !run_enabled() {
        return false; // aus – oder im Task-Manager abgeschaltet: so lassen
    }
    match create_task() {
        Ok(()) => {
            remove_run();
            crate::log!("Autostart auf die Aufgabenplanung umgestellt (startet ohne Verzögerung)");
        }
        Err(e) => crate::log!("Autostart bleibt beim Autostart-Eintrag ({e:#})"),
    }
    true
}

/// Deinstallation (mit Administratorrechten): die Autostart-Aufgaben aller Nutzer löschen.
pub fn remove_all_tasks() {
    let Ok((st, out)) = crate::process::output_within(
        crate::process::command(&schtasks()).args(["/Query", "/FO", "CSV", "/NH"]),
        LIMIT,
    ) else {
        crate::log!("Autostart-Aufgaben: Abfrage nicht möglich");
        return;
    };
    if !st.success() {
        crate::log!("Autostart-Aufgaben: Abfrage fehlgeschlagen");
        return;
    }
    for name in task_names(&decode(&out)) {
        let ok = crate::process::output_within(
            crate::process::command(&schtasks()).args(["/Delete", "/TN", &name, "/F"]),
            LIMIT,
        )
        .is_ok_and(|(s, _)| s.success());
        crate::log!(
            "Autostart-Aufgabe {}",
            if ok { "entfernt" } else { "nicht entfernbar" }
        );
    }
}

/// Sekunden seit der Anmeldung (für die Log-Zeile beim Autostart).
pub fn secs_since_logon() -> Option<f64> {
    use windows_sys::Win32::System::RemoteDesktop::{
        WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW,
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
    };
    let mut buf = null_mut();
    let mut len = 0u32;
    let ok = unsafe {
        WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfo,
            &mut buf,
            &mut len,
        )
    } != 0;
    if !ok || buf.is_null() {
        return None;
    }
    let info = if len as usize >= std::mem::size_of::<WTSINFOW>() {
        Some(unsafe { std::ptr::read_unaligned(buf as *const WTSINFOW) })
    } else {
        None
    };
    unsafe { WTSFreeMemory(buf as *mut c_void) };
    let info = info?;
    // Zeiten in 100-ns-Schritten
    let d = info.CurrentTime.checked_sub(info.LogonTime)?;
    (info.LogonTime > 0 && d >= 0).then(|| d as f64 / 1e7)
}

// --- Aufgabenplanung ---

fn schtasks() -> String {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let dir = if n > 0 && n < buf.len() {
        String::from_utf16_lossy(&buf[..n])
    } else {
        r"C:\Windows\System32".into()
    };
    format!(r"{dir}\schtasks.exe")
}

fn task_name() -> Option<String> {
    user_sid().map(|s| format!("{TASK_PREFIX}{s}"))
}

fn task_enabled() -> bool {
    current_task().is_some_and(|x| xml_enabled(&x))
}

/// Beschreibung der vorhandenen Aufgabe dieses Nutzers (XML), falls es eine gibt.
fn current_task() -> Option<String> {
    let name = task_name()?;
    match crate::process::output_within(
        crate::process::command(&schtasks()).args(["/Query", "/TN", &name, "/XML", "ONE"]),
        LIMIT,
    ) {
        Ok((st, out)) if st.success() => Some(decode(&out)),
        _ => None,
    }
}

/// Startet die Aufgabe genau dieses Programm? (Groß-/Kleinschreibung egal wie bei Windows-Pfaden)
fn runs_exe(xml: &str, exe: &str) -> bool {
    let want = format!("<command>{}</command>", esc(exe)).to_lowercase();
    xml.to_lowercase().contains(&want)
}

fn create_task() -> Result<()> {
    let name = task_name().context("Nutzerkennung nicht lesbar")?;
    let sid = name.trim_start_matches(TASK_PREFIX).to_string();
    let exe = exe();
    let dir = std::path::Path::new(&exe)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let xml = task_xml(&sid, &exe, &dir);
    // schtasks liest die Beschreibung aus einer Datei (UTF-16 mit BOM)
    let file: PathBuf = crate::config::data_dir().join("autostart-aufgabe.xml");
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&file, bytes).context("Aufgabenbeschreibung nicht schreibbar")?;
    let r = crate::process::output_within_err(
        crate::process::command(&schtasks()).args([
            "/Create",
            "/TN",
            &name,
            "/XML",
            &file.to_string_lossy(),
            "/F",
        ]),
        LIMIT,
    );
    let _ = std::fs::remove_file(&file);
    let (st, out, err) = r.context("schtasks")?;
    if !st.success() {
        let code = st.code().unwrap_or(-1);
        match message(&err).or_else(|| message(&out)) {
            Some(m) => bail!("schtasks meldet Fehler {code}: {m}"),
            None => bail!("schtasks meldet Fehler {code}"),
        }
    }
    Ok(())
}

fn delete_task() {
    let Some(name) = task_name() else {
        return;
    };
    let _ = crate::process::output_within(
        crate::process::command(&schtasks()).args(["/Delete", "/TN", &name, "/F"]),
        LIMIT,
    );
}

/// Aufgabe: bei Anmeldung genau dieses Nutzers, mit seinen normalen Rechten. Anders als
/// die Vorgaben der Aufgabenplanung auch im Akkubetrieb, ohne Zeitlimit (USBCD läuft
/// dauerhaft) und mit normaler statt niedriger Priorität.
fn task_xml(sid: &str, exe: &str, dir: &str) -> String {
    let (sid, exe, dir) = (esc(sid), esc(exe), esc(dir));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>USBCD</Author>
    <Description>Startet USBCD bei der Anmeldung (Tablet als Zweitmonitor). Ein- und ausschalten im USBCD-Menü.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{sid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{LOGON_ARG}</Arguments>
      <WorkingDirectory>{dir}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Abgeschaltet (z. B. in der Aufgabenplanung) steht irgendwo `<Enabled>false</Enabled>`.
fn xml_enabled(xml: &str) -> bool {
    xml.contains("<Task") && !xml.contains("<Enabled>false</Enabled>")
}

/// schtasks schreibt je nach Fall UTF-16 oder 8-Bit-Text.
fn decode(b: &[u8]) -> String {
    let utf16 = b.starts_with(&[0xFF, 0xFE]) || (b.len() >= 4 && b[1] == 0 && b[3] == 0);
    if utf16 {
        let u: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u).trim_start_matches('\u{feff}').to_string()
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

/// Fehlermeldung von schtasks für die Log-Zeile: erste nicht leere Zeile, höchstens 200 Zeichen.
/// Ohne Byte-Reihenfolge-Marke schreibt schtasks in der OEM-Codepage der Konsole.
fn message(b: &[u8]) -> Option<String> {
    let text = if b.starts_with(&[0xFF, 0xFE]) || std::str::from_utf8(b).is_ok() {
        decode(b)
    } else {
        oem(b)
    };
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(line.chars().take(200).collect())
}

#[cfg(not(windows))]
fn oem(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[cfg(windows)]
fn oem(b: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};
    if b.is_empty() || b.len() > i32::MAX as usize {
        return String::new();
    }
    let mut w = vec![0u16; b.len()];
    let n = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            0,
            b.as_ptr(),
            b.len() as i32,
            w.as_mut_ptr(),
            w.len() as i32,
        )
    };
    if n <= 0 {
        return String::from_utf8_lossy(b).into_owned();
    }
    String::from_utf16_lossy(&w[..n as usize])
}

/// Namen der USBCD-Autostart-Aufgaben aus `schtasks /Query /FO CSV /NH`.
fn task_names(csv: &str) -> Vec<String> {
    let mut v: Vec<String> = csv
        .lines()
        .filter_map(|l| l.strip_prefix("\"\\"))
        .filter_map(|l| l.split('"').next())
        .filter(|n| {
            n.strip_prefix(TASK_PREFIX).is_some_and(|sid| {
                sid.starts_with("S-") && sid.chars().all(|c| c == 'S' || c == '-' || c.is_ascii_digit())
            })
        })
        .map(|n| format!("\\{n}"))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// SID des angemeldeten Nutzers als Text (S-1-5-21-…).
fn user_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut buf = [0u64; 64]; // 512 Byte, ausgerichtet
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            std::mem::size_of_val(&buf) as u32,
            &mut len,
        ) != 0;
        CloseHandle(token);
        if !ok {
            return None;
        }
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = null_mut();
        if ConvertSidToStringSidW(tu.User.Sid, &mut s) == 0 || s.is_null() {
            return None;
        }
        let mut n = 0;
        while *s.add(n) != 0 {
            n += 1;
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
        LocalFree(s as *mut c_void);
        sid.starts_with("S-").then_some(sid)
    }
}

// --- Rückfall: Run-Eintrag ---

fn run_present() -> bool {
    let (key, val) = (wide(RUN), wide(VALUE));
    let mut size = 0u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    r == ERROR_SUCCESS
}

/// Run-Eintrag vorhanden und nicht im Task-Manager abgeschaltet?
fn run_enabled() -> bool {
    if !run_present() {
        return false;
    }
    let (ak, val) = (wide(APPROVED), wide(VALUE));
    let mut data = [0u8; 12];
    let mut len = data.len() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            ak.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr() as *mut c_void,
            &mut len,
        )
    };
    // ungerades erstes Byte = im Task-Manager deaktiviert
    r != ERROR_SUCCESS || len == 0 || data[0] & 1 == 0
}

fn enable_run() -> Result<()> {
    let (key, val) = (wide(RUN), wide(VALUE));
    let cmd = wide(&command_line());
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            val.as_ptr(),
            REG_SZ,
            cmd.as_ptr() as *const c_void,
            (cmd.len() * 2) as u32,
        )
    };
    if r != ERROR_SUCCESS {
        bail!("Autostart-Eintrag nicht anlegbar (Fehler {r})");
    }
    // eine frühere Abschaltung im Task-Manager aufheben
    let ak = wide(APPROVED);
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, ak.as_ptr(), val.as_ptr()) };
    crate::log!("Autostart eingerichtet (Autostart-Eintrag): {}", command_line());
    Ok(())
}

fn remove_run() {
    let (key, val, ak) = (wide(RUN), wide(VALUE), wide(APPROVED));
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), val.as_ptr());
        RegDeleteKeyValueW(HKEY_CURRENT_USER, ak.as_ptr(), val.as_ptr());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_description() {
        let x = task_xml("S-1-5-21-1-2-3-1001", r"C:\Prog & Co\USBCD.exe", r"C:\Prog & Co");
        assert!(x.contains("<UserId>S-1-5-21-1-2-3-1001</UserId>"));
        assert!(x.contains(r"<Command>C:\Prog &amp; Co\USBCD.exe</Command>"));
        assert!(x.contains("<Arguments>--logon</Arguments>"));
        assert!(x.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(x.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(x.contains("<Priority>5</Priority>"));
        assert!(x.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(xml_enabled(&x));
        assert!(!xml_enabled(&x.replace(
            "<Enabled>true</Enabled>\n    <Hidden>",
            "<Enabled>false</Enabled>\n    <Hidden>"
        )));
        assert!(!xml_enabled("FEHLER: Das System kann die Datei nicht finden."));
    }

    #[test]
    fn schtasks_output() {
        let csv = "\"\\USBCD Autostart-S-1-5-21-11-22-1001\",\"N/A\",\"Bereit\"\r\n\
                   \"\\USBCD Autostart-S-1-5-21-11-22-1001\",\"N/A\",\"Bereit\"\r\n\
                   \"\\USBCD\",\"N/A\",\"Bereit\"\r\n\
                   \"\\USBCD Autostart-evil\\x\",\"N/A\",\"Bereit\"\r\n\
                   \"\\Microsoft\\Windows\\Defrag\\ScheduledDefrag\",\"N/A\",\"Bereit\"\r\n";
        assert_eq!(task_names(csv), vec![r"\USBCD Autostart-S-1-5-21-11-22-1001"]);
        let mut u16b = vec![0xFF, 0xFE];
        u16b.extend("<Task>ä</Task>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&u16b), "<Task>ä</Task>");
        assert_eq!(decode(b"<Task/>"), "<Task/>");
    }

    #[test]
    fn error_message_for_log() {
        assert_eq!(
            message(b"\r\nFEHLER: Zugriff verweigert\r\nweitere Zeile\r\n").as_deref(),
            Some("FEHLER: Zugriff verweigert")
        );
        assert_eq!(message(b" \r\n"), None);
        assert_eq!(message(&[b'x'; 300]).map(|m| m.len()), Some(200));
    }

    #[test]
    fn existing_task_runs_this_program() {
        let x = task_xml(
            "S-1-5-21-1-2-3-1001",
            r"C:\Program Files\USBCD\USBCD.exe",
            r"C:\Program Files\USBCD",
        );
        assert!(runs_exe(&x, r"C:\Program Files\USBCD\USBCD.exe"));
        assert!(runs_exe(&x, r"c:\program files\usbcd\usbcd.exe"));
        assert!(!runs_exe(&x, r"D:\USBCD\USBCD.exe"));
        let y = task_xml("S-1", r"C:\A & B\USBCD.exe", r"C:\A & B");
        assert!(runs_exe(&y, r"C:\A & B\USBCD.exe"));
    }
}
