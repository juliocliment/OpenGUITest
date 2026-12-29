//! Whether there is a later version, asked to the page of the project in GitHub. Nothing is said of the computer or of the suites. Only
//! `install` downloads something, when it is asked for. It uses what Windows has for it, with its proxy.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::*;

pub const REPOSITORY: &str = "juliocliment/OpenGUITest";

/// A long wait would leave the thread there when the network does not answer.
const WAIT: i32 = 10_000;
/// The answer has a few thousand bytes, with the notes of each version.
const MOST: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The last one, whether it is later or not, and what its page says of it.
    Version(String, String),
    /// Nothing has been published, or not for everybody.
    Nothing,
    Failed(String),
}

/// The numbers of a version and what it is among those that have the same. One of develop, as `0.2.1-dev.3.1a2b3c4`, is on its way to `0.2.1` and goes
/// before it: it has the changes since the last release and the commit. The first ones had no changes, only the commit.
fn parts(version: &str) -> Option<(Vec<u32>, u32)> {
    let (numbers, more) = version.split_once('-').map_or((version, None), |(n, m)| (n, Some(m)));
    let numbers = numbers.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>()?;
    let Some(more) = more else { return Some((numbers, u32::MAX)) };
    let more: Vec<&str> = more.split('.').collect();
    if !more.iter().all(|m| !m.is_empty() && m.chars().all(|c| c.is_ascii_alphanumeric())) {
        return None;
    }
    match more[..] {
        ["dev"] | ["dev", _] => Some((numbers, 0)),
        ["dev", changes, _] => Some((numbers, changes.parse().ok()?)),
        _ => None,
    }
}

/// Whether a version such as `0.10.0` goes after another one. What is not one goes before all.
pub fn is_later(new: &str, now: &str) -> bool {
    parts(new).is_some_and(|n| parts(now).is_none_or(|o| n > o))
}

/// Whether it is one of develop, and not a release.
pub fn is_of_develop(version: &str) -> bool {
    version.contains('-')
}

/// Today, as it is written down when it has been asked.
pub fn today() -> String {
    crate::log::date(std::time::SystemTime::now()).chars().take(10).collect()
}

/// Page of a version.
pub fn page(version: &str) -> String {
    format!("https://github.com/{REPOSITORY}/releases/tag/v{version}")
}

/// The last release or, for who has one of develop, the last of develop. It waits for the network: never in the thread of the window.
pub fn ask(develop: bool) -> Answer {
    last_of(REPOSITORY, develop)
}

fn last_of(repository: &str, develop: bool) -> Answer {
    match get("api.github.com", &format!("/repos/{repository}/releases{}", if develop { "?per_page=30" } else { "/latest" }), MOST, None) {
        Ok((200, body)) => if develop { read_all(&body) } else { read(&body) },
        Ok((404, _)) => Answer::Nothing,
        Ok((status, _)) => Answer::Failed(tf!("GitHub answered {}", status)),
        Err(code) => Answer::Failed(tf!("it was not possible to connect (error {})", code)),
    }
}

