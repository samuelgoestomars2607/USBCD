//! Kurzbeschreibung des PCs fürs Log (Prozessor, Kerne, Arbeitsspeicher, Grafikchips,
//! Encoder, Akku oder Netz). Nur Information für Fehlerberichte – gesteuert wird damit nichts.

use crate::config::Config;
use crate::video::Encoder;

pub struct PcInfo {
    pub cpu: String,
    pub cores: u32,
    pub threads: u32,
    pub ram_gb: u32,
    pub gpus: Vec<String>,
    pub encoder: Encoder,
    /// None = kein Akku
    pub on_battery: Option<bool>,
}

pub fn read(cfg: &Config) -> PcInfo {
    PcInfo {
        cpu: cpu_name(),
        cores: physical_cores(),
        threads: std::thread::available_parallelism().map_or(0, |n| n.get() as u32),
        ram_gb: ram_gb(),
        gpus: crate::display::adapter_names(),
        encoder: Encoder::pick(cfg, crate::display::primary_gpu_vendor()),
        on_battery: on_battery(),
    }
}

pub fn line(p: &PcInfo) -> String {
    let mut parts = vec![if p.cpu.is_empty() {
        "Prozessor unbekannt".to_string()
    } else {
        p.cpu.clone()
    }];
    match (p.cores, p.threads) {
        (0, 0) => {}
        (c, t) if c == t || c == 0 => parts.push(format!("{t} Kerne")),
        (c, 0) => parts.push(format!("{c} Kerne")),
        (c, t) => parts.push(format!("{c} Kerne/{t} Threads")),
    }
    if p.ram_gb > 0 {
        parts.push(format!("{} GB RAM", p.ram_gb));
    }
    if p.gpus.is_empty() {
        parts.push("Grafikchip unbekannt".into());
    } else {
        let g: Vec<String> = p.gpus.iter().map(|g| clean_cpu(g)).collect();
        parts.push(g.join(" + "));
    }
    parts.push(match p.encoder {
        Encoder::Nvenc => "Encoder NVENC".into(),
        Encoder::Amf => "Encoder AMD AMF".into(),
        Encoder::Qsv => "Encoder Intel Quick Sync".into(),
        Encoder::Software => "Encoder Software (Prozessor)".into(),
    });
    parts.push(
        match p.on_battery {
            None => "ohne Akku",
            Some(true) => "Akkubetrieb",
            Some(false) => "Netzbetrieb",
        }
        .into(),
    );
    format!("PC: {}", parts.join(", "))
}

fn cpu_name() -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key = crate::win::wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let val = crate::win::wide("ProcessorNameString");
    let mut buf = [0u16; 128];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut len,
        )
    };
    if r != 0 {
        return String::new();
    }
    clean_cpu(&crate::win::from_wide(&buf))
}

/// „Intel(R) Core(TM) i5-1135G7 @ 2.40GHz“ → „Intel Core i5-1135G7 @ 2.40GHz“
/// (auch für Namen von Grafikchips)
fn clean_cpu(s: &str) -> String {
    let s = s.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn physical_cores() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{
        GetLogicalProcessorInformation, RelationProcessorCore,
        SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
    };
    let item = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformation(std::ptr::null_mut(), &mut len) };
    let n = len as usize / item;
    if n == 0 || n > 4096 {
        return 0;
    }
    let mut v: Vec<SYSTEM_LOGICAL_PROCESSOR_INFORMATION> =
        vec![unsafe { std::mem::zeroed() }; n];
    let mut len = (n * item) as u32;
    if unsafe { GetLogicalProcessorInformation(v.as_mut_ptr(), &mut len) } == 0 {
        return 0;
    }
    v.truncate(len as usize / item);
    v.iter()
        .filter(|i| i.Relationship == RelationProcessorCore)
        .count() as u32
}

fn ram_gb() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return 0;
    }
    // Windows zeigt etwas weniger als eingebaut (für den Grafikchip reserviert): aufrunden
    m.ullTotalPhys.div_ceil(1 << 30) as u32
}

fn on_battery() -> Option<bool> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 || s.BatteryFlag & 128 != 0 || s.BatteryFlag == 255 {
        return None;
    }
    match s.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_line() {
        let p = PcInfo {
            cpu: clean_cpu("11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz  "),
            cores: 4,
            threads: 8,
            ram_gb: 8,
            gpus: vec!["Intel(R) Iris(R) Xe Graphics".into()],
            encoder: Encoder::Qsv,
            on_battery: Some(false),
        };
        assert_eq!(
            line(&p),
            "PC: 11th Gen Intel Core i5-1135G7 @ 2.40GHz, 4 Kerne/8 Threads, 8 GB RAM, \
             Intel Iris Xe Graphics, Encoder Intel Quick Sync, Netzbetrieb"
        );
        let q = PcInfo {
            cpu: String::new(),
            cores: 0,
            threads: 0,
            ram_gb: 0,
            gpus: vec![],
            encoder: Encoder::Software,
            on_battery: None,
        };
        assert_eq!(
            line(&q),
            "PC: Prozessor unbekannt, Grafikchip unbekannt, Encoder Software (Prozessor), ohne Akku"
        );
    }
}
