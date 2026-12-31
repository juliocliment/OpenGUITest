//! Steps that only need their values: files, HTTP requests, counters of time and Excel. What each one does when something goes wrong is what TestComplete
//! 15.86 did (27/12/2026): those that give something end the test, unless a `Try` catches it, and the others leave an error and `False`.

use crate::aq;
use crate::host::{self, HttpRequest, HttpResponse, io, readable, writable};
use crate::report::Level;
use crate::runtime::Runtime;
use crate::value::{Flow, Res, Value, fail};
use crate::workbook;
use openguitest_formats::keyword::Kind;
use std::rc::Rc;

/// What the step leaves for the next one.
pub fn run(rt: &Runtime, what: &Kind, args: Vec<(&str, Value)>) -> Res<Value> {
    // Files and addresses may be what the program is still working on.
    crate::app::finish(rt);
    let of = |name: &str| args.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map_or(Value::Empty, |a| a.1.clone());
    let done = match what {
        Kind::Load => load(rt, &of("FileName").text(), of("Encoding").to_int().unwrap_or(0)),
        Kind::Save => save(rt, &of("FileName").text(), &of("Content"), of("Encoding").to_int().unwrap_or(0)),
        Kind::CompareFiles => crate::keyword::compare_files(rt, &["File1", "File2", "HashValue", "ReportDifference", "MessageType"].map(of)),
        Kind::ComparePictures => crate::pictures::compare(rt, &["Picture1", "Picture2", "Transparent", "Mouse", "ReportDifference", "PixelTolerance", "MessageType"].map(of)),
        Kind::Request => request(rt, &args),
        Kind::CounterStart => counter(rt, "start", &[of("CounterName"), of("WarnIfExists")]),
        Kind::CounterCheck => counter(rt, "check", &[of("MaxExecTime"), of("OperationName"), of("CounterName")]),
        Kind::CounterValue => counter(rt, "value", &[of("CounterName")]),
        Kind::ExcelRead => read_cell(rt, &of("FileName").text(), &of("Cell").text()),
        Kind::ExcelWrite => write_cell(rt, &of("FileName").text(), &of("Cell").text(), of("Value")),
        Kind::ExcelRow => add_row(rt, &of("FileName").text(), &of("Sheet").text(), &args),
        Kind::CheckExcel(name) => check(rt, name, &of("FileName").text()),
        Kind::PdfText => crate::pdf::content(rt, &of("PathToPDF").text()).map(|c| Value::str(c.text())),
        Kind::CheckPdf(name) => check_pdf(rt, name, &of("FileName").text()),
        _ => fail("it is not one of these steps"),
    };
    match done {
        Err(Flow::Error(m)) if !matches!(what, Kind::Load | Kind::ExcelRead | Kind::PdfText | Kind::CheckPdf(_)) => {
            rt.note(Level::Error, m, "");
            Ok(if matches!(what, Kind::Request | Kind::CounterValue) { Value::Empty } else { Value::Bool(false) })
        }
        r => r,
    }
}

fn counter(rt: &Runtime, what: &str, a: &[Value]) -> Res<Value> {
    aq::other(rt, "aqperformance", what, a).unwrap_or_else(|| fail("unknown operation on a counter"))
}

/// ANSI, Unicode, UTF-8 and binary, by their number.
fn load(rt: &Runtime, path: &str, encoding: i64) -> Res<Value> {
    let file = readable(rt, path);
    let bytes = || io(std::fs::read(&file), path);
    let read: Rc<str> = match encoding {
        // Each byte is a character.
        3 => bytes()?.into_iter().map(char::from).collect::<String>(),
        1 => {
            let all = bytes()?;
            let wide = all.strip_prefix(&[0xff, 0xfe]).unwrap_or(&all);
            String::from_utf16_lossy(&wide.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>())
        }
        // One of UTF-8 read as ANSI comes out broken, there too.
        0 => aq::from_ansi(&bytes()?),
        _ => String::from_utf8_lossy(&bytes()?).trim_start_matches('\u{feff}').to_string(),
    }.into();
    if encoding == 3 && !rt.binaries.borrow().contains(&read) {
        rt.binaries.borrow_mut().push(read.clone());
    }
    Ok(Value::Str(read))
}

