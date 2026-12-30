//! The real Studio: the one that is open or, when there is none, the one that is next to this program, that is opened.

use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};

const PROGRAM: &str = "OpenGUITestStudio.exe";
/// The first time that Windows sees a program, its antivirus may take a good while.
const PATIENCE: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Real {
    talk: Option<BufReader<File>>,
}

/// Where Studio attends: `agents/pipe.rs`, there, has the same name.
fn name() -> String {
    format!(r"\\.\pipe\openguitest-studio-{}", std::env::var("USERNAME").unwrap_or_default().to_lowercase())
}

/// What happens when it is opened.
enum Way {
    Open(File),
    /// There is no Studio.
    None,
    /// There is one, that does not attend now.
    Busy,
    Denied(String),
}

fn come() -> Way {
    // SECURITY_IDENTIFICATION: who attends knows who comes, and cannot act in their name.
    match File::options().read(true).write(true).security_qos_flags(0x0001_0000).open(name()) {
        Ok(f) => Way::Open(f),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Way::None,
        // ERROR_PIPE_BUSY
        Err(e) if e.raw_os_error() == Some(231) => Way::Busy,
        Err(e) => Way::Denied(format!("Studio is open, but it cannot be reached: {e}. If it was opened as administrator, it has to be opened as usual")),
    }
}

fn program() -> Result<PathBuf, String> {
    let file = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(PROGRAM);
    if file.is_file() { Ok(file) } else { Err(format!("{} is missing: this program has to be next to it", file.display())) }
}

/// Opens Studio, that goes on when this program ends.
fn open() -> Result<Child, String> {
    const DETACHED_PROCESS: u32 = 0x8;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    // What this one has from the agent is not for Studio: with it, the agent would wait for Studio to be closed.
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: a handle that is not one only gives an error.
        unsafe { SetHandleInformation(GetStdHandle(which), HANDLE_FLAG_INHERIT, 0) };
    }
    let file = program()?;
    let with = |flags: u32| Command::new(&file).creation_flags(flags).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    // Out of what the agent ends when it is closed, if it is allowed: there may be something not saved.
    with(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB).or_else(|_| with(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)).map_err(|e| format!("Studio cannot be opened: {e}"))
}

/// The way to Studio, that is opened if there is none.
fn reach() -> Result<File, String> {
    let until = Instant::now() + PATIENCE;
    let mut opened: Option<Child> = None;
    loop {
        match come() {
            Way::Open(f) => return Ok(f),
            Way::Denied(e) => return Err(e),
            Way::None if opened.is_none() => opened = Some(open()?),
            Way::None | Way::Busy => {}
        }
        if let Some(code) = opened.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
            return Err(format!("Studio has been opened and has closed at once ({code})"));
        }
        if Instant::now() > until {
            return Err("Studio does not attend. If it is an old version, or it is only for pictures, close it".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn say(talk: &mut BufReader<File>, question: &Value) -> std::io::Result<Value> {
    talk.get_mut().write_all(format!("{question}\n").as_bytes())?;
    let mut line = String::new();
    if talk.read_line(&mut line)? == 0 {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    serde_json::from_str(&line).map_err(Into::into)
}

impl super::Studio for Real {
    fn about(&mut self) -> Result<Value, String> {
        // The one that is open is the one that will be used.
        if let Way::Open(f) = come() && let Ok(v) = say(&mut BufReader::new(f), &json!({"about": true})) {
            return Ok(v);
        }
        let said = Command::new(program()?).arg("--agents").stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| format!("Studio cannot be opened: {e}"))?;
        serde_json::from_slice(&said.stdout).map_err(|_| "Studio does not say what it can do: is it an old version?".into())
    }

    fn call(&mut self, name: &str, given: &Value) -> Result<Value, String> {
        let question = json!({"tool": name, "arguments": given});
        // The one of before may have been closed since the last time: then nothing has been done. A pipe says it when something is written in it.
        if let Some(mut talk) = self.talk.take() {
            if talk.get_mut().write_all(b"\n").is_ok() {
                let done = say(&mut talk, &question).map_err(|e| format!("Studio has been closed meanwhile: {e}"))?;
                self.talk = Some(talk);
                return Ok(done);
            }
        }
        let mut talk = BufReader::new(reach()?);
        let done = say(&mut talk, &question).map_err(|e| format!("Studio has been closed meanwhile: {e}"))?;
        self.talk = Some(talk);
        Ok(done)
    }
}
