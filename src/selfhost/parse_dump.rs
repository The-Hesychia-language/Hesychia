//! The parser's result as text, one node per line and its parts indented below it, in the
//! format `selfhost/src/dump.hsy` writes: `kind line:col details`.

use super::quoted;
use crate::ast::{
    AsmKind, Case, CastKind, Catch, ComptimeAssert, ComptimeConst, Decorator, EnumDecl, Expr, ExprKind,
    FieldDecl, FnDecl, FormatSpec, GenericParam, Handler, ImportKind, Item, Level, MatchBy, Param, ParsedFile,
    Pattern, Program, Receiver, Stmt, StmtKind, StructDecl, TypeExpr, UnOp, VarTarget,
};
use crate::diag::Span;

#[derive(Default)]
struct Out {
    text: String,
    depth: usize,
    /// A checked program: each expression says its type, and the checker's rewrites are shown.
    checked: bool,
}

impl Out {
    fn line(&mut self, line: &str) {
        for _ in 0..self.depth {
            self.text += "  ";
        }
        self.text += line;
        self.text.push('\n');
    }

    /// A line, then what `parts` writes, one level deeper.
    fn node(&mut self, line: &str, parts: impl FnOnce(&mut Self)) {
        self.line(line);
        self.depth += 1;
        parts(self);
        self.depth -= 1;
    }
}

fn at(span: Span) -> String {
    format!("{}:{}", span.line, span.col)
}

fn level(level: Level) -> &'static str {
    if level == Level::Manual { "manual" } else { "managed" }
}

fn flag(on: bool, word: &str) -> String {
    if on { format!(" {word}") } else { String::new() }
}

pub fn dump(file: &ParsedFile) -> String {
    let mut out = Out::default();
    for import in &file.imports {
        let path = import.module.join(".");
        match &import.kind {
            ImportKind::Module { alias } => {
                let alias = alias.as_ref().map(|a| format!(" as {a}")).unwrap_or_default();
                out.line(&format!("import {} {path}{alias}", at(import.span)));
            }
            ImportKind::Names(names) => out.node(&format!("from {} {path}", at(import.span)), |out| {
                for (name, alias) in names {
                    let alias = alias.as_ref().map(|a| format!(" as {a}")).unwrap_or_default();
                    out.line(&format!("name {name}{alias}"));
                }
            }),
        }
    }
    items(&mut out, &file.items);
    out.text
}

/// A checked program, as code generation reads it: each module and the declarations it
/// gives code for, the checker's rewrites included, with the type of every expression.
pub fn checked(program: &Program) -> String {
    let mut out = Out { checked: true, ..Out::default() };
    for (index, module) in program.modules.iter().enumerate() {
        out.node(&format!("module {index} {}", module.name), |out| {
            for item in &module.items {
                match item {
                    Item::Fn(f) if f.generics.is_empty() => function(out, f),
                    Item::Struct(s) if s.generics.is_empty() => {
                        out.node(&format!("methods {}", s.name), |out| {
                            s.methods.iter().filter(|m| m.generics.is_empty()).for_each(|m| function(out, m))
                        })
                    }
                    Item::Enum(e) if e.generics.is_empty() => {
                        out.node(&format!("methods {}", e.name), |out| {
                            e.methods.iter().filter(|m| m.generics.is_empty()).for_each(|m| function(out, m))
                        })
                    }
                    Item::Global(_) | Item::Extern(_) => self::item(out, item),
                    _ => {}
                }
            }
        });
    }
    out.text
}

/// One declaration as text, its lines `depth` levels deep.
pub(super) fn item_lines(item: &Item, depth: usize) -> String {
    let mut out = Out { text: String::new(), depth, checked: false };
    self::item(&mut out, item);
    out.text
}

fn items(out: &mut Out, items: &[Item]) {
    for item in items {
        self::item(out, item);
    }
}

