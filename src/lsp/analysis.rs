//! One look at a file: its program loaded and checked, what each name leads to, and the
//! declarations of every module it sees.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::ast::{FnDecl, ImportKind, Item, Program};
use crate::comptime::{HEAP_THRESHOLD, Target};
use crate::diag::{Diagnostic, SourceMap, Span};
use crate::loader::{self, Mode};
use crate::platform::Platform;
use crate::project::{self, Project};
use crate::typeck::{self, refs::Ref};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fn,
    Method,
    Struct,
    Enum,
    Trait,
    Field,
    Variant,
    Constant,
}

/// A declaration, found again by module, owner and name.
pub struct Decl {
    pub module: usize,
    /// The struct, enum, trait or extended type it belongs to.
    pub owner: Option<String>,
    pub name: String,
    pub kind: Kind,
    pub private: bool,
    /// A method that takes `self`.
    pub takes_self: bool,
    pub span: Span,
}

pub struct ModuleInfo {
    pub name: String,
    /// Its file in `sources`.
    pub file: Option<usize>,
    /// `import a.b as c` gives `c` → `a.b`; `from a import x as y` gives `y` → (`a`, `x`).
    pub aliases: Vec<(String, String)>,
    pub names: Vec<(String, String, String)>,
}

pub struct Analysis {
    pub sources: SourceMap,
    /// The file being looked at, in `sources`.
    pub file: usize,
    pub modules: Vec<ModuleInfo>,
    pub decls: Vec<Decl>,
    pub refs: Vec<Ref>,
    pub diagnostics: Vec<Diagnostic>,
    /// The program was loaded and checked without error.
    pub checked: bool,
}

/// Loads and checks `path` as the root of its project, with `text` and the other open
/// files in place of what is on disk.
pub fn analyze(path: &Path, text: &str, open: &HashMap<PathBuf, String>) -> Analysis {
    let mut sources = SourceMap::default();
    let file = sources.add(path.display().to_string(), text.to_string());
    let mut analysis = Analysis {
        sources: SourceMap::default(),
        file,
        modules: Vec::new(),
        decls: Vec::new(),
        refs: Vec::new(),
        diagnostics: Vec::new(),
        checked: false,
    };
    let project = open_project(path);
    let bin = path.file_stem().and_then(|s| s.to_str()).unwrap_or("main");
    match loader::load_with(file, &project, &mut sources, &Mode::Editor { open }, bin) {
        Ok(mut program) => {
            index(&program, &sources, &mut analysis);
            let target = Target { platform: Platform::host(), debug: true, heap_threshold: HEAP_THRESHOLD };
            let (result, refs) = typeck::refs::collect(|| typeck::check(&mut program, &target));
            analysis.refs = refs;
            match result {
                Ok(checked) => {
                    analysis.diagnostics = checked.warnings;
                    analysis.checked = true;
                }
                Err(error) => analysis.diagnostics.push(error),
            }
        }
        Err(error) => analysis.diagnostics.push(error),
    }
    analysis.sources = sources;
    analysis
}

fn open_project(path: &Path) -> Project {
    let dir = path.parent().unwrap_or(Path::new("."));
    project::find_root(dir)
        .and_then(|root| Project::open(&root).ok())
        .unwrap_or_else(|| Project::single_file(path))
}

fn index(program: &Program, sources: &SourceMap, analysis: &mut Analysis) {
    for (module, m) in program.modules.iter().enumerate() {
        let path = match &m.file {
            _ if module == 0 => Some(analysis.file),
            Some(path) => find_file(sources, &path.display().to_string()),
            None => find_file(sources, &format!("<stdlib>/{}.hsy", m.name)),
        };
        let mut info =
            ModuleInfo { name: m.name.clone(), file: path, aliases: Vec::new(), names: Vec::new() };
        for import in &m.imports {
            let target = import.module.join(".");
            match &import.kind {
                ImportKind::Module { alias } => {
                    let name =
                        alias.clone().unwrap_or_else(|| import.module.last().cloned().unwrap_or_default());
                    info.aliases.push((name, target));
                }
                ImportKind::Names(names) => {
                    for (name, alias) in names {
                        let shown = alias.clone().unwrap_or_else(|| name.clone());
                        info.names.push((shown, target.clone(), name.clone()));
                    }
                }
            }
        }
        analysis.modules.push(info);
        let mut decls = Vec::new();
        collect(&m.items, module, &mut decls);
        analysis.decls.extend(decls);
    }
}

fn find_file(sources: &SourceMap, path: &str) -> Option<usize> {
    (0..sources.len()).find(|&file| sources.path(file) == path)
}

fn collect(items: &[Item], module: usize, out: &mut Vec<Decl>) {
    let decl = |owner: Option<&str>, name: &str, kind, private, span| Decl {
        module,
        owner: owner.map(str::to_string),
        name: name.to_string(),
        kind,
        private,
        takes_self: false,
        span,
    };
    let method = |owner: &str, f: &FnDecl| Decl {
        takes_self: f.receiver.is_some(),
        ..decl(Some(owner), &f.name, Kind::Method, f.private, f.span)
    };
    for item in items {
        match item {
            Item::Fn(f) | Item::ComptimeFn(f) => out.push(decl(None, &f.name, Kind::Fn, f.private, f.span)),
            Item::Extern(e) => out.push(decl(None, &e.name, Kind::Fn, e.private, e.span)),
            Item::Extend(e) => out.extend(e.methods.iter().map(|f| method(&e.ty, f))),
            Item::Global(g) => out.push(decl(None, &g.name, Kind::Constant, g.private, g.span)),
            Item::Comptime(c) => out.push(decl(None, &c.name, Kind::Constant, c.private, c.span)),
            Item::Trait(t) => {
                out.push(decl(None, &t.name, Kind::Trait, t.private, t.span));
                out.extend(t.methods.iter().map(|m| method(&t.name, &m.decl)));
            }
            Item::Struct(s) => {
                out.push(decl(None, &s.name, Kind::Struct, s.private, s.span));
                for f in &s.fields {
                    out.push(decl(Some(&s.name), &f.name, Kind::Field, f.private, f.span));
                }
                out.extend(s.methods.iter().map(|f| method(&s.name, f)));
            }
            Item::Enum(e) => {
                out.push(decl(None, &e.name, Kind::Enum, e.private, e.span));
                for v in &e.variants {
                    out.push(decl(Some(&e.name), &v.name, Kind::Variant, false, v.span));
                }
                out.extend(e.methods.iter().map(|f| method(&e.name, f)));
            }
            Item::ComptimeIf(c) => {
                for (_, branch) in &c.branches {
                    collect(branch, module, out);
                }
                collect(c.otherwise.as_deref().unwrap_or_default(), module, out);
            }
            Item::ComptimeAssert(_) => {}
        }
    }
}

impl Analysis {
    pub fn module_named(&self, name: &str) -> Option<usize> {
        self.modules.iter().position(|m| m.name == name)
    }

    pub fn find(&self, module: usize, owner: Option<&str>, name: &str) -> Option<&Decl> {
        self.decls.iter().find(|d| d.module == module && d.owner.as_deref() == owner && d.name == name)
    }

    pub fn decl_at(&self, span: Span) -> Option<&Decl> {
        self.decls.iter().find(|d| d.span == span)
    }
}
