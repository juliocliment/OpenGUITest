//! Read-only HTTP API, only for this computer, to follow a run from outside:
//!   /status    what it is doing, for how long, results so far and last lines of the log
//!   /log       messages of the log, with their numbers, to read them without losing any:
//!              ?after=120 only those after that number, and ?level=error (or warning, with the errors too)
//!   /windows   the program's open windows, front to back
//!   /picture   picture of those windows (PNG)

use crate::report::Level;
use crate::status::Note;
use crate::{screen, status};
use serde_json::json;
use std::collections::VecDeque;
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
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let (code, kind, body) = match path {
        _ if !local => ("403 Forbidden", "text/plain", vec![]),
        "/status" => ("200 OK", "application/json", status_json().into_bytes()),
        "/log" => match asked(query).map(|(after, levels)| status::with(|s| log_json(&s.notes, after, levels)).unwrap_or_else(|| "null".into())) {
            Ok(l) => ("200 OK", "application/json", l.into_bytes()),
            Err(e) => ("400 Bad Request", "text/plain", e.into_bytes()),
        },
        "/windows" => ("200 OK", "application/json", windows_json().into_bytes()),
        "/picture" => match status::with(|s| s.pid).filter(|p| *p != 0).and_then(screen::picture) {
            Some(p) => ("200 OK", "image/png", p),
            None => ("404 Not Found", "text/plain", b"the application has no windows".to_vec()),
        },
        _ => ("404 Not Found", "text/plain", b"/status /log /windows /picture".to_vec()),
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

/// After which message, and only of which levels.
fn asked(query: &str) -> Result<(u64, Option<&'static [Level]>), String> {
    let (mut after, mut levels) = (0, None);
    for (name, value) in query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))) {
        match (name, value) {
            ("after", n) => after = n.parse::<u64>().map_err(|_| "after: the number of a message".to_string())?,
            ("level", "error") => levels = Some(&[Level::Error][..]),
            ("level", "warning") => levels = Some(&[Level::Warning, Level::Error][..]),
            _ => return Err("only after=<number> and level=<error | warning>".into()),
        }
    }
    Ok((after, levels))
}

fn log_json(notes: &VecDeque<Note>, after: u64, levels: Option<&[Level]>) -> String {
    let messages: Vec<_> = notes.iter().filter(|n| n.number > after && levels.is_none_or(|l| l.contains(&n.level))).map(|n| {
        let steps: Vec<_> = n.steps.iter().map(|(test, step)| json!({"test": test, "step": step})).collect();
        json!({"number": n.number, "test": n.test, "level": format!("{:?}", n.level).to_lowercase(), "seconds": (n.at * 10.0).round() / 10.0, "text": n.text, "detail": n.detail, "steps": steps})
    }).collect();
    // The last one of all, also when it is not of that level: it is what has to be asked for the next time.
    json!({"program": openguitest_formats::NAME, "first": notes.front().map_or(0, |n| n.number), "last": notes.back().map_or(0, |n| n.number), "messages": messages}).to_string()
}

fn status_json() -> String {
    status::with(|s| {
        let finished = s.finished.iter().map(|f| format!("{{\"test\":{},\"errors\":{},\"seconds\":{:.1}}}", text(&f.test), f.errors, f.seconds));
        format!(
            "{{\"program\":\"{}\",\"ended\":{},\"suite\":{},\"test\":{},\"number\":{},\"total\":{},\"passed\":{},\"failed\":{},\"action\":{},\"action_seconds\":{:.1},\
             \"test_seconds\":{:.1},\"total_seconds\":{:.1},\"app_pid\":{},\"finished\":{},\"recent\":{},\"held\":{},\"paused\":{},\
             \"version\":{},\"app\":{},\"errors\":{},\"warnings\":{},\"indicator\":{},\"results\":{}}}",
            openguitest_formats::NAME, s.ended, text(&s.suite), text(&s.test), s.number, s.total, s.passed, s.failed, text(&s.action), s.action_begun.elapsed().as_secs_f64(),
            s.test_begun.elapsed().as_secs_f64(), s.begun.elapsed().as_secs_f64(), s.pid, list(finished), list(s.recent.iter().map(|l| text(l))), crate::hold::shared().now() == crate::hold::Now::Paused, crate::debug::current().and_then(|d| d.paused()).as_ref().map_or("null".into(), paused_json),
            text(env!("OPENGUITEST_VERSION")), text(&s.program), s.errors, s.warnings, text(&s.indicator), text(&s.results.to_string_lossy()),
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
    fn the_log_is_read_from_a_message_on() {
        use super::Level::{Error, Event, Warning};
        // The first ones are not kept any more.
        let notes = [(4, Event), (5, Error), (6, Warning), (7, Event)].map(|(number, level)| super::Note {
            number, test: "Pay".into(), level, at: 1.26, text: format!("\"{number}\""), detail: String::new(), steps: if level == Error { vec![("Pay".into(), vec![4, 1])] } else { vec![] },
        }).into();
        let read = |query: &str| {
            let (after, levels) = super::asked(query).unwrap();
            serde_json::from_str::<serde_json::Value>(&super::log_json(&notes, after, levels)).unwrap()
        };
        let numbers = |query: &str| read(query)["messages"].as_array().unwrap().iter().map(|m| m["number"].as_u64().unwrap()).collect::<Vec<_>>();
        assert_eq!(numbers(""), [4, 5, 6, 7]);
        assert_eq!(numbers("after=5"), [6, 7]);
        assert_eq!(numbers("level=warning"), [5, 6]);
        assert_eq!(numbers("after=5&level=error"), [0; 0]);
        let errors = read("level=error");
        assert_eq!((&errors["first"], &errors["last"]), (&4.into(), &7.into()));
        assert_eq!(errors["messages"][0], serde_json::json!({"number": 5, "test": "Pay", "level": "error", "seconds": 1.3, "text": "\"5\"", "detail": "", "steps": [{"test": "Pay", "step": [4, 1]}]}));
        assert!(super::asked("after=x").is_err() && super::asked("level=all").is_err() && super::asked("other=1").is_err());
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
        let ask = |path: &str, host: u16| {
            let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
            c.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost:{host}\r\n\r\n").as_bytes()).unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            out
        };
        // The name has to be that of its own port.
        assert!(ask("/nothing", port).contains("404") && ask("/nothing", taken).contains("403"));
        assert!(ask("/log?after=1", port).contains("200 OK") && ask("/log?after=x", port).contains("400"));
    }
}
