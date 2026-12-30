//! `OpenGUITestMcp.exe`: a bridge between an agent of AI, that speaks the Model Context Protocol by the standard input and output, and OpenGUITest Studio, that does everything.
//! It knows nothing of the suites nor of the tools: it asks Studio which ones there are, and takes each call to it.

// The program is called as the product.
#![allow(non_snake_case)]

mod studio;

use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// Those that are known to work, the last one first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const BROKEN: i32 = -32700;
const INVALID: i32 = -32600;
const NO_METHOD: i32 = -32601;

/// Who does what is asked for.
trait Studio {
    /// What an agent has to know, and the tools. It does not open anything.
    fn about(&mut self) -> Result<Value, String>;
    /// Does something, and gives its result as the protocol has it.
    fn call(&mut self, name: &str, given: &Value) -> Result<Value, String>;
}

/// The answer to a message. Nothing for a notification, or for an answer.
fn answer(studio: &mut dyn Studio, line: &str) -> Option<Value> {
    let error = |id: &Value, code: i32, text: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}}));
    let message: Value = match serde_json::from_str(line) {
        Ok(m) => m,
        Err(e) => return error(&Value::Null, BROKEN, e.to_string()),
    };
    if !message.is_object() {
        return error(&Value::Null, INVALID, "one message in each line".into());
    }
    let id = message.get("id")?.clone();
    let method = message.get("method")?.as_str().unwrap_or("").to_string();
    let given = &message["params"];
    let result = match method.as_str() {
        "initialize" => {
            let asked = given["protocolVersion"].as_str().unwrap_or("");
            // Without Studio, the agent is told why, and not only that the server does not work.
            let instructions = studio.about().map_or_else(|e| json!(e), |a| a["instructions"].clone());
            json!({
                "protocolVersion": VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "openguitest", "title": "OpenGUITest", "version": env!("OPENGUITEST_VERSION")},
                "instructions": instructions,
            })
        }
        "ping" => json!({}),
        "tools/list" => match studio.about() {
            Ok(a) => json!({"tools": a["tools"]}),
            Err(e) => return error(&id, INVALID, e),
        },
        // What goes wrong is read by the agent, that can tell it.
        "tools/call" => studio.call(given["name"].as_str().unwrap_or(""), &given["arguments"]).unwrap_or_else(|e| json!({"content": [{"type": "text", "text": e}], "isError": true})),
        _ => return error(&id, NO_METHOD, format!("{method} is not known")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Answers until the input ends. Studio, and what it is doing, go on.
fn serve(studio: &mut dyn Studio, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.split(b'\n') {
        let line = line?;
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(a) = answer(studio, &line) {
            output.write_all(format!("{a}\n").as_bytes())?;
            output.flush()?;
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    // With --version nothing is done: build.ps1 calls it so that the antivirus of Windows looks at the new program before anybody waits for it.
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--version") => return std::process::ExitCode::SUCCESS,
        Some(other) => {
            eprintln!("{other} is not understood: it does not take anything. What an agent can do is chosen in the settings of OpenGUITest Studio, in Agents");
            return std::process::ExitCode::from(2);
        }
    }
    match serve(&mut studio::Real::default(), std::io::stdin().lock(), std::io::stdout().lock()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::from(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct False(Vec<String>);

    impl Studio for False {
        fn about(&mut self) -> Result<Value, String> {
            Ok(json!({"instructions": "Begin.", "tools": [{"name": "read"}]}))
        }
        fn call(&mut self, name: &str, given: &Value) -> Result<Value, String> {
            self.0.push(format!("{name} {given}"));
            if name == "read" { Ok(json!({"content": [], "isError": false})) } else { Err("Studio is closed".into()) }
        }
    }

    #[test]
    fn each_message_goes_to_its_place() {
        let mut studio = False(vec![]);
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"x","version":"1"}}}"#, "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, "\r\n\n",
            r#"{"jsonrpc":"2.0","id":"a","method":"tools/list"}"#, "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"resources/list"}"#, "\n",
            "not json\n[]\n",
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"read","arguments":{"test":"ñ"}}}"#, "\n",
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"other"}}"#,
        );
        let mut out = vec![];
        serve(&mut studio, input.as_bytes(), &mut out).unwrap();
        let all: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(all.len(), 7);
        assert_eq!((&all[0]["id"], &all[0]["result"]["protocolVersion"], &all[0]["result"]["instructions"]), (&json!(1), &json!("2025-06-18"), &json!("Begin.")));
        assert_eq!((&all[1]["id"], &all[1]["result"]["tools"][0]["name"]), (&json!("a"), &json!("read")));
        assert_eq!(all[2..5].iter().map(|a| a["error"]["code"].as_i64().unwrap()).collect::<Vec<_>>(), [-32601, -32700, -32600]);
        assert_eq!((&all[5]["result"]["isError"], &all[6]["result"]["isError"]), (&json!(false), &json!(true)));
        assert_eq!(studio.0, [r#"read {"test":"ñ"}"#, "other null"]);
        // A version that is not known is answered with the last one of here.
        assert_eq!(answer(&mut studio, r#"{"id":1,"method":"initialize","params":{"protocolVersion":"3000-01-01"}}"#).unwrap()["result"]["protocolVersion"], VERSIONS[0]);
    }
}