fn item(out: &mut Out, item: &Item) {
    match item {
        Item::Fn(f) => function(out, f),
        Item::Extend(e) => out.node(&format!("extend {} {}", at(e.span), e.ty), |out| {
            generics(out, &e.generics);
            e.methods.iter().for_each(|m| function(out, m));
        }),
        Item::Global(g) => {
            out.node(&format!("global {} {}{}", at(g.span), g.name, flag(g.private, "priv")), |out| {
                ty(out, &g.ty);
                expr(out, &g.value);
            })
        }
        Item::Trait(t) => {
            out.node(&format!("trait {} {}{}", at(t.span), t.name, flag(t.private, "priv")), |out| {
                for method in &t.methods {
                    out.node(&format!("method{}", flag(method.default, "default")), |out| {
                        function(out, &method.decl)
                    });
                }
            })
        }
        Item::Struct(s) => structure(out, s),
        Item::Enum(e) => enumeration(out, e),
        Item::Extern(e) => {
            let line = format!(
                "extern {} {}{} symbol={}{}",
                at(e.span),
                e.name,
                flag(e.private, "priv"),
                e.symbol,
                flag(e.variadic, "variadic")
            );
            out.node(&line, |out| {
                params(out, &e.params);
                optional_type(out, "ret", e.ret.as_ref());
            });
        }
        Item::Comptime(c) => comptime_const(out, c),
        Item::ComptimeFn(f) => out.node("comptime-fn", |out| function(out, f)),
        Item::ComptimeIf(c) => out.node("comptime-if", |out| {
            for (cond, body) in &c.branches {
                out.node("branch", |out| {
                    expr(out, cond);
                    items(out, body);
                });
            }
            if let Some(body) = &c.otherwise {
                out.node("else", |out| items(out, body));
            }
        }),
        Item::ComptimeAssert(a) => comptime_assert(out, a),
    }
}

fn function(out: &mut Out, f: &FnDecl) {
    let receiver = match f.receiver {
        None => "",
        Some(Receiver::Plain) => " self",
        Some(Receiver::Shared) => " &self",
        Some(Receiver::Mut) => " &mut-self",
        Some(Receiver::Owned) => " owned-self",
    };
    let line =
        format!("fn {} {} {}{}{receiver}", at(f.span), f.name, level(f.level), flag(f.private, "priv"));
    out.node(&line, |out| {
        decorators(out, &f.decorators);
        generics(out, &f.generics);
        captures(out, &f.captures);
        params(out, &f.params);
        optional_type(out, "ret", f.ret.as_ref());
        for raised in &f.raises {
            out.node("raises", |out| ty(out, raised));
        }
        out.node("body", |out| stmts(out, &f.body));
    });
}

fn captures(out: &mut Out, captures: &[crate::ast::Capture]) {
    for capture in captures {
        let mut line = format!("capture {} {}{}", at(capture.span), capture.name, flag(capture.mutable, "mut"));
        if out.checked {
            let ty = capture.ty.as_ref().map_or("-".to_string(), |t| t.to_string());
            line += &format!("{} : {ty}", flag(capture.through_ref, "through-ref"));
        }
        out.line(&line);
    }
}

fn decorators(out: &mut Out, decorators: &[Decorator]) {
    for d in decorators {
        out.node(&format!("decorator {} {}", at(d.span), d.name), |out| {
            d.args.iter().for_each(|a| expr(out, a))
        });
    }
}

fn generics(out: &mut Out, generics: &[GenericParam]) {
    for g in generics {
        out.node(&format!("generic {} {}", at(g.span), g.name), |out| {
            for (bound, span) in &g.bounds {
                out.line(&format!("bound {} {bound}", at(*span)));
            }
            optional_type(out, "default", g.default.as_ref());
        });
    }
}

fn params(out: &mut Out, params: &[Param]) {
    for p in params {
        out.node(&format!("param {} {}{}", at(p.span), p.name, flag(p.owned, "owned")), |out| {
            ty(out, &p.ty);
            optional_expr(out, "default", p.default.as_ref());
        });
    }
}

