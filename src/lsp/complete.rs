//! Completion: the members after `name.`, or the names known where the cursor is.

use std::collections::HashSet;

use super::analysis::{Analysis, Decl, Kind};
use super::{builtins, text};
use crate::typeck::refs::Target;

const KEYWORDS: &[&str] = &[
    "managed", "manual", "fn", "method", "struct", "enum", "trait", "extern", "priv", "const", "mut",
    "owned", "self", "if", "elif", "else", "while", "for", "in", "break", "continue", "return", "match",
    "case", "pass", "with", "as", "raise", "raises", "try", "except", "check", "lambda", "and", "or", "not",
    "is", "None", "True", "False", "import", "from", "comptime", "asm", "parallel", "select",
];

pub struct Item {
    pub label: String,
    /// The protocol's `CompletionItemKind`.
    pub kind: u32,
    pub detail: String,
    pub doc: String,
}

/// What may be written at `line`/`col` (from 1, in characters) of `now`, the text in the
/// editor, from what `a` knows of the file.
pub fn complete(a: &Analysis, now: &str, line: u32, col: u32) -> Vec<Item> {
    let chars: Vec<char> = text::line(now, line).chars().collect();
    let mut start = (col as usize).saturating_sub(1).min(chars.len());
    while start > 0 && text::is_word_char(chars[start - 1]) {
        start -= 1;
    }
    let mut items = if start > 0 && chars[start - 1] == '.' {
        let then = text::same_line(now, a.sources.source(a.file), line);
        match receiver(&chars[..start - 1]) {
            Some((at, name, called)) => members(a, &name, then.map(|l| (l, at)), called, line),
            None => Vec::new(),
        }
    } else {
        names(a, line)
    };
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.label.clone()));
    items
}