/// It is shown as it comes: only a version.
fn version_of(release: &serde_json::Value) -> Option<String> {
    release["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_string()).filter(|t| parts(t).is_some())
}

fn notes_of(release: &serde_json::Value) -> String {
    release["body"].as_str().unwrap_or("").into()
}

fn read(body: &[u8]) -> Answer {
    match serde_json::from_slice(body).ok().and_then(|v| Some((version_of(&v)?, notes_of(&v)))) {
        Some((v, notes)) => Answer::Version(v, notes),
        None => Answer::Failed(t!("the answer is not understood").into()),
    }
}

/// The latest one of develop by its numbers: they may have been published in another order.
fn read_all(body: &[u8]) -> Answer {
    match serde_json::from_slice::<Vec<serde_json::Value>>(body) {
        Ok(all) => all.iter().filter_map(|r| Some((version_of(r)?, r))).filter(|(v, _)| is_of_develop(v)).max_by_key(|(v, _)| parts(v)).map_or(Answer::Nothing, |(v, r)| Answer::Version(v, notes_of(r))),
        Err(_) => Answer::Failed(t!("the answer is not understood").into()),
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

/// Status and body of a page, with https, up to a size. `done`: how much has come. Another page to which it leads is followed, also with https only.
pub(crate) fn get(host: &str, path: &str, most: usize, done: Option<&std::sync::atomic::AtomicU64>) -> Result<(u32, Vec<u8>), u32> {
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
        let (mut body, mut part) = (vec![], [0u8; 1 << 16]);
        loop {
            let mut n = 0;
            good(WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut n))?;
            if n == 0 || body.len() > most {
                return Ok((status, body));
            }
            body.extend_from_slice(&part[..n as usize]);
            if let Some(d) = done {
                d.store(body.len() as u64, std::sync::atomic::Ordering::Relaxed);
            }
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
    fn those_of_develop_go_between_two_releases() {
        for (new, now) in [("0.2.1-dev.1.1a2b3c4", "0.2.0"), ("0.2.1-dev.12.b", "0.2.1-dev.3.a"), ("0.2.1", "0.2.1-dev.12.b"), ("0.3.0-dev.13.c", "0.2.1-dev.12.b"), ("0.2.1-dev.1.a", "0.1.2-dev.d8e8052"), ("0.2.0", "0.1.40-dev.a")] {
            assert!(is_later(new, now) && !is_later(now, new), "{new} {now}");
        }
        // Nobody knows which one goes first.
        assert!(!is_later("0.1.3-dev.b", "0.1.3-dev.a") && !is_later("0.1.3-dev.a", "0.1.3-dev.b"));
        assert!(!is_later("0.9.0-dev.a/b", "0.1.0") && !is_later("0.9.0-dev.", "0.1.0") && !is_later("0.9.0-dev.x.a", "0.1.0") && !is_later("0.9.0-dev.1.a.b", "0.1.0"));
        let all = br#"[{"tag_name":"v0.1.2-dev.a","body":"old"},{"tag_name":"v0.1.10-dev.b","body":"- one\n- two"},{"tag_name":"v0.1.0"},{"tag_name":"other"}]"#;
        assert_eq!(read_all(all), Answer::Version("0.1.10-dev.b".into(), "- one\n- two".into()));
        // A release is not for who has one of develop, although it is later.
        assert_eq!(read_all(br#"[{"tag_name":"v0.1.10-dev.b"},{"tag_name":"v0.2.0"}]"#), Answer::Version("0.1.10-dev.b".into(), String::new()));
        assert_eq!(read_all(br#"[{"tag_name":"v0.2.0"}]"#), Answer::Nothing);
        assert_eq!(read_all(b"[]"), Answer::Nothing);
        assert!(matches!(read_all(b"{}"), Answer::Failed(_)));
    }

    #[test]
    fn the_answer_is_only_a_version() {
        assert_eq!(read(br#"{"tag_name":"v0.2.0","html_url":"x","body":"New"}"#), Answer::Version("0.2.0".into(), "New".into()));
        // Without notes, or with something else in their place.
        assert_eq!(read(br#"{"tag_name":"v0.2.0","body":null}"#), Answer::Version("0.2.0".into(), String::new()));
        for bad in [&br#"{"tag_name":"v2 <b>"}"#[..], b"{}", b"", b"<html>"] {
            assert!(matches!(read(bad), Answer::Failed(_)));
        }
    }

    /// With the network, and somebody else's project.
    #[test]
    #[ignore = "asks to GitHub"]
    fn github_answers() {
        assert!(matches!(last_of("rust-lang/rust", false), Answer::Version(v, _) if is_later(&v, "1.80.0")));
        assert!(matches!(last_of(REPOSITORY, true), Answer::Version(v, _) if is_of_develop(&v) && is_later(&v, "0.2.0")));
        assert!(matches!(last_of(REPOSITORY, false), Answer::Version(v, _) if !is_of_develop(&v) && !is_later("0.2.0", &v)));
        assert_eq!(last_of("rust-lang/there-is-no-such-project", false), Answer::Nothing);
        assert!(matches!(get("no-such-host.invalid", "/", MOST, None), Err(12007)));
    }
}