fn structure(out: &mut Out, s: &StructDecl) {
    let line = format!("struct {} {} {}{}", at(s.span), s.name, level(s.level), flag(s.private, "priv"));
    out.node(&line, |out| {
        doc(out, &s.doc);
        decorators(out, &s.decorators);
        generics(out, &s.generics);
        traits(out, &s.traits);
        fields(out, &s.fields);
        s.methods.iter().for_each(|m| function(out, m));
    });
}

fn enumeration(out: &mut Out, e: &EnumDecl) {
    let line = format!("enum {} {} {}{}", at(e.span), e.name, level(e.level), flag(e.private, "priv"));
    out.node(&line, |out| {
        doc(out, &e.doc);
        decorators(out, &e.decorators);
        generics(out, &e.generics);
        traits(out, &e.traits);
        for v in &e.variants {
            out.node(&format!("variant {} {}", at(v.span), v.name), |out| {
                doc(out, &v.doc);
                fields(out, &v.fields);
            });
        }
        e.methods.iter().for_each(|m| function(out, m));
    });
}

fn doc(out: &mut Out, doc: &str) {
    if !doc.is_empty() {
        out.line(&format!("doc {}", quoted(doc)));
    }
}

fn traits(out: &mut Out, traits: &[(String, Span)]) {
    for (name, span) in traits {
        out.line(&format!("implements {} {name}", at(*span)));
    }
}

fn fields(out: &mut Out, fields: &[FieldDecl]) {
    for f in fields {
        out.node(&format!("field {} {}{}", at(f.span), f.name, flag(f.private, "priv")), |out| {
            doc(out, &f.doc);
            for (name, text) in &f.decorators {
                out.line(&format!("decorator {name} {}", quoted(text)));
            }
            ty(out, &f.ty);
            optional_expr(out, "default", f.default.as_ref());
        });
    }
}

fn comptime_const(out: &mut Out, c: &ComptimeConst) {
    out.node(&format!("comptime {} {}{}", at(c.span), c.name, flag(c.private, "priv")), |out| {
        if let Some(t) = &c.ty {
            ty(out, t);
        }
        expr(out, &c.value);
    });
}

fn comptime_assert(out: &mut Out, a: &ComptimeAssert) {
    out.node(&format!("comptime-assert {}", at(a.span)), |out| {
        expr(out, &a.cond);
        if let Some(message) = &a.message {
            out.line(&format!("message {}", quoted(message)));
        }
    });
}

// --- types ---

fn ty(out: &mut Out, t: &TypeExpr) {
    out.line(&format!("type {} {}", at(t.span()), type_text(t)));
}

fn optional_type(out: &mut Out, role: &str, t: Option<&TypeExpr>) {
    if let Some(t) = t {
        out.node(role, |out| ty(out, t));
    }
}

fn type_text(t: &TypeExpr) -> String {
    let list = |types: &[TypeExpr]| types.iter().map(type_text).collect::<Vec<_>>().join(", ");
    match t {
        TypeExpr::Named { name, args, .. } if args.is_empty() => name.clone(),
        TypeExpr::Named { name, args, .. } => format!("{name}[{}]", list(args)),
        TypeExpr::Ref { mutable, inner, .. } => {
            format!("&{}{}", if *mutable { "mut " } else { "" }, type_text(inner))
        }
        TypeExpr::Tuple(items, _) => format!("({})", list(items)),
        TypeExpr::Size(n, _) => n.to_string(),
        TypeExpr::Fn { params, ret, .. } => {
            let ret = ret.as_ref().map(|r| format!(" -> {}", type_text(r))).unwrap_or_default();
            format!("fn({}){ret}", list(params))
        }
        TypeExpr::Call { name, args, .. } => format!("{name}({})", list(args)),
    }
}

// --- statements ---

fn stmts(out: &mut Out, body: &[Stmt]) {
    body.iter().for_each(|s| stmt(out, s));
}

