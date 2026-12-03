//! `hsy lsp`: a language server for editors, on standard input and output.
//!
//! Each open file is loaded and checked as the root of its project when it changes. Hover,
//! go to definition and completion answer from that look, or from the last one without
//! errors while the file is being typed.

mod analysis;
mod builtins;
mod complete;
mod query;
mod rpc;
mod text;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc;

use serde_json::{Value, json};

use crate::diag::{Diagnostic, Severity, Span};
use analysis::Analysis;

struct Doc {
    path: PathBuf,
    text: String,
    /// The latest look at the file, and the latest one without errors.
    now: Option<Analysis>,
    good: Option<Analysis>,
}

#[derive(Default)]
struct Server {
    docs: HashMap<String, Doc>,
    dirty: HashSet<String>,
}

pub fn run() -> Result<(), String> {
    let (send, messages) = mpsc::channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Some(message) = rpc::read(&mut input) {
            if send.send(message).is_err() {
                break;
            }
        }
    });
    let mut server = Server::default();
    while let Ok(first) = messages.recv() {
        // Whatever came in meanwhile is read first, so that typing is looked at once.
        let mut batch = vec![first];
        batch.extend(messages.try_iter());
        let mut requests = Vec::new();
        for message in batch {
            match message.get("method").and_then(Value::as_str) {
                Some("exit") => return Ok(()),
                Some(method) if message.get("id").is_none() => server.notified(method, &message["params"]),
                _ => requests.push(message),
            }
        }
        server.analyze_dirty();
        for request in requests {
            server.answer(&request);
        }
    }
    Ok(())
}

impl Server {
    fn notified(&mut self, method: &str, params: &Value) {
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default().to_string();
        match method {
            "textDocument/didOpen" => {
                let Some(path) = text::uri_to_path(&uri) else { return };
                let text = params["textDocument"]["text"].as_str().unwrap_or_default().to_string();
                self.docs.insert(uri.clone(), Doc { path, text, now: None, good: None });
                self.dirty.insert(uri);
            }
            "textDocument/didChange" => {
                let changes = params["contentChanges"].as_array();
                let latest = changes.and_then(|c| c.last()).and_then(|c| c["text"].as_str());
                if let (Some(doc), Some(text)) = (self.docs.get_mut(&uri), latest) {
                    doc.text = text.to_string();
                    self.dirty.insert(uri);
                }
            }
            // Another file may have changed on disk.
            "textDocument/didSave" => self.dirty.extend(self.docs.keys().cloned()),
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                self.dirty.remove(&uri);
                rpc::notify("textDocument/publishDiagnostics", json!({ "uri": uri, "diagnostics": [] }));
            }
            _ => {}
        }
    }

    fn analyze_dirty(&mut self) {
        let open: HashMap<PathBuf, String> =
            self.docs.values().map(|d| (d.path.clone(), d.text.clone())).collect();
        for uri in std::mem::take(&mut self.dirty) {
            let Some(doc) = self.docs.get_mut(&uri) else { continue };
            let found = analysis::analyze(&doc.path, &doc.text, &open);
            publish(&uri, &found);
            if found.checked {
                doc.good = Some(found);
                doc.now = None;
            } else {
                doc.now = Some(found);
            }
        }
    }

    fn answer(&self, request: &Value) {
        let id = &request["id"];
        let params = &request["params"];
        let result = match request["method"].as_str().unwrap_or_default() {
            "initialize" => capabilities(),
            "shutdown" => Value::Null,
            "textDocument/hover" => self.hover(params),
            "textDocument/definition" => self.definition(params),
            "textDocument/completion" => self.completion(params),
            method => {
                let error = json!({ "code": -32601, "message": format!("`{method}` is not supported") });
                return rpc::send(&json!({ "jsonrpc": "2.0", "id": id, "error": error }));
            }
        };
        rpc::reply(id, result);
    }

    /// The file and the cursor of a request, as (line, column) from 1 in characters.
    fn at(&self, params: &Value) -> Option<(&Doc, u32, u32)> {
        let doc = self.docs.get(params["textDocument"]["uri"].as_str()?)?;
        let line = params["position"]["line"].as_u64()? as u32 + 1;
        let units = params["position"]["character"].as_u64()? as u32;
        Some((doc, line, text::from_utf16(text::line(&doc.text, line), units)))
    }

    /// The latest look that knows the name at the cursor. An older look is asked at the line
    /// it had for the cursor's line, found by its text, since lines may have moved.
    fn with_hit<T>(&self, params: &Value, f: impl Fn(&Analysis, &query::Hit, u32) -> Option<T>) -> Option<T> {
        let (doc, line, col) = self.at(params)?;
        for a in [&doc.now, &doc.good].into_iter().flatten() {
            let Some(then) = text::same_line(&doc.text, a.sources.source(a.file), line) else { continue };
            if let Some(found) = query::hit_at(a, then, col).and_then(|hit| f(a, &hit, then)) {
                return Some(found);
            }
        }
        None
    }

    fn hover(&self, params: &Value) -> Value {
        match self.with_hit(params, |a, hit, _| query::hover(a, hit)) {
            Some(markdown) => json!({ "contents": { "kind": "markdown", "value": markdown } }),
            None => Value::Null,
        }
    }

    fn definition(&self, params: &Value) -> Value {
        let Some((doc, ..)) = self.at(params) else { return Value::Null };
        let found = self.with_hit(params, |a, hit, _| {
            let (path, mut span) = query::definition(a, hit)?;
            let source = a.sources.source(span.file);
            // A place in this file is given where its line is now.
            if span.file == a.file {
                span.line = text::same_line(source, &doc.text, span.line)?;
                return Some((path, range(&doc.text, span)));
            }
            Some((path, range(source, span)))
        });
        match found {
            Some((path, range)) => json!({ "uri": text::path_to_uri(&path), "range": range }),
            None => Value::Null,
        }
    }

    fn completion(&self, params: &Value) -> Value {
        let Some((doc, line, col)) = self.at(params) else { return json!([]) };
        // While a file is typed it rarely loads: the last look that loaded knows its names.
        let known = [&doc.now, &doc.good].into_iter().flatten().find(|a| !a.decls.is_empty());
        let Some(a) = known else { return json!([]) };
        let items: Vec<Value> = complete::complete(a, &doc.text, line, col)
            .into_iter()
            .map(|item| {
                let mut entry = json!({ "label": item.label, "kind": item.kind, "detail": item.detail });
                if !item.doc.is_empty() {
                    entry["documentation"] = json!({ "kind": "markdown", "value": item.doc });
                }
                entry
            })
            .collect();
        json!(items)
    }
}

