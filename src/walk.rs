//! Going over every expression of a body, the inner ones first.

use crate::ast::{Expr, ExprKind, Stmt, StmtKind};

/// Calls `change` on every expression of `stmts`, the inner ones first.
pub fn each_expr(stmts: &mut [Stmt], change: &mut dyn FnMut(&mut Expr)) {
    for stmt in stmts {
        match &mut stmt.kind {
            StmtKind::Var { value, .. } | StmtKind::Expr(value) | StmtKind::Raise(value) => {
                inside(value, change)
            }
            StmtKind::Assign { target, value, .. } => {
                inside(target, change);
                inside(value, change);
            }
            StmtKind::If { branches, otherwise } => {
                for (cond, body) in branches {
                    inside(cond, change);
                    each_expr(body, change);
                }
                each_expr(otherwise.as_deref_mut().unwrap_or_default(), change);
            }
            StmtKind::While { cond: value, body }
            | StmtKind::For { iter: value, body, .. }
            | StmtKind::ParallelFor { iter: value, body, .. }
            | StmtKind::With { value, body, .. }
            | StmtKind::ComptimeFor { source: value, body, .. } => {
                inside(value, change);
                each_expr(body, change);
            }
            StmtKind::Return(value) => value.iter_mut().for_each(|v| inside(v, change)),
            StmtKind::ComptimeIf(cif) => {
                for (cond, body) in &mut cif.branches {
                    inside(cond, change);
                    each_expr(body, change);
                }
                each_expr(cif.otherwise.as_deref_mut().unwrap_or_default(), change);
            }
            StmtKind::Block(body) => each_expr(body, change),
            StmtKind::Match { subject, cases, .. } => {
                inside(subject, change);
                for case in cases {
                    case.guard.iter_mut().for_each(|g| inside(g, change));
                    each_expr(&mut case.body, change);
                }
            }
            StmtKind::Try { body, handlers, .. } => {
                each_expr(body, change);
                handlers.iter_mut().for_each(|h| each_expr(&mut h.body, change));
            }
            StmtKind::Select { cases, otherwise } => {
                for case in cases {
                    inside(&mut case.wait, change);
                    each_expr(&mut case.body, change);
                }
                each_expr(otherwise.as_deref_mut().unwrap_or_default(), change);
            }
            StmtKind::Fn { decl, .. } => each_expr(&mut decl.body, change),
            StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Pass
            | StmtKind::Comptime(_)
            | StmtKind::ComptimeAssert(_)
            | StmtKind::Asm { .. } => {}
        }
    }
}

/// Calls `change` on `expr` and every expression inside it, the inner ones first.
pub fn inside(expr: &mut Expr, change: &mut dyn FnMut(&mut Expr)) {
    match &mut expr.kind {
        ExprKind::Unary(_, a)
        | ExprKind::Field { base: a, .. }
        | ExprKind::Convert(a)
        | ExprKind::Named { value: a, .. }
        | ExprKind::AddrOf { inner: a, .. }
        | ExprKind::Deref(a)
        | ExprKind::CopyOf(a)
        | ExprKind::Cast(a, _)
        | ExprKind::Wrap(a)
        | ExprKind::Unwrap(a)
        | ExprKind::Check { call: a, .. }
        | ExprKind::Formatted { value: a, .. }
        | ExprKind::Lambda { body: a, .. }
        | ExprKind::Move { value: a, .. } => inside(a, change),
        ExprKind::Binary(_, a, b) | ExprKind::Index { base: a, index: b } => {
            inside(a, change);
            inside(b, change);
        }
        ExprKind::Call { args, .. }
        | ExprKind::Tuple(args)
        | ExprKind::ArrayLit(args)
        | ExprKind::Construct(args)
        | ExprKind::Variant { args, .. }
        | ExprKind::Format(args)
        | ExprKind::Builtin { args, .. } => args.iter_mut().for_each(|a| inside(a, change)),
        ExprKind::Method { receiver, args, .. } | ExprKind::CallValue { callee: receiver, args } => {
            inside(receiver, change);
            args.iter_mut().for_each(|a| inside(a, change));
        }
        ExprKind::Range { start, end, step } => {
            inside(start, change);
            inside(end, change);
            step.iter_mut().for_each(|s| inside(s, change));
        }
        ExprKind::Slice { base, start, end } => {
            inside(base, change);
            start.iter_mut().chain(end).for_each(|s| inside(s, change));
        }
        ExprKind::Comprehension { value, iter, filter, .. } => {
            inside(value, change);
            inside(iter, change);
            filter.iter_mut().for_each(|f| inside(f, change));
        }
        ExprKind::Collection { keys, values, .. } => {
            keys.iter_mut().chain(values.iter_mut().flatten()).for_each(|e| inside(e, change));
        }
        ExprKind::Int(_)
        | ExprKind::Bytes(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Str(_)
        | ExprKind::Char(_)
        | ExprKind::Name(_)
        | ExprKind::Global { .. }
        | ExprKind::None
        | ExprKind::FnRef(_) => {}
    }
    change(expr);
}
