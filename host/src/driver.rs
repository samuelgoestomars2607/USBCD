//! Treiber-Installation für das Setup (wie `devcon install`): legt bei Bedarf ein
//! Root-Gerät mit der Hardware-ID an und installiert den Treiber aus der INF.
//!
//!   USBCD.exe --install-driver <pfad\zur.inf> <Hardware-ID>
//!   USBCD.exe --remove-device <Hardware-ID>
//!
//! Der Monitor-Treiber ist nicht von Microsoft, sondern von der SignPath Foundation
//! signiert. Ohne Vorkehrung fragt Windows deshalb „Möchten Sie diese Gerätesoftware
//! installieren?“ – das blockiert stille Installationen (winget). Der Herausgeber wird
//! deshalb nur für die Dauer der Installation als vertrauenswürdig eingetragen.

use crate::win::from_wide;
use crate::win::wide;
use anyhow::{bail, Result};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiCallClassInstaller, SetupDiCreateDeviceInfoList, SetupDiCreateDeviceInfoW,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceRegistryPropertyW, SetupDiGetINFClassW, SetupDiSetDeviceRegistryPropertyW,
    UpdateDriverForPlugAndPlayDevicesW, DICD_GENERATE_ID, DIF_REGISTERDEVICE, DIF_REMOVE,
    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, INSTALLFLAG_FORCE, SPDRP_HARDWAREID,
    SP_DEVINFO_DATA,
};

const MAX_CLASS_NAME_LEN: usize = 32;