fn stmt(out: &mut Out, s: &Stmt) {
    let here = at(s.span);
    match &s.kind {
        StmtKind::Var { mutable, target, ty: t, value } => {
            let target = match target {
                VarTarget::Name(name) => name.clone(),
                VarTarget::Tuple(names) => format!("({})", names.join(", ")),
            };
            out.node(&format!("var {here} {} {target}", if *mutable { "mut" } else { "const" }), |out| {
                if let Some(t) = t {
                    ty(out, t);
                }
                expr(out, value);
            });
        }
        StmtKind::Assign { target, op, value } => {
            let op = op.map(|o| format!("{}=", o.symbol())).unwrap_or_else(|| "=".into());
            out.node(&format!("assign {here} {op}"), |out| {
                expr(out, target);
                expr(out, value);
            });
        }
        StmtKind::Expr(e) => out.node(&format!("expr {here}"), |out| expr(out, e)),
        StmtKind::If { branches, otherwise } => out.node(&format!("if {here}"), |out| {
            for (cond, body) in branches {
                out.node("branch", |out| {
                    expr(out, cond);
                    stmts(out, body);
                });
            }
            if let Some(body) = otherwise {
                out.node("else", |out| stmts(out, body));
            }
        }),
        StmtKind::While { cond, body } => out.node(&format!("while {here}"), |out| {
            expr(out, cond);
            stmts(out, body);
        }),
        StmtKind::For { var, iter, body } => out.node(&format!("for {here} {var}"), |out| {
            expr(out, iter);
            stmts(out, body);
        }),
        StmtKind::Return(value) => out.node(&format!("return {here}"), |out| {
            if let Some(v) = value {
                expr(out, v);
            }
        }),
        StmtKind::Break => out.line(&format!("break {here}")),
        StmtKind::Continue => out.line(&format!("continue {here}")),
        StmtKind::Pass => out.line(&format!("pass {here}")),
        StmtKind::Comptime(c) => comptime_const(out, c),
        StmtKind::ComptimeIf(c) => out.node("comptime-if", |out| {
            for (cond, body) in &c.branches {
                out.node("branch", |out| {
                    expr(out, cond);
                    stmts(out, body);
                });
            }
            if let Some(body) = &c.otherwise {
                out.node("else", |out| stmts(out, body));
            }
        }),
        StmtKind::ComptimeFor { var, source, body } => {
            out.node(&format!("comptime-for {here} {var}"), |out| {
                expr(out, source);
                stmts(out, body);
            })
        }
        StmtKind::ComptimeAssert(a) => comptime_assert(out, a),
        StmtKind::Match { subject, cases, by } => out.node(&format!("match {here}{}", by_text(out, *by)), |out| {
            expr(out, subject);
            cases.iter().for_each(|c| case(out, c));
        }),
        StmtKind::Raise(e) => out.node(&format!("raise {here}"), |out| expr(out, e)),
        StmtKind::Fn { decl, c_name } => {
            let c_name = if out.checked { format!(" {c_name}") } else { String::new() };
            out.node(&format!("nested {here}{c_name}"), |out| function(out, decl))
        }
        StmtKind::With { value, name, body } => out.node(&format!("with {here} {name}"), |out| {
            expr(out, value);
            stmts(out, body);
        }),
        StmtKind::Asm { operands, lines } => out.node(&format!("asm {here}"), |out| {
            for o in operands {
                let kind = match o.kind {
                    AsmKind::In => "in",
                    AsmKind::Out => "out",
                    AsmKind::InOut => "inout",
                    AsmKind::Clobber => "clobber",
                };
                out.node(&format!("operand {} {kind} {}", at(o.span), quoted(&o.register)), |out| {
                    if let Some(v) = &o.value {
                        expr(out, v);
                    }
                });
            }
            for line in lines {
                out.line(&format!("line {}", quoted(line)));
            }
        }),
        StmtKind::Try { body, handlers, errors } => out.node(&format!("try {here}"), |out| {
            if out.checked {
                out.line(&format!("errors {}", type_list(errors)));
            }
            stmts(out, body);
            handlers.iter().for_each(|h| handler(out, h));
        }),
        StmtKind::ParallelFor { var, iter, body, worker, c_name } => {
            let c_name = if out.checked { format!(" {c_name}") } else { String::new() };
            out.node(&format!("parallel-for {here} {var}{c_name}"), |out| {
                expr(out, iter);
                stmts(out, body);
                if let Some(worker) = worker {
                    out.node("worker", |out| function(out, worker));
                }
            })
        }
        StmtKind::Select { cases, otherwise } => out.node(&format!("select {here}"), |out| {
            for c in cases {
                let name = c.name.as_ref().map(|n| format!(" {n}")).unwrap_or_default();
                out.node(&format!("select-case {}{name}", at(c.span)), |out| {
                    expr(out, &c.wait);
                    stmts(out, &c.body);
                });
            }
            if let Some(body) = otherwise {
                out.node("else", |out| stmts(out, body));
            }
        }),
        StmtKind::Block(body) => out.node(&format!("block {here}"), |out| stmts(out, body)),
    }
}

