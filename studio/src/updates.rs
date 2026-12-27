//! Whether there is a later version, asked to the page of the project in GitHub. Nothing is said of the computer or of the suites, and nothing is
//! downloaded. It uses what Windows has for it, with its proxy.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

pub const REPOSITORY: &str = "juliocliment/OpenGUITest";

/// A long wait would leave the thread there when the network does not answer.
const WAIT: i32 = 10_000;
/// The answer has a few thousand bytes, with the notes of the version.
const MOST: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The last one, whether it is later or not.
    Version(String),
    /// Nothing has been published, or not for everybody.
    Nothing,
    Failed(String),
}

/// Whether a version such as `0.10.0` goes after another one. What is not one goes before all.
pub fn is_later(new: &str, now: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    parts(new).is_some_and(|n| parts(now).is_none_or(|o| n > o))
}

/// It waits for the network: never in the thread of the window.
pub fn ask() -> Answer {
    last_of(REPOSITORY)
}

fn last_of(repository: &str) -> Answer {
    match get("api.github.com", &format!("/repos/{repository}/releases/latest")) {
        Ok((200, body)) => read(&body),
        Ok((404, _)) => Answer::Nothing,
        Ok((status, _)) => Answer::Failed(tf!("GitHub answered {}", status)),
        Err(code) => Answer::Failed(tf!("it was not possible to connect (error {})", code)),
    }
}

fn read(body: &[u8]) -> Answer {
    let tag = serde_json::from_slice::<serde_json::Value>(body).ok().and_then(|v| v["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_string()));
    // It is shown as it comes: only a version.
    match tag.filter(|t| is_later(t, "")) {
        Some(t) => Answer::Version(t),
        None => Answer::Failed(t!("the answer is not understood").into()),
    }
}

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Handle, u32> {
        if h.is_null() { Err(failure()) } else { Ok(Handle(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is open, and nobody else closes it.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn failure() -> u32 {
    // SAFETY: it only reads the last error of this thread.
    unsafe { GetLastError() }
}

/// Status and body of a page, with https.
fn get(host: &str, path: &str) -> Result<(u32, Vec<u8>), u32> {
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let good = |r: i32| if r == 0 { Err(failure()) } else { Ok(()) };
    let (agent, host, verb, path) = (wide("OpenGUITest"), wide(host), wide("GET"), wide(path));
    let none = std::ptr::null();
    // SAFETY: the texts end in zero and live until the end; each handle is closed after those that come from it, and
    // the sizes are those of what is written in.
    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, none, none, 0))?;
        good(WinHttpSetTimeouts(session.0, WAIT, WAIT, WAIT, WAIT))?;
        let server = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, verb.as_ptr(), path.as_ptr(), none, none, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        good(WinHttpSendRequest(request.0, none, 0, std::ptr::null(), 0, 0, 0))?;
        good(WinHttpReceiveResponse(request.0, std::ptr::null_mut()))?;
        let (mut status, mut size) = (0u32, 4u32);
        good(WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, none, (&raw mut status).cast(), &mut size, std::ptr::null_mut()))?;
        let (mut body, mut part) = (vec![], [0u8; 8192]);
        loop {
            let mut n = 0;
            good(WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut n))?;
            if n == 0 || body.len() > MOST {
                return Ok((status, body));
            }
            body.extend_from_slice(&part[..n as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_their_numbers() {
        for (new, now) in [("0.2.0", "0.1.0"), ("0.10.0", "0.9.9"), ("1.0.0", "0.99.0"), ("0.1.1", "0.1.0")] {
            assert!(is_later(new, now) && !is_later(now, new), "{new} {now}");
        }
        for other in ["0.1.0", "", "x", "0.2.0-beta", "1.0;calc"] {
            assert!(!is_later(other, "0.1.0"), "{other}");
        }
    }

    #[test]
    fn the_answer_is_only_a_version() {
        assert_eq!(read(br#"{"tag_name":"v0.2.0","html_url":"x"}"#), Answer::Version("0.2.0".into()));
        for bad in [&br#"{"tag_name":"v2 <b>"}"#[..], b"{}", b"", b"<html>"] {
            assert!(matches!(read(bad), Answer::Failed(_)));
        }
    }

    /// With the network, and somebody else's project.
    #[test]
    #[ignore = "asks to GitHub"]
    fn github_answers() {
        assert!(matches!(last_of("rust-lang/rust"), Answer::Version(v) if is_later(&v, "1.80.0")));
        assert_eq!(last_of("rust-lang/there-is-no-such-project"), Answer::Nothing);
        assert!(matches!(get("no-such-host.invalid", "/"), Err(12007)));
    }
}
