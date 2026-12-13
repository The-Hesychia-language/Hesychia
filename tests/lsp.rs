//! `hsy lsp`, driven as an editor drives it: open a file, change it, ask about its names.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The compiler under test: this crate's, or the one `HSY_COMPILER` names, such as the
/// self-hosted compiler.
fn compiler() -> String {
    std::env::var("HSY_COMPILER").unwrap_or_else(|_| env!("CARGO_BIN_EXE_hsy").to_string())
}

const PROGRAM: &str = "\
from io import print
import fs

# A point on the plane.
managed struct Point:
    # Distance from the left.
    x: i64
    y: i64

    # The point moved by `dx`.
    method moved(self, dx: i64) -> Point:
        return Point(self.x + dx, self.y)

# Adds two numbers, then doubles them.
managed fn twice_sum(a: i64, b: i64) -> i64:
    return (a + b) * 2

managed fn main():
    p = Point(1, 2)
    q = p.moved(3)
    total = twice_sum(q.x, 4)
    words = \"a b\".split(\" \")
    print(f\"{total} {len(words)} {fs.exists(\"x\")}\")
";

struct Editor {
    server: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
    uri: String,
    /// The diagnostics last published.
    diagnostics: Vec<Value>,
}

impl Editor {
    fn open(text: &str) -> Editor {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tmp/lsp");
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("main.hsy");
        std::fs::write(&path, text).expect("written");
        let mut child = Command::new(compiler())
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("hsy lsp starts");
        let uri = format!("file://{}", path.display().to_string().replace('\\', "/"));
        let mut editor = Editor {
            input: child.stdin.take().expect("stdin"),
            output: BufReader::new(child.stdout.take().expect("stdout")),
            server: child,
            next: 0,
            uri,
            diagnostics: Vec::new(),
        };
        editor.request("initialize", json!({ "capabilities": {} }));
        let document = json!({ "uri": editor.uri, "languageId": "hesychia", "version": 1, "text": text });
        editor.notify("textDocument/didOpen", json!({ "textDocument": document }));
        editor
    }

    fn send(&mut self, message: Value) {
        let body = message.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("sent");
        self.input.flush().expect("sent");
    }

    fn receive(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.output.read_line(&mut line).expect("a header");
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("Content-Length:") {
                length = n.trim().parse().expect("a length");
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).expect("a body");
        serde_json::from_slice(&body).expect("JSON")
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let message = self.receive();
            if message["id"] == id {
                return message["result"].clone();
            }
            if message["method"] == "textDocument/publishDiagnostics" {
                self.diagnostics = message["params"]["diagnostics"].as_array().cloned().unwrap_or_default();
            }
        }
    }

    /// Asks `method` where `marker` first starts on line `line` (from 0).
    fn at(&mut self, method: &str, line: u64, marker: &str) -> Value {
        let text = PROGRAM.lines().nth(line as usize).expect("a line");
        let character = text.find(marker).expect("the marker is on the line");
        let params = json!({ "textDocument": { "uri": self.uri }, "position": { "line": line, "character": character } });
        self.request(method, params)
    }

    fn hover(&mut self, line: u64, marker: &str) -> String {
        let result = self.at("textDocument/hover", line, marker);
        result["contents"]["value"].as_str().unwrap_or_default().to_string()
    }

    fn change(&mut self, text: &str) {
        let params = json!({ "textDocument": { "uri": self.uri, "version": 2 }, "contentChanges": [{ "text": text }] });
        self.notify("textDocument/didChange", params);
    }
}

#[test]
fn hover_shows_declarations_their_comments_and_types() {
    let mut editor = Editor::open(PROGRAM);
    let moved = editor.hover(19, "moved");
    assert!(moved.contains("method moved(self, dx: i64) -> Point"), "{moved}");
    assert!(moved.contains("The point moved by `dx`."), "{moved}");
    let sum = editor.hover(20, "twice_sum");
    assert!(sum.contains("Adds two numbers, then doubles them."), "{sum}");
    assert!(editor.hover(20, "x,").contains("Distance from the left."));
    assert!(editor.hover(18, "p =").contains("p: Point"));
    assert!(editor.hover(4, "Point").contains("x: i64"));
    assert!(editor.hover(21, "split").contains("method split"));
    assert!(editor.hover(22, "exists").contains("from `fs`"));
    assert!(editor.hover(22, "print").contains("Writes `value`"));
    assert!(editor.hover(22, "len").contains("The number of items"));
    assert!(editor.diagnostics.is_empty(), "{:?}", editor.diagnostics);
}

#[test]
fn definition_leads_to_the_declaration() {
    let mut editor = Editor::open(PROGRAM);
    let found = editor.at("textDocument/definition", 20, "twice_sum");
    assert_eq!(found["range"]["start"]["line"], 14);
    let stdlib = editor.at("textDocument/definition", 21, "split");
    assert!(stdlib["uri"].as_str().unwrap_or_default().ends_with("prelude.hsy"), "{stdlib}");
}

#[test]
fn errors_are_published() {
    let mut editor = Editor::open(PROGRAM);
    editor.change(&PROGRAM.replace("twice_sum(q.x, 4)", "twice_sum(q.x)"));
    editor.request("shutdown", Value::Null);
    let message = editor.diagnostics.first().map(|d| d["message"].to_string()).unwrap_or_default();
    assert!(message.contains("twice_sum"), "{:?}", editor.diagnostics);
    assert_eq!(editor.diagnostics[0]["range"]["start"]["line"], 20);
}

#[test]
fn completion_works_while_the_line_is_typed() {
    let mut editor = Editor::open(PROGRAM);
    // The file was looked at once as it opened, as an editor leaves time for.
    editor.hover(18, "p =");
    let typing = PROGRAM.replace("    q = p.moved(3)\n", "    q = p.moved(3)\n    p.\n");
    editor.change(&typing);
    let params = json!({ "textDocument": { "uri": editor.uri }, "position": { "line": 20, "character": 6 } });
    let items = editor.request("textDocument/completion", params);
    let labels: Vec<&str> =
        items.as_array().into_iter().flatten().filter_map(|i| i["label"].as_str()).collect();
    assert!(labels.contains(&"moved") && labels.contains(&"x"), "{labels:?}");
    // The lines below the new one moved: hover still finds them.
    let params =
        json!({ "textDocument": { "uri": editor.uri }, "position": { "line": 21, "character": 13 } });
    let hover = editor.request("textDocument/hover", params);
    assert!(hover.to_string().contains("twice_sum"), "{hover}");
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.notify("exit", Value::Null);
        let _ = self.server.wait();
    }
}