unsafe fn hardware_ids(devs: HDEVINFO, info: &mut SP_DEVINFO_DATA) -> Vec<String> {
    let mut buf = vec![0u16; 2048];
    let mut ty = 0u32;
    let mut needed = 0u32;
    if SetupDiGetDeviceRegistryPropertyW(
        devs,
        info,
        SPDRP_HARDWAREID,
        &mut ty,
        buf.as_mut_ptr() as *mut u8,
        (buf.len() * 2) as u32,
        &mut needed,
    ) == 0
    {
        return Vec::new();
    }
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// Ruft `f` für jedes vorhandene Gerät mit passender Hardware-ID auf.
pub(crate) fn for_each_device(
    hwid: &str,
    mut f: impl FnMut(HDEVINFO, &mut SP_DEVINFO_DATA),
) -> usize {
    let mut n = 0;
    unsafe {
        let devs =
            SetupDiGetClassDevsW(null(), null(), null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT);
        if devs == INVALID_HANDLE_VALUE as HDEVINFO {
            return 0;
        }
        let mut i = 0;
        loop {
            let mut info: SP_DEVINFO_DATA = zeroed();
            info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(devs, i, &mut info) == 0 {
                break;
            }
            i += 1;
            if hardware_ids(devs, &mut info)
                .iter()
                .any(|h| h.eq_ignore_ascii_case(hwid))
            {
                n += 1;
                f(devs, &mut info);
            }
        }
        SetupDiDestroyDeviceInfoList(devs);
    }
    n
}

const INVALID_HANDLE_VALUE: isize = -1;

pub fn device_exists(hwid: &str) -> bool {
    for_each_device(hwid, |_, _| {}) > 0
}

/// Nur diese Hardware-IDs darf USBCD installieren/entfernen – so kann
/// nie versehentlich ein fremder Treiber (z. B. Parsec) betroffen sein.
const ALLOWED: &[&str] = &[crate::vdd::HWID];

fn allowed(hwid: &str) -> bool {
    ALLOWED.iter().any(|a| a.eq_ignore_ascii_case(hwid))
}

/// Herausgeber, denen das Setup für die Treiberinstallation vorübergehend vertraut.
const KNOWN_PUBLISHERS: &[&str] = &["SignPath Foundation"];

/// Vorübergehender Eintrag in „Vertrauenswürdige Herausgeber“ (Computer); wird beim
/// Verlassen wieder entfernt.
struct TempTrust {
    store: windows_sys::Win32::Security::Cryptography::HCERTSTORE,
    added: *const windows_sys::Win32::Security::Cryptography::CERT_CONTEXT,
    name: String,
}

impl Drop for TempTrust {
    fn drop(&mut self) {
        use windows_sys::Win32::Security::Cryptography::{
            CertCloseStore, CertDeleteCertificateFromStore,
        };
        unsafe {
            if CertDeleteCertificateFromStore(self.added) != 0 {
                crate::log!(
                    "Treiber: „{}“ wieder aus den vertrauenswürdigen Herausgebern entfernt",
                    self.name
                );
            } else {
                crate::log!(
                    "Treiber: „{}“ konnte nicht wieder entfernt werden ({})",
                    self.name,
                    std::io::Error::last_os_error()
                );
            }
            CertCloseStore(self.store, 0);
        }
    }
}

/// Signaturkatalog (.cat) neben der INF – genau einer.
fn catalog_of(inf: &str) -> Option<std::path::PathBuf> {
    let dir = std::path::Path::new(inf).parent()?;
    let cats: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cat")))
        .collect();
    (cats.len() == 1).then(|| cats[0].clone())
}

/// Ist die Signatur der Datei gültig (Kette bis zu einer vertrauenswürdigen Stelle)?
fn signature_valid(path: &std::path::Path) -> Result<(), i32> {
    use windows_sys::Win32::Security::WinTrust::{
        WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
        WINTRUST_FILE_INFO, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
        WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    let p = wide(&path.to_string_lossy());
    unsafe {
        let mut file: WINTRUST_FILE_INFO = zeroed();
        file.cbStruct = size_of::<WINTRUST_FILE_INFO>() as u32;
        file.pcwszFilePath = p.as_ptr();
        let mut data: WINTRUST_DATA = zeroed();
        data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous = WINTRUST_DATA_0 { pFile: &mut file };
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let r = WinVerifyTrust(
            -1isize as _,
            &mut action,
            &mut data as *mut _ as *mut std::ffi::c_void,
        );
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            -1isize as _,
            &mut action,
            &mut data as *mut _ as *mut std::ffi::c_void,
        );
        if r == 0 {
            Ok(())
        } else {
            Err(r)
        }
    }
}

/// Herausgeber des Treiberkatalogs vorübergehend vertrauen – nur bei gültiger Signatur
/// eines bekannten Herausgebers und nur, wenn er nicht ohnehin schon eingetragen ist.
fn trust_publisher_for(inf: &str) -> Option<TempTrust> {
    use windows_sys::Win32::Security::Cryptography::{
        CertAddCertificateContextToStore, CertCloseStore, CertFindCertificateInStore,
        CertFreeCertificateContext, CertGetNameStringW, CertOpenStore, CryptMsgClose,
        CryptMsgGetParam, CryptQueryObject, CERT_CONTEXT, CERT_FIND_EXISTING,
        CERT_FIND_SUBJECT_CERT, CERT_NAME_SIMPLE_DISPLAY_TYPE,
        CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED, CERT_QUERY_FORMAT_FLAG_ALL, CERT_QUERY_OBJECT_FILE,
        CERT_STORE_ADD_NEW, CERT_STORE_PROV_SYSTEM_W, CERT_SYSTEM_STORE_LOCAL_MACHINE,
        CMSG_SIGNER_CERT_INFO_PARAM, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };
    let Some(cat) = catalog_of(inf) else {
        crate::log!("Treiber: kein eindeutiger Signaturkatalog neben {inf}");
        return None;
    };
    if let Err(e) = signature_valid(&cat) {
        crate::log!(
            "Treiber: Signatur des Katalogs nicht bestätigt (0x{:08X}) – Windows fragt ggf. nach",
            e as u32
        );
        return None;
    }
    let enc = X509_ASN_ENCODING | PKCS_7_ASN_ENCODING;
    unsafe {
        let path = wide(&cat.to_string_lossy());
        let (mut menc, mut ctype, mut fmt) = (0u32, 0u32, 0u32);
        let mut cstore = null_mut();
        let mut msg = null_mut();
        if CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            path.as_ptr() as *const std::ffi::c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED,
            CERT_QUERY_FORMAT_FLAG_ALL,
            0,
            &mut menc,
            &mut ctype,
            &mut fmt,
            &mut cstore,
            &mut msg,
            null_mut(),
        ) == 0
        {
            crate::log!("Treiber: Signaturkatalog nicht lesbar");
            return None;
        }
        // Unterzeichner-Zertifikat aus dem Katalog
        let mut len = 0u32;
        CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, null_mut(), &mut len);
        let mut info = vec![0u64; (len as usize).div_ceil(8).max(1)];
        let signer: *mut CERT_CONTEXT = if len > 0
            && CryptMsgGetParam(
                msg,
                CMSG_SIGNER_CERT_INFO_PARAM,
                0,
                info.as_mut_ptr() as *mut std::ffi::c_void,
                &mut len,
            ) != 0
        {
            CertFindCertificateInStore(
                cstore,
                enc,
                0,
                CERT_FIND_SUBJECT_CERT,
                info.as_ptr() as *const std::ffi::c_void,
                null(),
            )
        } else {
            null_mut()
        };
        CryptMsgClose(msg);
        CertCloseStore(cstore, 0);
        if signer.is_null() {
            crate::log!("Treiber: Unterzeichner des Katalogs nicht gefunden");
            return None;
        }
        let mut nbuf = [0u16; 256];
        CertGetNameStringW(
            signer,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            null(),
            nbuf.as_mut_ptr(),
            nbuf.len() as u32,
        );
        let name = from_wide(&nbuf);
        if !KNOWN_PUBLISHERS.contains(&name.as_str()) {
            crate::log!("Treiber: Herausgeber „{name}“ ist unbekannt – Windows fragt ggf. nach");
            CertFreeCertificateContext(signer);
            return None;
        }
        let store_name = wide("TrustedPublisher");
        let store = CertOpenStore(
            CERT_STORE_PROV_SYSTEM_W,
            0,
            0,
            CERT_SYSTEM_STORE_LOCAL_MACHINE,
            store_name.as_ptr() as *const std::ffi::c_void,
        );
        if store.is_null() {
            crate::log!(
                "Treiber: Zertifikatspeicher nicht zu öffnen ({})",
                std::io::Error::last_os_error()
            );
            CertFreeCertificateContext(signer);
            return None;
        }
        let existing = CertFindCertificateInStore(
            store,
            enc,
            0,
            CERT_FIND_EXISTING,
            signer as *const std::ffi::c_void,
            null(),
        );
        if !existing.is_null() {
            // vom Nutzer (oder früher) schon eingetragen: so lassen
            CertFreeCertificateContext(existing);
            CertFreeCertificateContext(signer);
            CertCloseStore(store, 0);
            crate::log!("Treiber: „{name}“ ist bereits vertrauenswürdiger Herausgeber");
            return None;
        }
        let mut added: *mut CERT_CONTEXT = null_mut();
        let ok =
            CertAddCertificateContextToStore(store, signer, CERT_STORE_ADD_NEW, &mut added) != 0;
        CertFreeCertificateContext(signer);
        if !ok || added.is_null() {
            crate::log!(
                "Treiber: „{name}“ nicht eintragbar ({})",
                std::io::Error::last_os_error()
            );
            CertCloseStore(store, 0);
            return None;
        }
        crate::log!(
            "Treiber: „{name}“ für die Installation vorübergehend als vertrauenswürdig eingetragen"
        );
        Some(TempTrust { store, added, name })
    }
}

