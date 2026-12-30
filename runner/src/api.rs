//! Read-only HTTP API, only for this computer, to follow a run from outside:
//!   /status    what it is doing, for how long, results so far and last lines of the log
//!   /windows   the program's open windows, front to back
//!   /picture   picture of those windows (PNG)

use crate::{screen, status};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

pub const PORT: u16 = 11437;

/// How it says that it is not in the usual port. Studio looks for this line.
pub const ELSEWHERE: &str = "status port: ";

/// In its port or, when some other program has it, in any that is free.
pub fn open() {
    match listen(PORT) {
        Ok((l, port)) => {
            if port != PORT {
                eprintln!("{ELSEWHERE}{port} ({PORT} is taken by another program)");
            }
            std::thread::spawn(move || {
                for c in l.incoming().flatten() {
                    // Apart: a picture waits for a program that does not respond.
                    std::thread::spawn(move || attend(c, port));
                }
            });
        }
        Err(e) => eprintln!("warning: no status API: {e}"),
    }
}

fn listen(port: u16) -> std::io::Result<(TcpListener, u16)> {
    let l = TcpListener::bind(("127.0.0.1", port)).or_else(|_| TcpListener::bind(("127.0.0.1", 0)))?;
    let port = l.local_addr()?.port();
    Ok((l, port))
}

fn attend(mut c: TcpStream, port: u16) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut lines = BufReader::new(c.try_clone()?).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let mut host = String::new();
    for l in lines.by_ref() {
        let l = l?;
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("host")) {
            let _ = k;
            host = v.trim().into();
        }
    }
    // A web page cannot reach it under another name.
    let local = [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&host);
    let path = first.strip_prefix("GET ").and_then(|r| r.split(' ').next()).unwrap_or("");
    let (code, kind, body) = match path {
        _ if !local => ("403 Forbidden", "text/plain", vec![]),
        "/status" => ("200 OK", "application/json", status_json().into_bytes()),
        "/windows" => ("200 OK", "application/json", windows_json().into_bytes()),
        "/picture" => match status::with(|s| s.pid).filter(|p| *p != 0).and_then(screen::picture) {
            Some(p) => ("200 OK", "image/png", p),
            None => ("404 Not Found", "text/plain", b"the application has no windows".to_vec()),
        },
        _ => ("404 Not Found", "text/plain", b"/status /windows /picture".to_vec()),
    };
    write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    c.write_all(&body)
}

fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

fn status_json() -> String {
    status::with(|s| {
        let finished = s.finished.iter().map(|f| format!("{{\"test\":{},\"errors\":{},\"seconds\":{:.1}}}", text(&f.test), f.errors, f.seconds));
        format!(
            "{{\"program\":\"{}\",\"ended\":{},\"suite\":{},\"test\":{},\"number\":{},\"total\":{},\"passed\":{},\"failed\":{},\"action\":{},\"action_seconds\":{:.1},\
             \"test_seconds\":{:.1},\"total_seconds\":{:.1},\"app_pid\":{},\"finished\":{},\"recent\":{},\"held\":{},\"paused\":{}}}",
            openguitest_formats::NAME, s.ended, text(&s.suite), text(&s.test), s.number, s.total, s.passed, s.failed, text(&s.action), s.action_begun.elapsed().as_secs_f64(),
            s.test_begun.elapsed().as_secs_f64(), s.begun.elapsed().as_secs_f64(), s.pid, list(finished), list(s.recent.iter().map(|l| text(l))), crate::hold::shared().now() == crate::hold::Now::Paused, crate::debug::current().and_then(|d| d.paused()).as_ref().map_or("null".into(), paused_json),
        )
    }).unwrap_or_else(|| "null".into())
}

fn paused_json(p: &crate::debug::Paused) -> String {
    let stack = p.stack.iter().map(|(name, at)| match at {
        Ok(path) => format!("{{\"test\":{},\"step\":{}}}", text(name), list(path.iter().map(usize::to_string))),
        Err(line) => format!("{{\"routine\":{},\"line\":{line}}}", text(name)),
    });
    let values = p.values.iter().map(|v| format!("{{\"scope\":{},\"name\":{},\"type\":{},\"value\":{}}}", text(v.scope), text(&v.name), text(v.kind), text(&v.value)));
    let answer = p.answer.as_ref().map_or("null".into(), |(asked, said, bad)| format!("{{\"asked\":{},\"said\":{},\"error\":{bad}}}", text(asked), text(said)));
    format!("{{\"turn\":{},\"stack\":{},\"values\":{},\"answer\":{answer}}}", p.turn, list(stack), list(values))
}

fn windows_json() -> String {
    let pid = status::with(|s| s.pid).unwrap_or(0);
    list(screen::windows(pid).iter().filter(|_| pid != 0).map(|w| {
        let a = w.area;
        format!(
            "{{\"class\":{},\"title\":{},\"enabled\":{},\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
            text(&w.class), text(&w.title), w.enabled, a.left, a.top, a.right - a.left, a.bottom - a.top
        )
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn json_text_is_escaped() {
        assert_eq!(super::text("a\"b\\c\nñ"), r#""a\"b\\c\u000añ""#);
    }

    #[test]
    fn a_port_that_is_taken_is_not_a_problem() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = other.local_addr().unwrap().port();
        let (l, port) = super::listen(taken).unwrap();
        assert_ne!(port, taken);
        std::thread::spawn(move || l.incoming().flatten().for_each(|c| drop(super::attend(c, port))));
        let ask = |host: u16| {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            c.write_all(format!("GET /nothing HTTP/1.1\r\nHost: localhost:{host}\r\n\r\n").as_bytes()).unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            out
        };
        // The name has to be that of its own port.
        assert!(ask(port).contains("404") && ask(taken).contains("403"));
    }
}
