//! The loader's module graph as text, in the format `selfhost/src/load.hsy` writes: each
//! module, its resolved imports and its declarations, or the error that stops the loading.

use std::path::Path;

use crate::ast::{ImportKind, Item, Module};
use crate::diag::{Diagnostic, SourceMap};
use crate::loader::{self, Mode};
use crate::project::Project;

/// The graph of the program whose main file is `path`, a lone file.
pub fn dump(path: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(path) else { return "error the file is not UTF-8 text\n".into() };
    let mut sources = SourceMap::default();
    let main = sources.add(path.display().to_string(), text);
    let project = Project::single_file(path);
    match loader::graph(main, &project, &mut sources, &Mode::Build { test: None }) {
        Ok(graph) => graph.modules.iter().map(module).collect(),
        Err(diag) => error(&diag, &sources),
    }
}

pub(super) fn error(diag: &Diagnostic, sources: &SourceMap) -> String {
    let mut out = format!(
        "error {} {}:{} {}\n",
        sources.path(diag.span.file),
        diag.span.line,
        diag.span.col,
        diag.message
    );
    if let Some(hint) = &diag.hint {
        out += &format!("hint {hint}\n");
    }
    out
}

pub(super) fn module(m: &Module) -> String {
    let place = m.file.as_ref().map_or_else(|| " stdlib".to_string(), |f| format!(" {}", f.display()));
    let mut out = format!("module {}{place}\n", m.name);
    for import in &m.imports {
        let path = import.module.join(".");
        let at = format!("{}:{}", import.span.line, import.span.col);
        match &import.kind {
            ImportKind::Module { alias } => {
                let alias = alias.as_ref().map(|a| format!(" as {a}")).unwrap_or_default();
                out += &format!("  import {at} {path}{alias}\n");
            }
            ImportKind::Names(names) => {
                out += &format!("  from {at} {path}\n");
                for (name, alias) in names {
                    let alias = alias.as_ref().map(|a| format!(" as {a}")).unwrap_or_default();
                    out += &format!("    name {name}{alias}\n");
                }
            }
        }
    }
    for item in &m.items {
        out += &format!("  {}\n", item_line(item));
    }
    out
}

fn item_line(item: &Item) -> String {
    match item {
        Item::Fn(f) => format!("fn {}", f.name),
        Item::Extend(e) => format!("extend {}", e.ty),
        Item::Global(g) => format!("global {}", g.name),
        Item::Trait(t) => format!("trait {}", t.name),
        Item::Struct(s) => format!("struct {}", s.name),
        Item::Enum(e) => format!("enum {}", e.name),
        Item::Extern(e) => format!("extern {}", e.name),
        Item::Comptime(c) => format!("comptime {}", c.name),
        Item::ComptimeFn(f) => format!("comptime-fn {}", f.name),
        Item::ComptimeIf(_) => "comptime-if".into(),
        Item::ComptimeAssert(_) => "comptime-assert".into(),
    }
}