fn case(out: &mut Out, c: &Case) {
    out.node(&format!("case {}", at(c.span)), |out| {
        pattern(out, &c.pattern);
        optional_expr(out, "guard", c.guard.as_ref());
        stmts(out, &c.body);
    });
}

fn handler(out: &mut Out, h: &Handler) {
    out.node(&format!("except {}", at(h.span)), |out| {
        let index = |out: &Out, error: &Option<usize>| match (out.checked, error) {
            (false, _) => String::new(),
            (true, Some(e)) => format!(" error={e}"),
            (true, None) => " error=-".into(),
        };
        match &h.catch {
            Catch::Type { path, name, error } => {
                out.line(&format!("catch-type {} as {name}{}", path.join("."), index(out, error)))
            }
            Catch::Variant { pattern: p, error } => {
                out.node(&format!("catch-variant{}", index(out, error)), |out| pattern(out, p))
            }
            Catch::All { name, error, several } => {
                let several = if out.checked && !several.is_empty() {
                    format!(" several={several:?}")
                } else {
                    String::new()
                };
                out.line(&format!("catch-all {name}{}{several}", index(out, error)))
            }
        }
        stmts(out, &h.body);
    });
}

fn pattern(out: &mut Out, p: &Pattern) {
    match p {
        Pattern::Wildcard(span) => out.line(&format!("pattern-wildcard {}", at(*span))),
        Pattern::Bind(name, span) => out.line(&format!("pattern-bind {} {name}", at(*span))),
        Pattern::Literal(e) => out.node("pattern-literal", |out| expr(out, e)),
        Pattern::Variant { path, fields, span, variant } => {
            let count = fields.as_ref().map(|f| format!(" ({})", f.len())).unwrap_or_default();
            let variant = match (out.checked, variant) {
                (false, _) => String::new(),
                (true, Some(v)) => format!(" variant={v}"),
                (true, None) => " variant=-".into(),
            };
            out.node(&format!("pattern-variant {} {}{count}{variant}", at(*span), path.join(".")), |out| {
                fields.iter().flatten().for_each(|f| pattern(out, f));
            });
        }
        Pattern::None(span) => out.line(&format!("pattern-none {}", at(*span))),
        Pattern::Or(options, span) => out.node(&format!("pattern-or {}", at(*span)), |out| {
            options.iter().for_each(|o| pattern(out, o));
        }),
        Pattern::ErrorType { path, name, span, index } => {
            let name = name.as_ref().map(|n| format!(" as {n}")).unwrap_or_default();
            let index = match (out.checked, index) {
                (false, _) => String::new(),
                (true, Some(i)) => format!(" index={i}"),
                (true, None) => " index=-".into(),
            };
            out.line(&format!("pattern-error {} {}{name}{index}", at(*span), path.join(".")));
        }
    }
}

// --- expressions ---

fn optional_expr(out: &mut Out, role: &str, e: Option<&Expr>) {
    if let Some(e) = e {
        out.node(role, |out| expr(out, e));
    }
}

fn exprs(out: &mut Out, list: &[Expr]) {
    list.iter().for_each(|e| expr(out, e));
}