fn save(rt: &Runtime, path: &str, content: &Value, encoding: i64) -> Res<Value> {
    let text = match content {
        // What a request has left.
        Value::Obj(o) => match o.as_any().downcast_ref::<HttpResponse>() {
            Some(r) => r.body.clone(),
            None => content.text(),
        },
        v => v.text(),
    };
    if encoding == 3 && !matches!(content, Value::Obj(_)) && !rt.binaries.borrow().iter().any(|b| **b == *text) {
        return fail(format!("{path}: as binary, only what was read as binary can be saved"));
    }
    let bytes = match encoding {
        3 => text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect(),
        n => aq::encoded(&text, match n { 1 => aq::UNICODE, 2 => aq::UTF8, _ => aq::ANSI }),
    };
    if let Err(e) = std::fs::write(writable(rt, path)?, bytes) {
        rt.log.as_testcomplete(|| Some(format!("Unable to create the file \"{path}\"")));
        return fail(format!("{path}: {e}"));
    }
    Ok(Value::Bool(true))
}

pub fn base64(bytes: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        (0..4).map(move |i| if i <= c.len() { ALL[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}

fn request(rt: &Runtime, args: &[(&str, Value)]) -> Res<Value> {
    let of = |name: &str| args.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map_or(Value::Empty, |a| a.1.clone());
    let (method, url) = (of("Method").text().to_uppercase(), of("URL").text());
    if !["http://", "https://"].iter().any(|p| url.to_ascii_lowercase().starts_with(p)) {
        return fail(format!("'{url}' has to begin with http:// or https://"));
    }
    let r = HttpRequest::new(method.clone(), url.clone());
    for (name, v) in args.iter().filter_map(|(n, v)| Some((n.strip_prefix("Header:")?, v))) {
        r.header(name, &crate::secret::typed(v)?);
    }
    let user = crate::secret::typed(&of("User"))?;
    if !user.is_empty() {
        r.header("Authorization", &format!("Basic {}", base64(format!("{user}:{}", crate::secret::typed(&of("Password"))?).as_bytes())));
    }
    let answer = r.send(rt, &of("Body").text())?;
    // -1, whatever it is; 0, any that says that it has gone well; another one, only that.
    let wanted = of("CheckStatusCode").to_int().unwrap_or(0);
    let right = match wanted {
        -1 => true,
        0 => (200..=206).contains(&answer.status),
        n => answer.status == n,
    };
    if !right {
        rt.log.as_testcomplete(|| Some(format!("A request was sent with {} status code: {}.", if wanted == 0 { "a failed" } else { "an unexpected" }, answer.status)));
        rt.note(Level::Error, format!("{method} {url}: it answered {}{}", answer.status, if wanted == 0 { String::new() } else { format!(" instead of {wanted}") }), answer.body.clone());
    }
    Ok(Value::Obj(Rc::new(answer)))
}

fn read_cell(rt: &Runtime, path: &str, cell: &str) -> Res<Value> {
    let (sheet, row, column) = workbook::place(cell).map_err(Flow::Error)?;
    let all = crate::spreadsheet::read(&readable(rt, path)).map_err(Flow::Error)?;
    workbook::find(&all, Some(&sheet)).map(|s| s.value(row, column)).map_err(|e| Flow::Error(format!("{path}: {e}")))
}

/// An object, or a password, is written as what is seen of it.
fn plain(v: Value) -> Value {
    if let Value::Obj(_) | Value::List(_) = v { Value::str(v.text()) } else { v }
}

fn write_cell(rt: &Runtime, path: &str, cell: &str, v: Value) -> Res<Value> {
    let (sheet, row, column) = workbook::place(cell).map_err(Flow::Error)?;
    // As TestComplete leaves it.
    let v = if let Value::Bool(true) = v { Value::Int(-1) } else { v };
    workbook::write(&readable(rt, path), &writable(rt, path)?, Some(&sheet), &[(row, column, plain(v))], true).map_err(Flow::Error)?;
    Ok(Value::Bool(true))
}

fn add_row(rt: &Runtime, path: &str, sheet: &str, args: &[(&str, Value)]) -> Res<Value> {
    let (from, to) = (readable(rt, path), writable(rt, path)?);
    let sheet = Some(sheet.trim()).filter(|s| !s.is_empty());
    let all = if from.is_file() { crate::spreadsheet::read(&from).map_err(Flow::Error)? } else { vec![] };
    let row = workbook::next_row(workbook::find(&all, sheet).ok());
    let cells: Vec<_> = args.iter().filter_map(|(n, v)| Some((row, workbook::column(n.strip_prefix("Column")?)?, plain(v.clone())))).filter(|c| !c.2.is_empty()).collect();
    workbook::write(&from, &to, sheet, &cells, true).map_err(Flow::Error)?;
    Ok(Value::Bool(true))
}

/// A stored workbook with another one: all their cells.
fn check(rt: &Runtime, name: &str, path: &str) -> Res<Value> {
    let stored = &rt.kept(name).ok_or_else(|| Flow::Error(format!("Excel {name}: it is not in the project")))?;
    let read = |f: &std::path::Path| crate::spreadsheet::read(f).map_err(|e| Flow::Error(format!("Excel {name}: {e}")));
    let other = host::readable(rt, path);
    let found = workbook::differences(&read(stored)?, &read(&other)?);
    if found.is_empty() {
        rt.log.as_testcomplete(|| Some(format!("Excel checkpoint \"{name}\" passed.")));
        rt.log.highest();
        rt.note(Level::Checkpoint, format!("Excel {name}: right"), "");
        return Ok(Value::Bool(true));
    }
    let more = if found.len() > 10 { format!("; and {} more", found.len() - 10) } else { String::new() };
    rt.log.as_testcomplete(|| Some(format!("The Excel '{name}' check failed. See Details for additional information.")));
    if let Ok(data) = std::fs::read(&other) {
        rt.log.found(&other.extension().unwrap_or_default().to_string_lossy(), data);
    }
    rt.note(Level::Error, format!("Excel {name}: it is not the same: {}{more}", found.iter().take(10).cloned().collect::<Vec<_>>().join("; ")), found.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
    Ok(Value::Bool(false))
}

/// The text of a PDF with the one that is kept: each part of it, and where it is. A file that is not a PDF ends the test, as in TestComplete.
fn check_pdf(rt: &Runtime, name: &str, path: &str) -> Res<Value> {
    let stored = &rt.kept(name).ok_or_else(|| Flow::Error(format!("PDF {name}: it is not in the project")))?;
    let kept = openguitest_formats::xml::read_text(stored).ok().and_then(|t| openguitest_formats::pdf::Content::read(&t)).ok_or_else(|| Flow::Error(format!("PDF {name}: {} does not keep the text of a PDF", stored.display())))?;
    let other = crate::pdf::content(rt, path)?;
    let found = kept.differences(&other);
    rt.log.as_testcomplete(|| Some(crate::said::stored("PDF", name, found.is_empty())));
    if found.is_empty() {
        rt.note(Level::Checkpoint, format!("PDF {name}: right"), "");
        return Ok(Value::Bool(true));
    }
    let more = if found.len() > 10 { format!("; and {} more", found.len() - 10) } else { String::new() };
    rt.log.found("json", kept.renewed(&other).stored().into_bytes());
    rt.note(Level::Error, format!("PDF {name}: it is not the same: {}{more}", found.iter().take(10).cloned().collect::<Vec<_>>().join("; ")), found.iter().take(200).cloned().collect::<Vec<_>>().join("\n"));
    Ok(Value::Bool(false))
}