fn capabilities() -> Value {
    json!({
        "capabilities": {
            "textDocumentSync": { "openClose": true, "change": 1, "save": true },
            "hoverProvider": true,
            "definitionProvider": true,
            "completionProvider": { "triggerCharacters": ["."] },
        },
        "serverInfo": { "name": "hsy", "version": env!("CARGO_PKG_VERSION") },
    })
}

/// The compiler's errors and warnings for the file; an error in another file is shown on the
/// first line.
fn publish(uri: &str, a: &Analysis) {
    let source = a.sources.source(a.file);
    let shown: Vec<Value> = a
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error || (d.severity == Severity::Warning && d.span.file == a.file))
        .map(|d| {
            let mut message = d.message.clone();
            if let Some(hint) = &d.hint {
                message += &format!("\nhint: {hint}");
            }
            let span = if d.span.file == a.file {
                d.span
            } else {
                message = format!("{}:{}: {message}", a.sources.path(d.span.file), d.span.line);
                Span::new(a.file, 1, 1)
            };
            json!({ "range": range(source, span), "severity": severity(d), "source": "hsy", "message": message })
        })
        .collect();
    rpc::notify("textDocument/publishDiagnostics", json!({ "uri": uri, "diagnostics": shown }));
}

fn severity(d: &Diagnostic) -> u32 {
    if d.severity == Severity::Error { 1 } else { 2 }
}

/// The word at a span, or its first character.
fn range(source: &str, span: Span) -> Value {
    let line_text = text::line(source, span.line);
    let length = line_text
        .chars()
        .skip(span.col.saturating_sub(1) as usize)
        .take_while(|&c| text::is_word_char(c))
        .count()
        .max(1) as u32;
    let position =
        |col| json!({ "line": span.line.saturating_sub(1), "character": text::to_utf16(line_text, col) });
    json!({ "start": position(span.col), "end": position(span.col + length) })
}
