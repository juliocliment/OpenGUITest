//! The window of Windows to choose a file.

use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OFN_ALLOWMULTISELECT, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn choose_suite(folder: Option<&Path>) -> Option<PathBuf> {
    choose(t!("Open a suite or a project"), t!("TestComplete suites, projects and tests (*.pjs, *.mds, *.tcKDTest)\0*.pjs;*.mds;*.tcKDTest\0"), folder)
}

pub fn choose_program(folder: Option<&Path>) -> Option<PathBuf> {
    choose(t!("Choose a program"), t!("Programs (*.exe, *.bat, *.cmd)\0*.exe;*.bat;*.cmd\0All\0*.*\0"), folder)
}

pub fn choose_python(folder: Option<&Path>) -> Option<PathBuf> {
    choose(t!("Choose the Python that runs the scripts"), "Python (python.exe)\0python*.exe\0", folder)
}

pub fn choose_picture(title: &str, folder: Option<&Path>) -> Option<PathBuf> {
    choose(title, t!("Pictures (*.png)\0*.png\0"), folder)
}

pub fn choose_any(title: &str, folder: Option<&Path>) -> Option<PathBuf> {
    choose(title, t!("All the files\0*.*\0"), folder)
}

pub fn choose_workbook(title: &str, folder: Option<&Path>) -> Option<PathBuf> {
    choose(title, t!("Excel (*.xlsx, *.xls)\0*.xlsx;*.xlsm;*.xls\0All\0*.*\0"), folder)
}

pub fn choose_pdf(title: &str, folder: Option<&Path>) -> Option<PathBuf> {
    choose(title, "PDF (*.pdf)\0*.pdf\0", folder)
}

pub fn choose_log(folder: Option<&Path>) -> Option<PathBuf> {
    choose(t!("Open the log of a run"), t!("Logs (junit.xml, Description.tcLog)\0junit.xml;*.tcLog\0All\0*.*\0"), folder)
}

/// Asks for a folder, beginning in one.
pub fn choose_folder(title: &str, folder: Option<&Path>) -> Option<PathBuf> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, MAX_PATH, WPARAM};
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{BFFM_INITIALIZED, BFFM_SETSELECTIONW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW, SHGetPathFromIDListW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
    unsafe extern "system" fn begin(window: HWND, message: u32, _: LPARAM, folder: LPARAM) -> i32 {
        if message == BFFM_INITIALIZED && folder != 0 {
            // SAFETY: the text of below, that is alive while the window is open.
            unsafe { SendMessageW(window, BFFM_SETSELECTIONW, 1 as WPARAM, folder) };
        }
        0
    }
    let title = wide(title);
    let folder = folder.map(|f| wide(&f.to_string_lossy()));
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    info.lpszTitle = title.as_ptr();
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    info.lpfn = Some(begin);
    info.lParam = folder.as_ref().map_or(0, |f| f.as_ptr() as LPARAM);
    let mut path = [0u16; MAX_PATH as usize];
    unsafe {
        let list = SHBrowseForFolderW(&info);
        if list.is_null() {
            return None;
        }
        let done = SHGetPathFromIDListW(list, path.as_mut_ptr());
        CoTaskMemFree(list as _);
        if done == 0 {
            return None;
        }
    }
    let end = path.iter().position(|&c| c == 0)?;
    Some(String::from_utf16_lossy(&path[..end]).into())
}

/// Several files of some kinds: how each kind is called, and its extension. The first one offers all of them.
pub fn choose_existing(title: &str, kinds: &[(&str, &str)], folder: Option<&Path>) -> Vec<PathBuf> {
    let all = kinds.iter().map(|k| format!("*.{}", k.1)).collect::<Vec<_>>().join(";");
    let mut filter = if kinds.len() > 1 { tf!("Everything that can be added\0{all}\0"; all = all) } else { String::new() };
    kinds.iter().for_each(|(name, extension)| filter += &format!("{name} (*.{extension})\0*.{extension}\0"));
    choose_some(title, &filter, folder, OFN_ALLOWMULTISELECT | OFN_EXPLORER)
}

fn choose(title: &str, filter: &str, folder: Option<&Path>) -> Option<PathBuf> {
    choose_some(title, filter, folder, 0).into_iter().next()
}

/// What Windows leaves: a file or, when there are several, their folder and then their names.
fn several(text: &[u16]) -> Vec<PathBuf> {
    let mut parts = text.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy);
    let Some(first) = parts.next().map(PathBuf::from) else { return vec![] };
    let names: Vec<String> = parts.collect();
    if names.is_empty() { vec![first] } else { names.iter().map(|n| first.join(n)).collect() }
}

/// Where to write a file of a kind: how it is called and its ending, that is put when it is not typed. Windows asks before going over another one.
pub fn choose_new(title: &str, kind: (&str, &str), name: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let (filter, title, ending) = (wide(&format!("{0} (*.{1})\0*.{1}\0", kind.0, kind.1)), wide(title), wide(kind.1));
    let folder = folder.map(|f| wide(&f.to_string_lossy()));
    let mut file = wide(name);
    file.resize(32768, 0);
    let mut options: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    options.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    options.lpstrFilter = filter.as_ptr();
    options.lpstrTitle = title.as_ptr();
    options.lpstrDefExt = ending.as_ptr();
    options.lpstrFile = file.as_mut_ptr();
    options.nMaxFile = file.len() as u32;
    options.lpstrInitialDir = folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr());
    options.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
    // Every pointer is to something alive until the call returns.
    if unsafe { GetSaveFileNameW(&mut options) } == 0 { None } else { several(&file).into_iter().next() }
}

/// Blocks until something is chosen. Nothing when it is cancelled.
fn choose_some(title: &str, filter: &str, folder: Option<&Path>, more: u32) -> Vec<PathBuf> {
    let (filter, title) = (wide(filter), wide(title));
    let folder = folder.map(|f| wide(&f.to_string_lossy()));
    let mut file = vec![0u16; 32768];
    let mut options: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    options.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    options.lpstrFilter = filter.as_ptr();
    options.lpstrTitle = title.as_ptr();
    options.lpstrFile = file.as_mut_ptr();
    options.nMaxFile = file.len() as u32;
    options.lpstrInitialDir = folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr());
    options.Flags = OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | more;
    // Every pointer is to something alive until the call returns.
    if unsafe { GetOpenFileNameW(&mut options) } == 0 {
        return vec![];
    }
    // The last one ends twice.
    file.push(0);
    several(&file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_or_several_are_read() {
        let read = |t: &str| several(&t.encode_utf16().chain([0, 0]).collect::<Vec<_>>());
        assert_eq!(read("C:\\a b\\x.sd"), [PathBuf::from(r"C:\a b\x.sd")]);
        assert_eq!(read("C:\\a b\0x.sd\0y.sd"), [PathBuf::from(r"C:\a b\x.sd"), PathBuf::from(r"C:\a b\y.sd")]);
        assert!(read("").is_empty());
    }
}
