//! What `Sys` says of the computer: its name, who uses it, its Windows and how busy it is.

use crate::python::{registry, registry_number};
use crate::runtime::Runtime;
use crate::value::{Object, Res, Value, fail};
use std::time::Duration;
use windows::Win32::Foundation::{FILETIME, POINT};
use windows::Win32::System::Registry::{HKEY_CLASSES_ROOT, HKEY_LOCAL_MACHINE};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_MEDIACENTER, SM_REMOTESESSION, SM_TABLETPC};

/// Whether somebody has to sign in before this session of Windows can be used, or its lock screen is over everything. When Windows does not say it, it is not.
pub fn locked() -> bool {
    closed() || covered()
}

/// The lock screen is seen before the session is locked, and also when it never asks for the password: for Windows it is not locked, but it does not give the
/// focus nor open the menus of what is behind.
pub fn covered() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};
    let (mut class, mut pid) = ([0u16; 64], 0);
    let n = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&mut pid));
        GetClassNameW(front, &mut class)
    };
    // Its title is in the language of Windows.
    String::from_utf16_lossy(&class[..n.max(0) as usize]) == "Windows.UI.Core.CoreWindow" && matches!(crate::process::said(pid, "path"), Ok(crate::process::Said::Text(p)) if is_lock_screen(&p))
}

fn is_lock_screen(program: &str) -> bool {
    crate::process::name_of(program).eq_ignore_ascii_case("LockApp")
}

fn closed() -> bool {
    use windows::Win32::System::RemoteDesktop::{WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx};
    let (mut said, mut size) = (windows::core::PWSTR::null(), 0);
    if unsafe { WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut said, &mut size) }.is_err() || said.is_null() {
        return false;
    }
    let about = said.0.cast::<WTSINFOEXW>();
    // 0, locked; 1, not.
    let is = size as usize >= std::mem::size_of::<WTSINFOEXW>() && unsafe { (*about).Level == 1 && (*about).Data.WTSInfoExLevel1.SessionFlags == 0 };
    unsafe { WTSFreeMemory(said.0.cast()) };
    is
}

fn times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // That of the kernel has what is idle inside.
    Some((n(idle), n(kernel) + n(user)))
}

/// In hundredths, all its processors together.
fn busy() -> i64 {
    let Some(before) = times() else { return 0 };
    std::thread::sleep(Duration::from_millis(200));
    let Some(now) = times() else { return 0 };
    let (idle, all) = (now.0.saturating_sub(before.0), now.1.saturating_sub(before.1));
    if all == 0 { 0 } else { (100 - idle * 100 / all.max(idle)) as i64 }
}

fn memory() -> i64 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.dwMemoryLoad.into() } else { 0 }
}

/// `Win11`, `10.0 Build 26300` and `Pro`.
fn windows(build: u32, product: &str) -> (String, String, String) {
    // The first versions of Windows 11 still say that they are 10.
    let product = if build >= 22000 { product.replace("Windows 10", "Windows 11") } else { product.into() };
    let rest = product.trim_start_matches("Windows ");
    let (number, edition) = rest.split_once(' ').unwrap_or((rest, ""));
    (if rest.starts_with("Server") { "WinServer".into() } else { format!("Win{number}") }, format!("Microsoft {product}, 64-bit"), edition.into())
}

/// The engines of .NET Framework that there are: 3.0 and 3.5 use that of 2.0.
fn net() -> Vec<String> {
    let home = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_default().join(r"Microsoft.NET\Framework");
    let all = std::fs::read_dir(home).into_iter().flatten().flatten().filter(|d| ["clr.dll", "mscorwks.dll"].iter().any(|f| d.path().join(f).is_file()));
    let mut out: Vec<String> = all.map(|d| d.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with('v')).collect();
    out.sort();
    out
}

struct Os;

/// The value without a name of a key of the classes of Windows.
pub fn class_value(key: &str) -> Option<String> {
    registry(HKEY_CLASSES_ROOT, key, "").filter(|v| !v.is_empty()).map(|v| crate::settings::expanded(&v).to_string_lossy().trim_matches('"').to_string())
}

