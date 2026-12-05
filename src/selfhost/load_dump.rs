//! What the loader gives, as text, in the format `selfhost/src/load.hsy` writes: each module,
//! its resolved imports and its declarations (a type of the program with traits in full, for the
//! methods `@derive` adds), then the program's files; or the error that stops the loading.

use std::path::Path;

use crate::ast::{ImportKind, Item, Module};
use crate::diag::{Diagnostic, SourceMap};
use crate::loader::{self, Mode};
use crate::project::Project;

use super::parse_dump;

/// The program whose main file is `path`, a lone file.
pub fn dump(path: &Path) -> String {
    let Ok(text) = std::fs::read_to_string(path) else { return "error the file is not UTF-8 text\n".into() };
    let bin = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    program(&Project::single_file(path), path, text, bin)
}

/// The program `project` builds as `bin`, from its main file at `path`, which holds `text`.
pub(super) fn program(project: &Project, path: &Path, text: String, bin: &str) -> String {
    let mut sources = SourceMap::default();
    let main = sources.add(path.display().to_string(), text);
    match loader::load_with(main, project, &mut sources, &Mode::Build { test: None }, bin) {
        Ok(program) => {
            let mut out: String = program.modules.iter().map(module).collect();
            let mut files: Vec<&(String, Vec<u8>)> = program.files.iter().collect();
            files.sort_by(|a, b| a.0.cmp(&b.0));
            for (key, bytes) in files {
                out += &file(key, bytes);
            }
            out
        }
        Err(diag) => error(&diag, &sources),
    }
}

/// A file of the program: its path in a copy, size and FNV-1a hash, and a manifest's text.
fn file(key: &str, bytes: &[u8]) -> String {
    let hash = bytes
        .iter()
        .fold(14_695_981_039_346_656_037_u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(1_099_511_628_211));
    let mut out = format!("file {key} {} {hash:x}\n", bytes.len());
    if key.ends_with("hesychia.toml")
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        for line in text.split('\n') {
            out += &format!("  | {line}\n");
        }
    }
    out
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
    if let Some(key) = &m.key {
        out += &format!("  key {key}\n");
    }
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
        let traits = match item {
            Item::Struct(s) => !s.traits.is_empty(),
            Item::Enum(e) => !e.traits.is_empty(),
            _ => false,
        };
        if !m.stdlib && traits {
            out += &parse_dump::item_lines(item, 2);
        }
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