/// The name before a `.`, with its column, and whether it is called: `p` in `p.`, `strip`
/// in `s.strip().`.
fn receiver(before: &[char]) -> Option<(u32, String, bool)> {
    let mut end = before.len();
    let called = before.last() == Some(&')');
    if called {
        let mut depth = 0;
        while end > 0 {
            end -= 1;
            match before[end] {
                ')' => depth += 1,
                '(' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
    }
    let mut start = end;
    while start > 0 && text::is_word_char(before[start - 1]) {
        start -= 1;
    }
    (start < end).then(|| (start as u32 + 1, before[start..end].iter().collect(), called))
}

/// After `receiver.`: what a module exports, what a type offers, or what a value has.
/// `at` is where the receiver is in the analysed file, when its line is still there.
fn members(a: &Analysis, receiver: &str, at: Option<(u32, u32)>, called: bool, line: u32) -> Vec<Item> {
    if !called && let Some(module) = alias(a, receiver) {
        let exported = a.decls.iter().filter(|d| d.module == module && d.owner.is_none() && !d.private);
        return exported.map(|d| item(a, d)).collect();
    }
    if !called && a.decls.iter().any(|d| d.owner.is_none() && d.name == receiver && is_type(d)) {
        let statics = a.decls.iter().filter(|d| {
            d.owner.as_deref() == Some(receiver)
                && (d.kind == Kind::Variant || (d.kind == Kind::Method && !d.takes_self))
        });
        return statics.map(|d| item(a, d)).collect();
    }
    let ty = at.and_then(|(line, col)| type_at(a, receiver, line, col, called));
    let Some(ty) = ty.or_else(|| local_type(a, receiver, line).filter(|_| !called)) else {
        return Vec::new();
    };
    let base = base_type(&ty);
    let mut items: Vec<Item> = a
        .decls
        .iter()
        .filter(|d| d.owner.as_deref() == Some(base.as_str()) && (d.kind == Kind::Field || d.takes_self))
        .map(|d| item(a, d))
        .collect();
    items.extend(builtins::methods(&base).map(|(name, sig, doc)| Item {
        label: name.to_string(),
        kind: 2,
        detail: sig.to_string(),
        doc: doc.to_string(),
    }));
    items
}

/// The type of what the checker found at a place: a variable, a field, or what a call gives.
fn type_at(a: &Analysis, name: &str, line: u32, col: u32, called: bool) -> Option<String> {
    let source = a.sources.source(a.file);
    let found = a.refs.iter().rev().find(|r| {
        r.at.file == a.file
            && r.at.line == line
            && r.name == name
            && text::find_word(text::line(source, line), name, r.at.col) == Some(col)
    })?;
    let decl = match &found.target {
        Target::Local { ty, .. } => return (!called).then(|| ty.clone()),
        Target::Builtin(key) => return builtins::find(key).and_then(|(sig, _)| returned(sig)),
        Target::Decl(span) => a.decl_at(*span)?,
        Target::Item { module, owner, name } => a.find(*module, owner.as_deref(), name)?,
        Target::Module(_) => return None,
    };
    let shown = text::declaration(a.sources.source(decl.span.file), decl.span.line);
    match decl.kind {
        Kind::Struct | Kind::Enum => Some(decl.name.clone()),
        Kind::Field => {
            shown.split_once(':').map(|(_, ty)| ty.split('=').next().unwrap_or(ty).trim().to_string())
        }
        _ if called => {
            returned(&shown).map(|ty| if ty == "Self" { decl.owner.clone().unwrap_or(ty) } else { ty })
        }
        _ => None,
    }
}

/// `fn f(x: i32) -> str raises E` → `str`.
fn returned(signature: &str) -> Option<String> {
    let (_, ty) = signature.rsplit_once("->")?;
    Some(ty.split(" raises").next().unwrap_or(ty).trim().to_string())
}

/// The module an `import` names `name` in the file.
fn alias(a: &Analysis, name: &str) -> Option<usize> {
    let (_, full) = a.modules.first()?.aliases.iter().find(|(alias, _)| alias == name)?;
    a.module_named(full)
}

fn is_type(d: &Decl) -> bool {
    matches!(d.kind, Kind::Struct | Kind::Enum)
}

/// The type of the variable `name` declared last before `line` in the file.
fn local_type(a: &Analysis, name: &str, line: u32) -> Option<String> {
    a.refs
        .iter()
        .filter(|r| r.name == name && r.at.file == a.file)
        .filter_map(|r| match &r.target {
            Target::Local { decl, ty } if decl.line <= line => Some((decl.line, ty.clone())),
            _ => None,
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, ty)| ty)
}

/// `&mut vector[i32]` → `vector`, `heap[Point]` → `Point`.
fn base_type(ty: &str) -> String {
    let mut ty = ty.trim_start_matches('&').trim_start_matches("mut ").trim();
    if let Some(inner) = ty.strip_prefix("heap[").and_then(|t| t.strip_suffix(']')) {
        ty = inner;
    }
    ty.split('[').next().unwrap_or(ty).to_string()
}

/// The names known in the file at `line`: its variables, declarations and imports, the
/// prelude, the built-ins and the keywords.
fn names(a: &Analysis, line: u32) -> Vec<Item> {
    let mut items = locals(a, line);
    let root = a.decls.iter().filter(|d| d.module == 0 && d.owner.is_none());
    items.extend(root.map(|d| item(a, d)));
    if let Some(info) = a.modules.first() {
        for (shown, module, name) in &info.names {
            let found = a.module_named(module).and_then(|m| a.find(m, None, name));
            if let Some(decl) = found {
                items.push(Item { label: shown.clone(), ..item(a, decl) });
            }
        }
        for (alias, module) in &info.aliases {
            items.push(Item {
                label: alias.clone(),
                kind: 9,
                detail: format!("import {module}"),
                doc: String::new(),
            });
        }
    }
    if let Some(prelude) = a.module_named(crate::stdlib::PRELUDE) {
        let public = a.decls.iter().filter(|d| d.module == prelude && d.owner.is_none() && !d.private);
        items.extend(public.map(|d| item(a, d)));
    }
    items.extend(builtins::functions().map(|(name, sig, doc)| Item {
        label: name.to_string(),
        kind: 3,
        detail: sig.to_string(),
        doc: doc.to_string(),
    }));
    items.extend(KEYWORDS.iter().map(|k| Item {
        label: k.to_string(),
        kind: 14,
        detail: String::new(),
        doc: String::new(),
    }));
    items
}

/// The variables declared in the function around `line`, before it.
fn locals(a: &Analysis, line: u32) -> Vec<Item> {
    let start = a
        .decls
        .iter()
        .filter(|d| d.span.file == a.file && matches!(d.kind, Kind::Fn | Kind::Method) && d.span.line <= line)
        .map(|d| d.span.line)
        .max()
        .unwrap_or(1);
    let mut found: Vec<Item> = Vec::new();
    for r in a.refs.iter().rev() {
        if let Target::Local { decl, ty } = &r.target
            && decl.file == a.file
            && (start..=line).contains(&decl.line)
            && !found.iter().any(|i| i.label == r.name)
        {
            found.push(Item { label: r.name.clone(), kind: 6, detail: ty.clone(), doc: String::new() });
        }
    }
    found
}

fn item(a: &Analysis, d: &Decl) -> Item {
    let source = a.sources.source(d.span.file);
    let kind = match d.kind {
        Kind::Fn => 3,
        Kind::Method => 2,
        Kind::Struct => 22,
        Kind::Enum => 13,
        Kind::Trait => 8,
        Kind::Field => 5,
        Kind::Variant => 20,
        Kind::Constant => 21,
    };
    let detail = text::declaration(source, d.span.line);
    let detail = detail.lines().find(|l| !l.starts_with('@')).unwrap_or("").trim().to_string();
    Item { label: d.name.clone(), kind, detail, doc: text::doc_above(source, d.span.line) }
}

#[cfg(test)]
mod tests {
    use super::{base_type, receiver, returned};

    #[test]
    fn receivers() {
        let chars: Vec<char> = "x = s.strip().lower()".chars().collect();
        assert_eq!(receiver(&chars), Some((15, "lower".into(), true)));
        assert_eq!(receiver(&chars[..5]), Some((5, "s".into(), false)));
        assert_eq!(returned("fn f(a: i32) -> vector[str] raises E"), Some("vector[str]".into()));
    }

    #[test]
    fn base_types() {
        assert_eq!(base_type("&mut vector[i32]"), "vector");
        assert_eq!(base_type("heap[Point]"), "Point");
        assert_eq!(base_type("str"), "str");
    }
}
