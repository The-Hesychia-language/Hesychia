//! The parser's result as text, one node per line and its parts indented below it, in the
//! format `selfhost/src/dump.hsy` writes: `kind line:col details`.

use super::quoted;
use crate::ast::{
    AsmKind, Case, Catch, ComptimeAssert, ComptimeConst, Decorator, EnumDecl, Expr, ExprKind, FieldDecl,
    FnDecl, FormatSpec, GenericParam, Handler, ImportKind, Item, Level, Param, ParsedFile, Pattern, Receiver,
    Stmt, StmtKind, StructDecl, TypeExpr, UnOp, VarTarget,
};
use crate::diag::Span;

#[derive(Default)]
struct Out {
    text: String,
    depth: usize,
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

/// One declaration as text, its lines `depth` levels deep.
pub(super) fn item_lines(item: &Item, depth: usize) -> String {
    let mut out = Out { text: String::new(), depth };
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
        for capture in &f.captures {
            out.line(&format!(
                "capture {} {}{}",
                at(capture.span),
                capture.name,
                flag(capture.mutable, "mut")
            ));
        }
        params(out, &f.params);
        optional_type(out, "ret", f.ret.as_ref());
        for raised in &f.raises {
            out.node("raises", |out| ty(out, raised));
        }
        out.node("body", |out| stmts(out, &f.body));
    });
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
        StmtKind::Match { subject, cases, .. } => out.node(&format!("match {here}"), |out| {
            expr(out, subject);
            cases.iter().for_each(|c| case(out, c));
        }),
        StmtKind::Raise(e) => out.node(&format!("raise {here}"), |out| expr(out, e)),
        StmtKind::Fn { decl, .. } => out.node(&format!("nested {here}"), |out| function(out, decl)),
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
        StmtKind::Try { body, handlers, .. } => out.node(&format!("try {here}"), |out| {
            stmts(out, body);
            handlers.iter().for_each(|h| handler(out, h));
        }),
        StmtKind::ParallelFor { var, iter, body, .. } => {
            out.node(&format!("parallel-for {here} {var}"), |out| {
                expr(out, iter);
                stmts(out, body);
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
        StmtKind::Block(_) => unreachable!("made by the checker"),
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
        match &h.catch {
            Catch::Type { path, name, .. } => out.line(&format!("catch-type {} as {name}", path.join("."))),
            Catch::Variant { pattern: p, .. } => out.node("catch-variant", |out| pattern(out, p)),
            Catch::All { name, .. } => out.line(&format!("catch-all {name}")),
        }
        stmts(out, &h.body);
    });
}

fn pattern(out: &mut Out, p: &Pattern) {
    match p {
        Pattern::Wildcard(span) => out.line(&format!("pattern-wildcard {}", at(*span))),
        Pattern::Bind(name, span) => out.line(&format!("pattern-bind {} {name}", at(*span))),
        Pattern::Literal(e) => out.node("pattern-literal", |out| expr(out, e)),
        Pattern::Variant { path, fields, span, .. } => {
            let count = fields.as_ref().map(|f| format!(" ({})", f.len())).unwrap_or_default();
            out.node(&format!("pattern-variant {} {}{count}", at(*span), path.join(".")), |out| {
                fields.iter().flatten().for_each(|f| pattern(out, f));
            });
        }
        Pattern::None(span) => out.line(&format!("pattern-none {}", at(*span))),
        Pattern::Or(options, span) => out.node(&format!("pattern-or {}", at(*span)), |out| {
            options.iter().for_each(|o| pattern(out, o));
        }),
        Pattern::ErrorType { path, name, span, .. } => {
            let name = name.as_ref().map(|n| format!(" as {n}")).unwrap_or_default();
            out.line(&format!("pattern-error {} {}{name}", at(*span), path.join(".")));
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
    let here = at(e.span);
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
        ExprKind::Call { callee, type_args, args, .. } => out.node(&format!("call {here} {callee}"), |out| {
            types(out, type_args);
            exprs(out, args);
        }),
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
        ExprKind::Comprehension { value, var, names, iter, filter, .. } => {
            let names = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
            out.node(&format!("comprehension {here} {var}{names}"), |out| {
                expr(out, value);
                expr(out, iter);
                optional_expr(out, "filter", filter.as_deref());
            });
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
        ExprKind::Check { call, .. } => out.node(&format!("check {here}"), |out| expr(out, call)),
        ExprKind::Format(parts) => out.node(&format!("format {here}"), |out| exprs(out, parts)),
        ExprKind::Formatted { value, spec } => {
            out.node(&format!("formatted {here} {}", spec_text(spec)), |out| expr(out, value));
        }
        ExprKind::Lambda { captures, params: p, ret, body, .. } => {
            out.node(&format!("lambda {here}"), |out| {
                for capture in captures {
                    out.line(&format!(
                        "capture {} {}{}",
                        at(capture.span),
                        capture.name,
                        flag(capture.mutable, "mut")
                    ));
                }
                params(out, p);
                optional_type(out, "ret", ret.as_ref());
                expr(out, body);
            })
        }
        _ => unreachable!("made by the checker"),
    }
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