impl Object for Os {
    fn describe(&self) -> String {
        "Sys.OSInfo".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let of = |n: &str| registry(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", n).unwrap_or_default();
        let build = of("CurrentBuildNumber");
        let (short, full, edition) = windows(build.parse().unwrap_or(0), &of("ProductName"));
        match name.to_ascii_lowercase().as_str() {
            "name" => Ok(Value::str(short)),
            "version" => Ok(Value::str(format!("10.0 Build {build}"))),
            "fullname" => Ok(Value::str(full)),
            "edition" => Ok(Value::str(edition)),
            "windows64bit" => Ok(Value::Bool(true)),
            "windowsdirectory" | "systemdirectory" => {
                let mut out = [0u16; 512];
                let n = unsafe { if name.len() == 16 { windows::Win32::System::SystemInformation::GetWindowsDirectoryW(Some(&mut out)) } else { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut out)) } };
                Ok(Value::str(String::from_utf16_lossy(&out[..(n as usize).min(out.len())])))
            }
            "tempdirectory" => Ok(Value::str(format!("{}\\", std::env::temp_dir().display().to_string().trim_end_matches('\\')))),
            // The ones of today have none.
            "servicepackversion" => Ok(Value::str("")),
            "netcorecount" => Ok(Value::Int(net().len() as i64)),
            "netcoreversion" => {
                let n = crate::host::arg(a, 0).to_int()?;
                match usize::try_from(n).ok().and_then(|n| net().into_iter().nth(n)) {
                    Some(v) => Ok(Value::str(v)),
                    None => fail(format!("Invalid index of Microsoft .NET Framework ({n})")),
                }
            }
            "virtualpc" | "vmware" => {
                let maker = |n: &str| registry(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", n).unwrap_or_default().to_lowercase();
                Ok(Value::Bool(if name.eq_ignore_ascii_case("vmware") { maker("SystemManufacturer").contains("vmware") } else { maker("SystemManufacturer").contains("microsoft") && maker("SystemProductName").contains("virtual") }))
            }
            "mediacenter" => Ok(Value::Bool(unsafe { GetSystemMetrics(SM_MEDIACENTER) } != 0)),
            "tabletpc" => Ok(Value::Bool(unsafe { GetSystemMetrics(SM_TABLETPC) } != 0)),
            "remotesession" => Ok(Value::Bool(unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0)),
            _ => fail(format!("Sys.OSInfo.{name} is not implemented")),
        }
    }
}

/// How TestComplete says which processor it is, with the speed that Windows has noted.
fn processor(name: &str, speed: Option<u32>) -> String {
    speed.map_or_else(|| name.into(), |s| format!("{name}, Frequency: ~{s} MHz."))
}

pub fn sys(name: &str) -> Option<Value> {
    let env = |n: &str| Value::str(std::env::var(n).unwrap_or_default());
    Some(match name {
        "hostname" => env("COMPUTERNAME"),
        "username" => env("USERNAME"),
        // Without a domain, Windows puts there the name of the computer; TestComplete says then its group.
        "domainname" => {
            let domain = registry(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", "Domain").filter(|d| !d.is_empty());
            Value::str(domain.unwrap_or_else(|| "WORKGROUP".into()))
        }
        "osinfo" => Value::obj(Os),
        "id" => Value::Int(-1),
        "cpu" => {
            let of = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
            let name = registry(HKEY_LOCAL_MACHINE, of, "ProcessorNameString").unwrap_or_default();
            Value::str(processor(name.trim(), registry_number(HKEY_LOCAL_MACHINE, of, "~MHz")))
        }
        "cpucount" => Value::Int(std::thread::available_parallelism().map_or(1, |n| n.get() as i64)),
        "cpuusage" => Value::Int(busy()),
        "memusage" => Value::Int(memory()),
        "name" | "fullname" => Value::str("Sys"),
        _ => return None,
    })
}

pub fn desktop(name: &str) -> Option<Value> {
    let mouse = || {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        p
    };
    crate::screen::real(|| Some(Value::Int(i64::from(match name {
        // All the screens together.
        "width" => unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) },
        "height" => unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) },
        "mousex" => mouse().x,
        "mousey" => mouse().y,
        _ => return None,
    }))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its title is in the language of Windows, and Windows may say that the session is not locked while it is seen.
    #[test]
    fn the_lock_screen_is_known_by_its_program() {
        assert!(is_lock_screen(r"C:\Windows\SystemApps\Microsoft.LockApp_cw5n1h2txyewy\LockApp.exe"));
        assert!(!is_lock_screen(r"C:\Windows\SystemApps\Other\SearchHost.exe") && !is_lock_screen(""));
    }

    /// As TestComplete 15.86 said it of this one.
    #[test]
    fn the_processor_goes_with_its_speed() {
        assert_eq!(processor("Some(TM) CPU i5", Some(2496)), "Some(TM) CPU i5, Frequency: ~2496 MHz.");
        assert_eq!(processor("Some(TM) CPU i5", None), "Some(TM) CPU i5");
        let now = sys("cpu").unwrap().text();
        assert!(now.contains(", Frequency: ~") && now.ends_with(" MHz."), "{now}");
    }

    #[test]
    fn what_windows_it_is() {
        let of = |build, product: &str| windows(build, product);
        assert_eq!(of(26300, "Windows 10 Pro"), ("Win11".into(), "Microsoft Windows 11 Pro, 64-bit".into(), "Pro".into()));
        assert_eq!(of(19045, "Windows 10 Enterprise").0, "Win10");
        assert!((0..=100).contains(&busy()) && (1..=100).contains(&memory()));
        assert!(sys("hostname").is_some_and(|v| !v.text().is_empty()) && sys("lost").is_none() && desktop("width").is_some_and(|w| w.to_int().unwrap_or(0) >= 0));
    }
}
