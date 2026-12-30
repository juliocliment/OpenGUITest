//! What an agent of AI can ask Studio for. It comes through a pipe of Windows (`pipe`), from `OpenGUITestMcp.exe`, that only takes it from one side to the other.
//!
//! The tools do not know the window: they ask it, through `Host`, for what is open and to do things. So they work with the same suite that the person has in front, also
//! with what is not saved, and what they do is seen.

pub mod app;
mod edits;
pub mod pipe;
mod runs;
mod suites;
#[cfg(test)]
mod tests;
mod tools;

use crate::runner::End;
use crate::session::Session;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tools::Content;

/// What a tool needs, that is allowed in the settings one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Read,
    /// Run the tests, and open the programs.
    Run,
    /// Change the suite in the window, without saving it.
    Edit,
    Save,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Allowed {
    /// Nothing, neither to read.
    pub off: bool,
    pub run: bool,
    pub edit: bool,
    pub save: bool,
    /// Folders with the suites that they can open, besides those that have been opened in Studio.
    pub folders: Vec<PathBuf>,
    /// Those where they can only read, whatever they can do in others.
    pub read_folders: Vec<PathBuf>,
    /// Options of the runner that go in all their runs.
    pub options: Vec<String>,
}

impl Allowed {
    pub fn may(&self, level: Level) -> bool {
        !self.off && match level {
            Level::Read => true,
            Level::Run => self.run,
            Level::Edit => self.edit,
            // What is saved is what they have changed.
            Level::Save => self.save && self.edit,
        }
    }
}

/// The folders of a setting.
pub fn folders(text: &str) -> Vec<PathBuf> {
    text.split(';').map(str::trim).filter(|f| !f.is_empty()).map(Into::into).collect()
}

/// Splits an order in its words. Those with spaces go between quotes.
pub fn words(text: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut begun) = (vec![], String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => (quoted, begun) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if std::mem::take(&mut begun) {
                    out.push(std::mem::take(&mut word));
                }
            }
            c => {
                word.push(c);
                begun = true;
            }
        }
    }
    if begun {
        out.push(word);
    }
    out
}

/// How Studio is at a moment.
pub struct Look {
    /// A copy, with its settings.
    pub session: Session,
    /// The suites that have been opened, the last one first.
    pub recent: Vec<PathBuf>,
    /// What the person has in front, said in lines.
    pub seen: Vec<String>,
}

/// The last run that began in Studio.
pub struct Ran {
    pub title: String,
    pub suite: PathBuf,
    pub results: PathBuf,
    /// Its tests have begun.
    pub begun: bool,
    pub end: Option<End>,
    pub output: Vec<String>,
    /// An agent asked for it.
    pub agent: bool,
}

/// What a change has done: what is said of it, and its file and its step, to put them in front.
pub struct Done {
    pub said: String,
    pub show: Option<(PathBuf, Option<Vec<usize>>)>,
}

/// Something that is done with the session of the window.
pub type Job = Box<dyn FnOnce(&mut Session) -> Result<Done, String> + Send>;

/// Studio, for the tools. Each thing is done in its window, one after another.
pub trait Host {
    fn look(&self) -> Result<Look, String>;
    /// Opens another suite. Not when something would be lost.
    fn open(&self, suite: &Path) -> Result<(), String>;
    /// Puts in front a test, `Unit.Routine` or a table, and a step.
    fn show(&self, name: &str, step: Option<Vec<usize>>) -> Result<(), String>;
    /// Runs part of the suite that is open, with those options of the runner. `project`, when it is only of one; `first`, its first orders: where it stops.
    fn run(&self, options: Vec<String>, project: Option<usize>, title: String, first: Vec<String>) -> Result<(), String>;
    /// An order for the run of here, as those of `runner/src/debug.rs`.
    fn tell(&self, order: String) -> Result<(), String>;
    fn stop(&self) -> Result<(), String>;
    /// Where the runs say how they are, and the last one of here.
    fn ran(&self) -> Result<(u16, Option<Ran>), String>;
    /// Changes the suite, all of it at once or nothing, and it can be undone.
    fn change(&self, job: Job) -> Result<Done, String>;
    /// Undoes the last change of an agent, and says what it was.
    fn undo(&self) -> Result<String, String>;
    /// Saves what the agents have changed.
    fn save(&self) -> Result<String, String>;
    /// The inspector of the window lets go of the programs.
    fn leave_apps(&self) -> Result<(), String>;
    /// What an agent is doing now, to be seen.
    fn doing(&self, what: &str);
}

/// All that has to be known to use it, as a JSON object: what an agent is told at the beginning and its tools, as the protocol tells them.
pub fn about() -> Value {
    json!({"instructions": tools::INSTRUCTIONS, "tools": tools::list()})
}

/// Does what is asked for in a line, and gives the answer as another one: `{"tool": "read_test", "arguments": {...}}`, or `{"about": true}`.
pub fn answer(host: &dyn Host, line: &str) -> Value {
    let asked: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return told(Err(e.to_string())),
    };
    if asked["about"] == true {
        return about();
    }
    told(tools::call(host, asked["tool"].as_str().unwrap_or(""), &asked["arguments"]))
}

/// As the protocol has it. What could not be done is read by the agent, to do it in another way.
fn told(answer: tools::Answer) -> Value {
    let (content, wrong) = match answer {
        Ok(all) => (all, false),
        Err(e) => (vec![Content::Text(e)], true),
    };
    let content: Vec<Value> = content.into_iter().map(|c| match c {
        Content::Text(t) => json!({"type": "text", "text": t}),
        Content::Picture(p) => json!({"type": "image", "mimeType": "image/png", "data": base64(&p)}),
    }).collect();
    json!({"content": content, "isError": wrong})
}

fn base64(bytes: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        (0..4).map(move |i| if i <= c.len() { ALL[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
    }).collect()
}
