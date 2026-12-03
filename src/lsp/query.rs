//! Hover and go to definition: what the name under the cursor is, and where it is declared.

use std::path::PathBuf;

use super::analysis::{Analysis, Decl, Kind};
use super::{builtins, text};
use crate::diag::Span;
use crate::typeck::refs::{Ref, Target};

/// What the cursor is on.
pub enum Hit<'a> {
    Use(&'a Ref),
    Declared(&'a Decl),
}

/// The name at `line`/`col` (from 1, in characters) of the analysed file.
pub fn hit_at(a: &Analysis, line: u32, col: u32) -> Option<Hit<'_>> {
    let source = a.sources.source(a.file);
    let line_text = text::line(source, line);
    let covers = |start: u32, name: &str| start <= col && col < start + name.chars().count() as u32;
    // The last record wins: a `managed` body checked again knows its variables' final types.
    let used = a.refs.iter().rev().find(|r| {
        r.at.file == a.file
            && r.at.line == line
            && text::find_word(line_text, &r.name, r.at.col).is_some_and(|start| covers(start, &r.name))
    });
    if let Some(r) = used {
        return Some(Hit::Use(r));
    }
    a.decls
        .iter()
        .find(|d| {
            d.span.file == a.file
                && d.span.line == line
                && text::find_word(line_text, &d.name, 1).is_some_and(|start| covers(start, &d.name))
        })
        .map(Hit::Declared)
}

/// Markdown for the hover: the declaration, then its comment.
pub fn hover(a: &Analysis, hit: &Hit) -> Option<String> {
    match hit {
        Hit::Declared(decl) => Some(describe(a, decl)),
        Hit::Use(r) => match &r.target {
            Target::Local { ty, .. } => Some(code(&format!("{}: {ty}", r.name))),
            Target::Decl(span) => a.decl_at(*span).map(|d| describe(a, d)),
            Target::Item { module, owner, name } => {
                a.find(*module, owner.as_deref(), name).map(|d| describe(a, d))
            }
            Target::Module(module) => Some(describe_module(a, *module)),
            Target::Builtin(key) => builtins::find(key).map(|(sig, doc)| format!("{}\n{doc}", code(sig))),
        },
    }
}

fn code(text: &str) -> String {
    format!("```hesychia\n{text}\n```")
}

fn describe(a: &Analysis, decl: &Decl) -> String {
    let source = a.sources.source(decl.span.file);
    let mut shown = text::declaration(source, decl.span.line);
    if matches!(decl.kind, Kind::Struct | Kind::Enum) {
        shown += ":";
        for member in a.decls.iter().filter(|d| members_of(d, decl)) {
            shown += &format!("\n    {}", text::declaration(source, member.span.line));
        }
    }
    let mut out = code(&shown);
    let doc = text::doc_above(source, decl.span.line);
    if !doc.is_empty() {
        out += &format!("\n{doc}");
    }
    let place = match (&decl.owner, a.modules[decl.module].name.as_str()) {
        (Some(owner), _) if matches!(decl.kind, Kind::Field | Kind::Variant) => format!("in `{owner}`"),
        (_, "main" | "prelude") => String::new(),
        (_, module) => format!("from `{module}`"),
    };
    if !place.is_empty() {
        out += &format!("\n\n*{place}*");
    }
    out
}

/// The fields or cases shown with a type: its private fields only inside the file.
fn members_of(member: &Decl, decl: &Decl) -> bool {
    member.module == decl.module
        && (!member.private || member.module == 0)
        && member.owner.as_deref() == Some(decl.name.as_str())
        && matches!(member.kind, Kind::Field | Kind::Variant)
}

/// A module: its name and the comment opening its file.
fn describe_module(a: &Analysis, module: usize) -> String {
    let info = &a.modules[module];
    let mut out = code(&format!("import {}", info.name));
    if let Some(file) = info.file {
        let doc = leading_comment(a.sources.source(file));
        if !doc.is_empty() {
            out += &format!("\n{doc}");
        }
    }
    out
}

/// The comment lines that open a file, when a blank line ends them: otherwise they are the
/// comment of the first declaration.
fn leading_comment(source: &str) -> String {
    let lines: Vec<&str> = source.lines().take_while(|l| l.starts_with('#')).collect();
    let next = source.lines().nth(lines.len());
    if next.is_some_and(|l| !l.trim().is_empty()) {
        return String::new();
    }
    let lines: Vec<&str> = lines.iter().map(|l| l.trim_start_matches('#').trim_start()).collect();
    lines.join("\n")
}

/// Where the name is declared: a file and a position, from 1.
pub fn definition(a: &Analysis, hit: &Hit) -> Option<(PathBuf, Span)> {
    let span = match hit {
        Hit::Declared(decl) => decl.span,
        Hit::Use(r) => match &r.target {
            Target::Local { decl, .. } => *decl,
            Target::Decl(span) => *span,
            Target::Item { module, owner, name } => a.find(*module, owner.as_deref(), name)?.span,
            Target::Module(module) => crate::diag::Span::new(a.modules[*module].file?, 1, 1),
            Target::Builtin(_) => return None,
        },
    };
    Some((file_on_disk(a, span.file)?, span))
}

/// A file of the standard library is written to a folder of its own the first time, so that
/// the editor can open it.
fn file_on_disk(a: &Analysis, file: usize) -> Option<PathBuf> {
    let path = a.sources.path(file);
    let Some(module) = path.strip_prefix("<stdlib>/").and_then(|p| p.strip_suffix(".hsy")) else {
        return Some(PathBuf::from(path));
    };
    let dir = std::env::temp_dir().join(format!("hsy-{}-stdlib", env!("CARGO_PKG_VERSION")));
    let target = dir.join(format!("{}.hsy", module.replace('.', "/")));
    let source = a.sources.source(file);
    if std::fs::read_to_string(&target).ok().as_deref() != Some(source) {
        std::fs::create_dir_all(target.parent()?).ok()?;
        std::fs::write(&target, source).ok()?;
    }
    Some(target)
}
