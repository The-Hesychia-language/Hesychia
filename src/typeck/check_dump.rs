//! What the type checker says of a program, as text, in the format `selfhost/src/check.hsy`
//! writes: its warnings, then `ok`, or the error that stops it.

use std::path::Path;

use super::names_dump::error;
use crate::comptime::{HEAP_THRESHOLD, Target};
use crate::diag::SourceMap;
use crate::loader::{self, Mode};
use crate::platform::Platform;
use crate::project::Project;

/// The checker's verdict on the program whose main file is `path`, a lone file.
pub fn dump(path: &Path) -> String {
    on_big_stack(path, None)
}

/// As `dump`, but a program that checks is written by `show` after its warnings, in place of
/// `ok`: the checked program as code generation reads it.
pub fn checked(path: &Path, show: fn(&crate::ast::Program) -> String) -> String {
    on_big_stack(path, Some(show))
}

/// The C code of the release (or debug) build of the program whose main file is `path`, or
/// `error` when it does not load or check.
pub fn c_code(path: &Path, debug: bool) -> String {
    on_big_stack_c(path, debug, Platform::host())
}

/// The C code of the release build for `platform`.
pub fn c_code_for(path: &Path, platform: Platform) -> String {
    on_big_stack_c(path, false, platform)
}

/// What each name leads to, as `hsy lsp` records it while checking: one line per name, sorted
/// and once each, with files by path. `error` ends the list when the program does not load or check.
pub fn refs(path: &Path) -> String {
    let path = path.to_path_buf();
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || refs_of(&path))
        .expect("a thread")
        .join()
        .expect("the refs")
}

fn refs_of(path: &Path) -> String {
    use super::refs::Target as T;
    let Ok(text) = std::fs::read_to_string(path) else { return "error\n".into() };
    let bin = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let mut sources = SourceMap::default();
    let main = sources.add(path.display().to_string(), text);
    let project = Project::single_file(path);
    let Ok(mut program) = loader::load_with(main, &project, &mut sources, &Mode::Build { test: None }, bin) else {
        return "error\n".into();
    };
    let target = Target { platform: Platform::host(), debug: true, heap_threshold: HEAP_THRESHOLD };
    let (result, refs) = super::refs::collect(|| super::check(&mut program, &target));
    let at = |s: crate::diag::Span| format!("{}:{}:{}", sources.path(s.file), s.line, s.col);
    let mut lines: Vec<String> = refs
        .iter()
        .map(|r| {
            let target = match &r.target {
                T::Local { decl, ty } => format!("local {} {ty}", at(*decl)),
                T::Decl(span) => format!("decl {}", at(*span)),
                T::Item { module, owner, name } => {
                    format!("item {module} {} {name}", owner.as_deref().unwrap_or("-"))
                }
                T::Module(module) => format!("module {module}"),
                T::Builtin(key) => format!("builtin {key}"),
            };
            format!("{} {} -> {target}\n", at(r.at), r.name)
        })
        .collect();
    lines.sort();
    lines.dedup();
    let mut out = lines.concat();
    if result.is_err() {
        out += "error\n";
    }
    out
}

fn on_big_stack_c(path: &Path, debug: bool, platform: Platform) -> String {
    let path = path.to_path_buf();
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || build_c(&path, debug, platform))
        .expect("a thread")
        .join()
        .expect("the C code")
}

fn build_c(path: &Path, debug: bool, platform: Platform) -> String {
    let Ok(text) = std::fs::read_to_string(path) else { return "error\n".into() };
    let bin = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let mut sources = SourceMap::default();
    let main = sources.add(path.display().to_string(), text);
    let project = Project::single_file(path);
    let Ok(mut program) = loader::load_with(main, &project, &mut sources, &Mode::Build { test: None }, bin) else {
        return "error\n".into();
    };
    let target = Target { platform, debug, heap_threshold: HEAP_THRESHOLD };
    match super::check(&mut program, &target) {
        Ok(checked) => {
            let file_names = (0..sources.len()).map(|file| sources.path(file).to_string()).collect();
            let options = crate::codegen::Options { debug, file_names, test: None };
            crate::codegen::generate(&program, &checked, &options)
        }
        Err(_) => "error\n".into(),
    }
}

fn on_big_stack(path: &Path, show: Option<fn(&crate::ast::Program) -> String>) -> String {
    let path = path.to_path_buf();
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || verdict(&path, show))
        .expect("a thread")
        .join()
        .expect("the check dump")
}

fn verdict(path: &Path, show: Option<fn(&crate::ast::Program) -> String>) -> String {
    let Ok(text) = std::fs::read_to_string(path) else { return "error the file is not UTF-8 text\n".into() };
    let bin = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    let mut sources = SourceMap::default();
    let main = sources.add(path.display().to_string(), text);
    let project = Project::single_file(path);
    let mut program = match loader::load_with(main, &project, &mut sources, &Mode::Build { test: None }, bin)
    {
        Ok(program) => program,
        Err(diag) => return error(&diag, &sources),
    };
    let target = Target { platform: Platform::host(), debug: true, heap_threshold: HEAP_THRESHOLD };
    match super::check(&mut program, &target) {
        Ok(checked) => {
            let mut out = String::new();
            for w in &checked.warnings {
                out += &format!("warning{}", error(w, &sources).trim_start_matches("error"));
            }
            match show {
                Some(show) => out + &show(&program),
                None => out + "ok\n",
            }
        }
        Err(diag) => without_system(&error(&diag, &sources)),
    }
}

/// A file that cannot be read is named, and why is left out: each system words it its own way.
fn without_system(text: &str) -> String {
    let Some(at) = text.find("cannot read `") else { return text.to_string() };
    let rest = &text[at..];
    let Some(end) = rest.find("`: ") else { return text.to_string() };
    let line_end = rest.find('\n').unwrap_or(rest.len());
    format!("{}{}{}", &text[..at], &rest[..end + 1], &rest[line_end..])
}