fn types(out: &mut Out, list: &[TypeExpr]) {
    list.iter().for_each(|t| ty(out, t));
}

fn expr(out: &mut Out, e: &Expr) {
    let here = if out.checked {
        format!("{} : {}", at(e.span), e.ty.as_ref().map_or("-".to_string(), |t| t.to_string()))
    } else {
        at(e.span)
    };
    match &e.kind {
        ExprKind::Int(v) => out.line(&format!("int {here} {v}")),
        ExprKind::Float(v) => out.line(&format!("float {here} {v:?}")),
        ExprKind::Bool(v) => out.line(&format!("bool {here} {v}")),
        ExprKind::Str(text) => out.line(&format!("str {here} {}", quoted(text))),
        ExprKind::Char(c) => out.line(&format!("char {here} {}", *c as u32)),
        ExprKind::Name(name) => out.line(&format!("name {here} {name}")),
        ExprKind::None => out.line(&format!("none {here}")),
        ExprKind::Unary(op, inner) => {
            let op = match op {
                UnOp::Neg => "-",
                UnOp::Not => "not",
                UnOp::BitNot => "~",
            };
            out.node(&format!("unary {here} {op}"), |out| expr(out, inner));
        }
        ExprKind::Binary(op, left, right) => out.node(&format!("binary {here} {}", op.symbol()), |out| {
            expr(out, left);
            expr(out, right);
        }),
        ExprKind::Call { callee, type_args, args, target } => {
            let target = match (out.checked, target) {
                (false, _) => String::new(),
                (true, Some(t)) => format!(" target={t}"),
                (true, None) => " target=-".into(),
            };
            out.node(&format!("call {here} {callee}{target}"), |out| {
                types(out, type_args);
                exprs(out, args);
            })
        }
        ExprKind::Method { receiver, name, type_args, args } => {
            out.node(&format!("method {here} {name}"), |out| {
                expr(out, receiver);
                types(out, type_args);
                exprs(out, args);
            })
        }
        ExprKind::Field { base, name } => out.node(&format!("field {here} {name}"), |out| expr(out, base)),
        ExprKind::Named { name, value } => out.node(&format!("named {here} {name}"), |out| expr(out, value)),
        ExprKind::AddrOf { mutable, inner } => {
            out.node(&format!("addr {here}{}", flag(*mutable, "mut")), |out| expr(out, inner));
        }
        ExprKind::Slice { base, start, end } => out.node(&format!("slice {here}"), |out| {
            expr(out, base);
            optional_expr(out, "start", start.as_deref());
            optional_expr(out, "end", end.as_deref());
        }),
        ExprKind::Index { base, index } => out.node(&format!("index {here}"), |out| {
            expr(out, base);
            expr(out, index);
        }),
        ExprKind::Tuple(items) => out.node(&format!("tuple {here}"), |out| exprs(out, items)),
        ExprKind::ArrayLit(items) => out.node(&format!("list {here}"), |out| exprs(out, items)),
        ExprKind::Comprehension { value, var, names, iter, filter, built } => {
            let names = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
            // Once checked, the hidden vector and its filling: the rest is left as written.
            out.node(&format!("comprehension {here} {var}{names}"), |out| {
                if built.is_some() {
                    return built_fill(out, built);
                }
                expr(out, value);
                expr(out, iter);
                optional_expr(out, "filter", filter.as_deref());
            });
        }
        ExprKind::Collection { built: built @ Some(_), .. } if out.checked => {
            out.node(&format!("collection {here}"), |out| built_fill(out, built))
        }
        ExprKind::Collection { keys, values, .. } => match values {
            Some(values) => out.node(&format!("dict {here}"), |out| {
                for (key, value) in keys.iter().zip(values) {
                    out.node("entry", |out| {
                        expr(out, key);
                        expr(out, value);
                    });
                }
            }),
            None => out.node(&format!("set {here}"), |out| exprs(out, keys)),
        },
        ExprKind::Check { call, errors } => out.node(&format!("check {here}"), |out| {
            if out.checked {
                out.line(&format!("errors {}", type_list(errors)));
            }
            expr(out, call)
        }),
        ExprKind::Format(parts) => out.node(&format!("format {here}"), |out| exprs(out, parts)),
        ExprKind::Formatted { value, spec } => {
            out.node(&format!("formatted {here} {}", spec_text(spec)), |out| expr(out, value));
        }
        ExprKind::Lambda { captures: c, params: p, ret, body, c_name } => {
            let c_name = if out.checked { format!(" {c_name}") } else { String::new() };
            out.node(&format!("lambda {here}{c_name}"), |out| {
                captures(out, c);
                params(out, p);
                optional_type(out, "ret", ret.as_ref());
                expr(out, body);
            })
        }
        ExprKind::Convert(inner) => out.node(&format!("convert {here}"), |out| expr(out, inner)),
        ExprKind::Range { start, end, step } => out.node(&format!("range {here}"), |out| {
            expr(out, start);
            expr(out, end);
            optional_expr(out, "step", step.as_deref());
        }),
        ExprKind::Deref(inner) => out.node(&format!("deref {here}"), |out| expr(out, inner)),
        ExprKind::Global { module, name } => out.line(&format!("global-ref {here} {module} {name}")),
        ExprKind::Bytes(bytes) => {
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            out.line(&format!("bytes {here} {hex}"))
        }
        ExprKind::Construct(items) => out.node(&format!("construct {here}"), |out| exprs(out, items)),
        ExprKind::CopyOf(inner) => out.node(&format!("copy {here}"), |out| expr(out, inner)),
        ExprKind::Cast(inner, kind) => {
            let kind = match kind {
                CastKind::Checked => "checked",
                CastKind::Truncate => "truncate",
                CastKind::Reinterpret => "reinterpret",
            };
            out.node(&format!("cast {here} {kind}"), |out| expr(out, inner))
        }
        ExprKind::Variant { index, args } => out.node(&format!("variant {here} {index}"), |out| exprs(out, args)),
        ExprKind::Wrap(inner) => out.node(&format!("wrap {here}"), |out| expr(out, inner)),
        ExprKind::Unwrap(inner) => out.node(&format!("unwrap {here}"), |out| expr(out, inner)),
        ExprKind::FnRef(c_name) => out.line(&format!("fn-ref {here} {c_name}")),
        ExprKind::CallValue { callee, args } => out.node(&format!("call-value {here}"), |out| {
            expr(out, callee);
            exprs(out, args);
        }),
        ExprKind::Move { value, root } => out.node(&format!("move {here} {root}"), |out| expr(out, value)),
        ExprKind::Builtin { op, args } => out.node(&format!("builtin {here} {op:?}"), |out| exprs(out, args)),
    }
}

/// The hidden collection a comprehension or a `dict` or `set` literal fills, and its filling.
fn built_fill(out: &mut Out, built: &Option<(String, Box<Stmt>)>) {
    if let Some((name, fill)) = built {
        out.node(&format!("built {name}"), |out| stmt(out, fill));
    }
}

fn by_text(out: &Out, by: MatchBy) -> &'static str {
    match (out.checked, by) {
        (false, _) => "",
        (true, MatchBy::Value) => " by=value",
        (true, MatchBy::Ref) => " by=ref",
        (true, MatchBy::MutRef) => " by=mut-ref",
    }
}

fn type_list(types: &[crate::types::Type]) -> String {
    types.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" | ")
}

fn spec_text(spec: &FormatSpec) -> String {
    let char_or = |c: Option<char>| c.map_or_else(|| "-".to_string(), |c| c.to_string());
    let precision = spec.precision.map_or_else(|| "-".to_string(), |p| p.to_string());
    format!(
        "fill={} align={} plus={} zero={} width={} comma={} precision={precision} kind={}",
        spec.fill as u32,
        char_or(spec.align),
        spec.plus,
        spec.zero,
        spec.width,
        spec.comma,
        char_or(spec.kind)
    )
}
