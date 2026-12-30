//! Where the agents come: a pipe of Windows, only for this user of this computer. A web page cannot reach it, as it could a port. Each line that comes is a question, and
//! has its answer in another one.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::{GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The one of Studio. `OpenGUITestMcp.exe` looks for it by the same name.
pub fn name() -> String {
    format!(r"\\.\pipe\openguitest-studio-{}", std::env::var("USERNAME").unwrap_or_default().to_lowercase())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The user of this program, as Windows writes it: `S-1-5-21-…`.
fn user() -> Option<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: each size is that of what is given, and what Windows gives is freed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let token = OwnedHandle::from_raw_handle(token);
        // With the alignment of what goes in it.
        let mut room = [0u64; 64];
        let mut size = 0;
        if GetTokenInformation(token.as_raw_handle(), TokenUser, room.as_mut_ptr().cast(), size_of_val(&room) as u32, &mut size) == 0 {
            return None;
        }
        let mut text = std::ptr::null_mut();
        if ConvertSidToStringSidW((*room.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text) == 0 {
            return None;
        }
        let length = (0..).take_while(|i| *text.add(*i) != 0).count();
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Some(out)
    }
}

/// One end of the pipe, that waits for somebody. The first one is only made when no other program has the name.
fn end(name: &str, user: &str, first: bool) -> Option<OwnedHandle> {
    let rule = wide(&format!("D:P(A;;GA;;;{user})"));
    let mut security = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: 0 };
    // SAFETY: the texts end in zero and live until the end; the description is freed once.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(rule.as_ptr(), SDDL_REVISION_1 as u32, &mut security.lpSecurityDescriptor, std::ptr::null_mut()) == 0 {
            return None;
        }
        let ways = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let made = CreateNamedPipeW(wide(name).as_ptr(), ways, PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, &security);
        LocalFree(security.lpSecurityDescriptor);
        (made != INVALID_HANDLE_VALUE).then(|| OwnedHandle::from_raw_handle(made))
    }
}

/// A name that is of this program, and of no other one while it lives.
pub struct Claim {
    name: String,
    user: String,
    pipe: OwnedHandle,
}

/// Takes a name, when no other program has it.
pub fn claim(name: &str) -> Option<Claim> {
    let user = user()?;
    let pipe = end(name, &user, true)?;
    Some(Claim { name: name.into(), user, pipe })
}

impl Claim {
    /// Attends whoever comes, each one in its thread, while the program lives.
    pub fn serve(self, answer: impl Fn(&str) -> String + Clone + Send + 'static) {
        std::thread::spawn(move || self.attend_all(&answer));
    }

    fn attend_all(self, answer: &(impl Fn(&str) -> String + Clone + Send + 'static)) {
        let mut next = Some(self.pipe);
        // Without another end, the name is lost.
        while let Some(pipe) = next.take() {
            // SAFETY: the handle is alive; without the last value it waits.
            let come = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
            // Before attending: if there were none, somebody else could take the name.
            next = end(&self.name, &self.user, false);
            if come {
                let answer = answer.clone();
                std::thread::spawn(move || attend(pipe.into(), &answer));
            }
        }
    }
}

/// The same with a name that another program may have now: it is taken when that one is closed.
pub fn serve(name: String, answer: impl Fn(&str) -> String + Clone + Send + 'static) {
    std::thread::spawn(move || loop {
        if let Some(c) = claim(&name) {
            c.attend_all(&answer);
        }
        std::thread::sleep(Duration::from_secs(2));
    });
}

/// Says something to the program that has a name, and gives its answer. Nothing when there is none, or it does not answer.
pub fn tell(name: &str, line: &str, patience: Duration) -> Option<String> {
    let (send, answer) = std::sync::mpsc::channel();
    let (name, line) = (name.to_string(), format!("{line}\n"));
    // Apart: there is no way to stop waiting for a pipe.
    std::thread::spawn(move || {
        // SECURITY_IDENTIFICATION: who attends knows who comes, and cannot act in their name.
        let mut f = File::options().read(true).write(true).security_qos_flags(0x0001_0000).open(name).ok()?;
        f.write_all(line.as_bytes()).ok()?;
        let mut said = String::new();
        BufReader::new(f).read_line(&mut said).ok().filter(|n| *n > 0)?;
        send.send(said.trim().to_string()).ok()
    });
    answer.recv_timeout(patience).ok()
}

/// The window of this program: each copy of it, in its folder, has its own.
pub fn window() -> String {
    let program = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
    // It has to be the same in all the versions.
    let mark = program.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{}-{mark:016x}", name())
}

fn attend(pipe: File, answer: &impl Fn(&str) -> String) {
    let Ok(mut out) = pipe.try_clone() else { return };
    // An error is that it has gone.
    for line in BufReader::new(pipe).lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        if out.write_all(format!("{}\n", answer(&line)).as_bytes()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_are_attended_at_once() {
        let name = format!(r"\\.\pipe\openguitest-tests-{}", std::process::id());
        serve(name.clone(), |l| format!("<{l}>"));
        let come = || loop {
            match File::options().read(true).write(true).open(&name) {
                Ok(f) => return f,
                Err(_) => std::thread::yield_now(),
            }
        };
        let say = |mut f: &File, text: &str| {
            f.write_all(format!("{text}\n").as_bytes()).unwrap();
            let mut line = String::new();
            BufReader::new(f).read_line(&mut line).unwrap();
            line
        };
        let (a, b) = (come(), come());
        assert_eq!((say(&b, "one"), say(&a, "ñ two"), say(&b, "three")), ("<one>\n".into(), "<ñ two>\n".into(), "<three>\n".into()));
        // One that goes does not take the others.
        drop(b);
        assert_eq!((say(&a, "4"), say(&come(), "5")), ("<4>\n".into(), "<5>\n".into()));
        // The name is of who has it first.
        assert!(claim(&name).is_none());
        let patience = Duration::from_secs(60);
        assert_eq!(tell(&name, "6", patience).as_deref(), Some("<6>"));
        assert_eq!(tell(&format!("{name}-nobody"), "7", patience), None);
    }
}
