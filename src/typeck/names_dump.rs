//! The program's top-level names once resolved, as text, in the format `selfhost/src/names.hsy`
//! writes: each module's names and a digest of what it sees (in full for the main module), then
//! the tables of constants, globals, types, templates, traits, `comptime fn`s and methods.

use std::path::Path;

use super::resolve::{self, Symbol, Tables};
use crate::comptime::{HEAP_THRESHOLD, Target, Value};
use crate::diag::{Diagnostic, SourceMap};
use crate::loader::{self, Mode};
use crate::platform::Platform;
use crate::project::Project;

/// The names of the program whose main file is `path`, a lone file. A `comptime fn` may recurse
/// deeply: this runs with the stack the compiler has on its main thread, and more.
pub fn dump(path: &Path) -> String {
    let path = path.to_path_buf();
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || names(&path))
        .expect("a thread")
        .join()
        .expect("the names dump")
}

fn names(path: &Path) -> String {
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
    match resolve::resolve(&mut program, &target) {
        Ok(tables) => {
            let main = match resolve::check_main(&tables) {
                Ok(()) => "main ok\n".to_string(),
                Err(diag) => format!("main {}", error(&diag, &sources)),
            };
            text_of(&tables, &program.modules) + &main
        }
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

fn flag(on: bool) -> &'static str {
    if on { "True" } else { "False" }
}

fn symbol(symbol: &Symbol) -> String {
    match symbol {
        Symbol::Fn(i) => format!("fn {i}"),
        Symbol::Const(i) => format!("const {i}"),
        Symbol::Module(i) => format!("module {i}"),
        Symbol::Struct(i) => format!("struct {i}"),
        Symbol::Enum(i) => format!("enum {i}"),
        Symbol::Trait(i) => format!("trait {i}"),
        Symbol::GenericStruct(i) => format!("generic-struct {i}"),
        Symbol::GenericEnum(i) => format!("generic-enum {i}"),
        Symbol::Builtin(op) => format!("builtin {op:?}"),
        Symbol::Global(i) => format!("global {i}"),
        Symbol::ComptimeFn(i) => format!("comptime-fn {i}"),
    }
}

fn value(value: &Value) -> String {
    match value {
        Value::Int(v) => v.to_string(),
        Value::Float(v) => format!("float {:x}", v.to_bits()),
        Value::Bool(v) => flag(*v).into(),
        Value::Char(c) => format!("char {}", u32::from(*c)),
        Value::Str(text) => crate::selfhost::quoted(text),
        Value::Global { module, name } => format!("global {module} {name}"),
        Value::Variant { ty, index } => format!("variant {ty} {index}"),
        Value::Type(ty) => format!("type {ty}"),
        Value::None => "None".into(),
    }
}

fn fnv(text: &str) -> u64 {
    text.bytes()
        .fold(14_695_981_039_346_656_037_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(1_099_511_628_211))
}

fn text_of(tables: &Tables, modules: &[crate::ast::Module]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (i, m) in modules.iter().enumerate() {
        lines.push(format!("module {i} {}", m.name));
        let mut exports: Vec<_> = tables.exports[i].iter().collect();
        exports.sort_by(|a, b| a.0.cmp(b.0));
        for (name, export) in exports {
            let private = if export.private { " private" } else { "" };
            lines.push(format!("  export {name} {}{private}", symbol(&export.symbol)));
        }
        let mut seen: Vec<String> =
            tables.namespace(i).iter().map(|(name, s)| format!("{name} {}", symbol(s))).collect();
        seen.sort_by(|a, b| a.split(' ').next().cmp(&b.split(' ').next()));
        lines.push(format!("  namespace {} {:x}", seen.len(), fnv(&seen.join("\n"))));
        if i == 0 {
            lines.extend(seen.iter().map(|line| format!("    {line}")));
        }
    }
    lines.push(format!("fns {}", tables.fns.len()));
    for i in 0..tables.fns.len() {
        fn_lines(&mut lines, tables, i);
    }
    for (i, c) in tables.consts.iter().enumerate() {
        lines.push(format!("const {i} {} {}", c.ty, value(&c.value)));
    }
    for (i, g) in tables.globals.iter().enumerate() {
        let known = g.known.as_ref().map_or_else(|| "-".to_string(), value);
        lines.push(format!("global {i} {} {} {known} {}", g.module, g.name, g.ty));
    }
    for (i, s) in tables.types.structs.iter().enumerate() {
        let align = s.align.map_or_else(|| "-".to_string(), |a| a.to_string());
        lines.push(format!(
            "struct {i} {} {} packed={} align={align} drop={} copy={}",
            s.name,
            s.module,
            flag(s.packed),
            flag(s.declares_drop),
            flag(s.copy)
        ));
        lines.extend(s.fields.iter().map(|f| format!("  {}", field(f))));
        lines.extend(operators(&s.operators));
        if let Some(traits) = tables.impls.get(&i) {
            lines.push(format!("  impls {}", sizes(traits)));
        }
    }
    for (i, e) in tables.types.enums.iter().enumerate() {
        lines.push(format!("enum {i} {} {} plain={}", e.name, e.module, flag(e.plain)));
        for v in &e.variants {
            lines.push(format!("  variant {} {}", v.name, v.fields.len()));
            lines.extend(v.fields.iter().map(|f| format!("    {}", field(f))));
        }
        lines.extend(operators(&e.operators));
        if let Some(traits) = tables.enum_impls.get(&i) {
            lines.push(format!("  impls {}", sizes(traits)));
        }
    }
    for (i, t) in tables.templates.list.iter().enumerate() {
        lines.push(format!("template-struct {i} {} {} {}", t.decl.name, t.module, t.params.len()));
    }
    for (i, t) in tables.templates.enums.iter().enumerate() {
        lines.push(format!("template-enum {i} {} {} {}", t.decl.name, t.module, t.params.len()));
    }
    for (i, t) in tables.traits.iter().enumerate() {
        let module = t.module.map_or_else(|| "-".to_string(), |m| m.to_string());
        lines.push(format!("trait {i} {} {module}", t.name));
        for m in &t.methods {
            let default = if m.default.is_some() { " default" } else { "" };
            lines.push(format!(
                "  method {} {} ({}) -> {} raises ({}){default}",
                m.name,
                receiver(m.receiver),
                types(&m.params),
                m.ret,
                types(&m.raises)
            ));
        }
    }
    for (i, f) in tables.comptime_fns.iter().enumerate() {
        lines.push(format!("comptime-fn {i} {} {}", f.module, f.decl.name));
    }
    let mut extensions: Vec<_> = tables
        .extensions
        .iter()
        .map(|((ty, method), (module, name))| (format!("{ty}.{method}"), format!("{module} {name}")))
        .collect();
    extensions.sort();
    lines.extend(extensions.into_iter().map(|(key, rest)| format!("extension {key} {rest}")));
    for (word, map) in [("method", &tables.methods), ("enum-method", &tables.enum_methods)] {
        let mut keys: Vec<(String, usize)> =
            map.iter().map(|((id, name), index)| (format!("{id}.{name}"), *index)).collect();
        keys.sort();
        lines.extend(keys.into_iter().map(|(key, index)| format!("{word} {key} {index}")));
    }
    let mut made: Vec<(bool, usize, String)> = tables
        .templates
        .made_list()
        .map(|(is_enum, template, args, id)| (is_enum, id, format!("{template} ({}) {id}", types(args))))
        .collect();
    made.sort();
    lines.extend(made.into_iter().map(|(is_enum, _, rest)| format!("made {} {rest}", flag(is_enum))));
    let mut unused: Vec<usize> = tables.templates.unused.keys().copied().collect();
    unused.sort_unstable();
    lines.push(format!("unused {}", sizes(&unused)));
    for p in &tables.templates.pending {
        lines.push(format!("pending {} {} {}", p.sig, p.decl.name, p.owner));
    }
    let mut generic: Vec<usize> = tables.templates.generic_methods.keys().copied().collect();
    generic.sort_unstable();
    lines.push(format!("generic-methods {}", sizes(&generic)));
    if let Some(handler) = tables.panic_handler {
        lines.push(format!("panic-handler {handler}"));
    }
    lines.join("\n") + "\n"
}

fn sizes(values: &[usize]) -> String {
    values.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

fn types(types: &[crate::types::Type]) -> String {
    types.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

fn receiver(receiver: Option<crate::ast::Receiver>) -> &'static str {
    match receiver {
        None => "-",
        Some(crate::ast::Receiver::Plain) => "plain",
        Some(crate::ast::Receiver::Shared) => "shared",
        Some(crate::ast::Receiver::Mut) => "mut",
        Some(crate::ast::Receiver::Owned) => "owned",
    }
}

fn field(f: &crate::types::FieldDef) -> String {
    let default = f.default.as_ref().map_or_else(|| "-".to_string(), value);
    format!("field {} {} private={} default={default}", f.name, f.ty, flag(f.private))
}

fn operators(map: &std::collections::HashMap<String, String>) -> Vec<String> {
    let mut keys: Vec<_> = map.iter().collect();
    keys.sort();
    keys.into_iter().map(|(k, v)| format!("  operator {k} {v}")).collect()
}

fn fn_lines(lines: &mut Vec<String>, tables: &Tables, i: usize) {
    let sig = &tables.fns[i];
    let mut flags = String::new();
    if sig.variadic {
        flags += " variadic";
    }
    if tables.managed.contains(&i) {
        flags += " managed";
    }
    lines.push(format!(
        "fn {i} {} {} -> {} raises ({}){flags}",
        sig.c_name,
        receiver(sig.receiver),
        sig.ret,
        types(&sig.raises)
    ));
    for p in &sig.params {
        let default = p.default.as_ref().map_or_else(String::new, |v| format!(" = {}", value(v)));
        lines.push(format!("  param {} {}{default}", p.name, p.ty));
    }
    for (name, bounds) in &sig.generics {
        lines.push(format!("  generic {name} ({})", sizes(bounds)));
    }
    for (name, ty) in &sig.values {
        lines.push(format!("  value {name} {ty}"));
    }
    if let Some(inferred) = tables.inferred.get(&i) {
        for (position, ty) in inferred {
            lines.push(format!("  inferred {position} {ty}"));
        }
    }
}