pub fn install(inf: &str, hwid: &str) -> Result<bool> {
    if !allowed(hwid) {
        bail!("Hardware-ID {hwid} ist nicht freigegeben");
    }
    let inf_path = std::fs::canonicalize(inf)
        .map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string())
        .unwrap_or_else(|_| inf.to_string());
    let inf_w = wide(&inf_path);
    let hwid_w = wide(hwid);
    // bleibt bis zum Ende der Installation bestehen, danach wieder entfernt
    let _trust = trust_publisher_for(&inf_path);
    unsafe {
        if !device_exists(hwid) {
            let mut class_guid: GUID = zeroed();
            let mut class_name = [0u16; MAX_CLASS_NAME_LEN];
            if SetupDiGetINFClassW(
                inf_w.as_ptr(),
                &mut class_guid,
                class_name.as_mut_ptr(),
                MAX_CLASS_NAME_LEN as u32,
                null_mut(),
            ) == 0
            {
                bail!("INF nicht lesbar: {inf_path}");
            }
            let devs = SetupDiCreateDeviceInfoList(&class_guid, null_mut());
            if devs == INVALID_HANDLE_VALUE as HDEVINFO {
                bail!("SetupDiCreateDeviceInfoList fehlgeschlagen");
            }
            let mut info: SP_DEVINFO_DATA = zeroed();
            info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            let ok = SetupDiCreateDeviceInfoW(
                devs,
                class_name.as_ptr(),
                &class_guid,
                null(),
                null_mut(),
                DICD_GENERATE_ID,
                &mut info,
            ) != 0
                && {
                    // REG_MULTI_SZ: ID + doppelte Null
                    let mut multi: Vec<u16> = hwid.encode_utf16().collect();
                    multi.extend_from_slice(&[0, 0]);
                    SetupDiSetDeviceRegistryPropertyW(
                        devs,
                        &mut info,
                        SPDRP_HARDWAREID,
                        multi.as_ptr() as *const u8,
                        (multi.len() * 2) as u32,
                    ) != 0
                }
                && SetupDiCallClassInstaller(DIF_REGISTERDEVICE, devs, &info) != 0;
            SetupDiDestroyDeviceInfoList(devs);
            if !ok {
                bail!(
                    "Gerät {hwid} ({}) konnte nicht angelegt werden",
                    from_wide(&class_name)
                );
            }
        }
        let mut reboot = 0;
        if UpdateDriverForPlugAndPlayDevicesW(
            null_mut(),
            hwid_w.as_ptr(),
            inf_w.as_ptr(),
            INSTALLFLAG_FORCE,
            &mut reboot,
        ) == 0
        {
            bail!(
                "Treiberinstallation für {hwid} fehlgeschlagen (Fehler {})",
                std::io::Error::last_os_error()
            );
        }
        Ok(reboot != 0)
    }
}

pub fn remove(hwid: &str) -> usize {
    if !allowed(hwid) {
        return 0;
    }
    for_each_device(hwid, |devs, info| unsafe {
        SetupDiCallClassInstaller(DIF_REMOVE, devs, info);
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_next_to_inf() {
        let d = std::env::temp_dir().join(format!("usbcd-cat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let inf = d.join("MttVDD.inf");
        std::fs::write(&inf, "x").unwrap();
        let inf = inf.to_string_lossy().to_string();
        assert_eq!(super::catalog_of(&inf), None);
        std::fs::write(d.join("mttvdd.CAT"), "x").unwrap();
        assert_eq!(super::catalog_of(&inf), Some(d.join("mttvdd.CAT")));
        std::fs::write(d.join("zweiter.cat"), "x").unwrap();
        assert_eq!(super::catalog_of(&inf), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_vdd_allowed() {
        assert!(super::allowed(r"ROOT\MTTVDD"));
        assert!(!super::allowed(r"Root\Parsec\VDA"));
        assert!(!super::allowed("Root\\Display"));
    }
}
