//! `manual`'s low level: conversions that are not `T(x)`, pointers, volatile accesses,
//! SIMD vectors and `asm`.

use super::Checker;
use super::expr::is_literal;
use super::templates::Templates;
use crate::ast::{AsmKind, AsmOperand, BinOp, Builtin, CastKind, Expr, ExprKind, TypeExpr};
use crate::diag::{Diagnostic, Result, Span};
use crate::types::{IntTy, Named, Type};

impl Checker<'_> {
    /// `T.checked(x)`, `T.truncate(x)` and `T.reinterpret(x)` between numbers.
    pub(super) fn check_cast(&mut self, expr: &mut Expr, target: Type) -> Result<Type> {
        let span = expr.span;
        let ExprKind::Method { name, args, .. } = &mut expr.kind else { unreachable!("called on a method") };
        let kind = match name.as_str() {
            "checked" => CastKind::Checked,
            "truncate" => CastKind::Truncate,
            "reinterpret" => CastKind::Reinterpret,
            _ => {
                return Err(Diagnostic::error(span, format!("`{target}` has no function `{name}`"))
                    .with_hint(
                        "conversions are `T(x)`, `T.checked(x)`, `T.truncate(x)` and `T.reinterpret(x)`",
                    ));
            }
        };
        let [arg] = std::mem::take(args).try_into().map_err(|_: Vec<Expr>| {
            Diagnostic::error(span, format!("`{target}.{name}(...)` takes exactly one value"))
        })?;
        let mut arg = Box::new(arg);
        let source = self.check_expr(&mut arg, None)?;
        if (source == Type::Char || target == Type::Char) && kind != CastKind::Checked {
            return Err(Diagnostic::error(span, format!("`{name}` does not convert a `char`")).with_hint(
                "a `char` is a code point: `char(n)` stops on an invalid one, `char.checked(n)` gives `None`",
            ));
        }
        if !super::call::convertible(&source, &target) {
            return Err(Diagnostic::error(span, format!("cannot convert `{source}` to `{target}`")));
        }
        if kind == CastKind::Reinterpret
            && self.tables.types.layout(&source) != self.tables.types.layout(&target)
        {
            return Err(Diagnostic::error(
                span,
                format!("`{source}` and `{target}` do not have the same size"),
            )
            .with_hint("`reinterpret` keeps the bits, so both types must have the same size"));
        }
        expr.kind = ExprKind::Cast(arg, kind);
        Ok(if kind == CastKind::Checked { Type::Optional(Box::new(target)) } else { target })
    }

    /// `p + n` and `p - n` move a pointer by `n` items; `p2 - p1` counts the items between.
    pub(super) fn check_pointer_arithmetic(
        &mut self,
        op: BinOp,
        pointer: Type,
        right: &mut Expr,
    ) -> Result<Type> {
        let span = right.span;
        if self.managed {
            return Err(Diagnostic::error(span, "pointer arithmetic is only for `manual` code"));
        }
        let offset = Type::Int(IntTy::Offset);
        let hint = if is_literal(right) { Some(&offset) } else { None };
        let found = self.check_expr(right, hint)?;
        match (&found, op) {
            (Type::Ptr(_), BinOp::Sub) if found == pointer => Ok(offset),
            (Type::Int(_), BinOp::Add | BinOp::Sub) => Ok(pointer),
            _ => Err(Diagnostic::error(span, format!("`{pointer}` moves by an integer, found `{found}`"))
                .with_hint("`p + n` and `p - n` move by `n` items; `p2 - p1` counts the items between")),
        }
    }

    pub(super) fn manual_only(&self, what: &str, span: Span) -> Result<()> {
        if self.managed {
            return Err(Diagnostic::error(span, format!("{what} is only for `manual` code")));
        }
        Ok(())
    }

    /// `p.volatile_read()` and `p.volatile_write(x)`: never removed nor reordered.
    pub(super) fn check_volatile(
        &mut self,
        receiver: Expr,
        name: &str,
        args: &mut [Expr],
        span: Span,
    ) -> Result<(ExprKind, Type)> {
        self.manual_only(&format!("`{name}`"), span)?;
        let Type::Ptr(target) = receiver.ty().clone() else { unreachable!("called on a pointer") };
        match (name, args) {
            ("volatile_read", []) => {
                Ok((ExprKind::Builtin { op: Builtin::VolatileRead, args: vec![receiver] }, *target))
            }
            ("volatile_write", [value]) => {
                self.check_value(value, &target)?;
                let value = std::mem::replace(value, Expr::new(ExprKind::None, span));
                Ok((
                    ExprKind::Builtin { op: Builtin::VolatileWrite, args: vec![receiver, value] },
                    Type::Void,
                ))
            }
            _ => Err(Diagnostic::error(
                span,
                format!("`{}` has no method `{name}` taking these values", receiver.ty()),
            )
            .with_hint("pointers have `volatile_read()` and `volatile_write(x)`")),
        }
    }

    /// `mem.Arena`, whose `put` the compiler writes.
    pub(super) fn is_arena(&self, id: usize) -> bool {
        let def = &self.tables.types.structs[id];
        def.name == "Arena" && self.tables.module_paths[def.module] == "mem"
    }

    /// `mem.Ref[item]`, made now if needed.
    fn arena_ref(&mut self, item: Type, span: Span) -> Result<Type> {
        let template = self
            .tables
            .templates
            .list
            .iter()
            .position(|t| t.decl.name == "Ref" && self.tables.module_paths[t.module] == "mem");
        let template = template.expect("`mem.Ref` is declared with `mem.Arena`");
        let id = Templates::struct_for(&mut self.tables, template, vec![item], span)?;
        let name = self.tables.types.structs[id].name.clone();
        Ok(Type::Struct(Named { id, name }))
    }

    /// The `T` of a `mem.Ref[T]`.
    fn arena_item(&self, ty: &Type) -> Option<Type> {
        let Type::Struct(named) = ty else { return None };
        let (template, args) = self.tables.templates.origin(super::templates::Kind::Struct, named.id)?;
        let t = &self.tables.templates.list[template];
        (t.decl.name == "Ref" && self.tables.module_paths[t.module] == "mem").then(|| args[0].clone())
    }

    /// `a[r]` and `a[r, i]`: the item `r` refers to, checked when the program runs.
    pub(super) fn check_arena_index(&mut self, expr: &mut Expr) -> Result<Type> {
        let span = expr.span;
        self.manual_only("`a[r]`", span)?;
        let ExprKind::Index { base, index } = &mut expr.kind else { unreachable!("an index") };
        let (mut reference, mut position) =
            match std::mem::replace(index.as_mut(), Expr::new(ExprKind::None, span)).kind {
                ExprKind::Tuple(items) if items.len() == 2 => {
                    let mut items = items.into_iter();
                    (items.next().unwrap(), items.next().unwrap())
                }
                ExprKind::Tuple(_) => {
                    return Err(Diagnostic::error(
                        span,
                        "an arena is indexed by a `Ref`, and an item number: `a[r, 3]`",
                    ));
                }
                kind => {
                    let mut zero = Expr::new(ExprKind::Int(0), span);
                    zero.ty = Some(Type::Int(IntTy::Size));
                    (Expr { kind, ..*index.clone() }, zero)
                }
            };
        let ty = self.check_expr(&mut reference, None)?;
        let Some(item) = self.arena_item(&ty) else {
            return Err(Diagnostic::error(
                reference.span,
                format!("an arena is indexed by a `mem.Ref`, found `{ty}`"),
            ));
        };
        let wanted = Type::Int(IntTy::Size);
        let position_ty = self.check_expr(&mut position, Some(&wanted))?;
        if position_ty.as_int().is_none() {
            return Err(Diagnostic::error(
                position.span,
                format!("an item number is an integer, found `{position_ty}`"),
            ));
        }
        let arena = std::mem::replace(base.as_mut(), Expr::new(ExprKind::None, span));
        let mut at = Expr::new(
            ExprKind::Builtin { op: Builtin::ArenaAt, args: vec![arena, reference, position] },
            span,
        );
        at.ty = Some(Type::Ptr(Box::new(item.clone())));
        let mut zero = Expr::new(ExprKind::Int(0), span);
        zero.ty = Some(Type::Int(IntTy::Size));
        expr.kind = ExprKind::Index { base: Box::new(at), index: Box::new(zero) };
        Ok(item)
    }

    /// `a.put(value)`: the value moved into the arena, a `mem.Ref[T]` to it back.
    pub(super) fn check_arena_put(&mut self, expr: &mut Expr, span: Span) -> Result<Type> {
        self.manual_only("`put`", span)?;
        let ExprKind::Method { receiver, args, .. } = &mut expr.kind else { unreachable!("a method") };
        let place = self.place_of(receiver);
        if !place.as_ref().is_some_and(|p| p.mutable) {
            let shown = place.map_or("the arena".to_string(), |p| format!("`{}`", p.text));
            return Err(Diagnostic::error(
                receiver.span,
                format!("cannot put into {shown}: it is not `mut`"),
            ));
        }
        let [value] = args.as_mut_slice() else {
            return Err(Diagnostic::error(span, "`put` takes the value to move into the arena"));
        };
        // `const words: mem.Ref[vector[str]] = a.put(["a"])`: the value takes the type referred to.
        let wanted = self.expected_struct.take().and_then(|ty| self.arena_item(&ty));
        let ty = self.check_expr(value, wanted.as_ref())?;
        if matches!(ty, Type::Void | Type::Ref(..)) {
            return Err(Diagnostic::error(value.span, format!("a `{ty}` cannot be kept in an arena")));
        }
        self.consume(value)?;
        let receiver = std::mem::replace(receiver.as_mut(), Expr::new(ExprKind::None, span));
        let value = args.remove(0);
        expr.kind = ExprKind::Builtin { op: Builtin::ArenaPut, args: vec![receiver, value] };
        self.arena_ref(ty, span)
    }

    /// `asm`, in `manual` only: inputs are numbers or pointers; outputs are places of such types.
    pub(super) fn check_asm(&mut self, operands: &mut [AsmOperand], span: Span) -> Result<()> {
        if self.managed {
            return Err(Diagnostic::error(span, "`asm` is only for `manual` code"));
        }
        for operand in operands {
            let Some(value) = &mut operand.value else { continue };
            let ty = self.check_expr(value, None)?;
            if !(ty.is_numeric() || matches!(ty, Type::Bool | Type::Ptr(_))) {
                return Err(Diagnostic::error(
                    value.span,
                    format!("a register holds a number or a pointer, not `{ty}`"),
                ));
            }
            if operand.kind == AsmKind::In {
                continue;
            }
            let place = self.place_of(value).ok_or_else(|| {
                Diagnostic::error(operand.span, "an `out` operand is a variable, field or item")
            })?;
            if !place.mutable {
                return Err(Diagnostic::error(
                    value.span,
                    format!("`asm` writes `{}`, which is not mutable", place.text),
                )
                .with_hint("declare it with `mut`"));
            }
            self.forget_narrowing(place.var);
        }
        Ok(())
    }

    /// `ptr(&x)` and `ptr(&mut x)`: the address of a place, unchecked from then on.
    pub(super) fn check_address(&mut self, arg: &mut Expr, span: Span) -> Result<(Builtin, Type)> {
        self.manual_only("`ptr(&x)`", span)?;
        let ExprKind::AddrOf { mutable, inner } = &mut arg.kind else {
            return Err(Diagnostic::error(arg.span, "`ptr` takes the address of a place: `ptr(&x)`"));
        };
        let mutable = *mutable;
        let ty = self.check_expr(inner, None)?;
        let place = self.place_of(inner).ok_or_else(|| {
            Diagnostic::error(inner.span, "only variables, fields and items have an address")
        })?;
        if mutable && !place.mutable {
            return Err(Diagnostic::error(inner.span, format!("cannot take `&mut {}`", place.text)));
        }
        if mutable {
            self.forget_narrowing(place.var);
        }
        arg.ty = Some(Type::Ref(Box::new(ty.clone()), mutable));
        Ok((Builtin::PtrOf, Type::Ptr(Box::new(ty))))
    }

    /// `ptr[U](p)`: the same address, seen as pointing to a `U`.
    pub(super) fn check_pointer_cast(
        &mut self,
        target: &TypeExpr,
        arg: &mut Expr,
        span: Span,
    ) -> Result<(Builtin, Type)> {
        self.manual_only("`ptr[T](p)`", span)?;
        let target = self.resolve(target)?;
        let found = self.check_expr(arg, None)?;
        if !matches!(found, Type::Ptr(_)) {
            return Err(Diagnostic::error(
                arg.span,
                format!("`ptr[{target}](...)` converts a pointer, found `{found}`"),
            ));
        }
        Ok((Builtin::PtrCast, Type::Ptr(Box::new(target))))
    }

    /// `SIMD[T, N](a, b, ...)`: one value per lane, or one for all lanes.
    pub(super) fn check_simd_new(
        &mut self,
        type_args: &[TypeExpr],
        args: &mut [Expr],
        span: Span,
    ) -> Result<(Builtin, Type)> {
        let texpr = TypeExpr::Named { name: "SIMD".into(), args: type_args.to_vec(), span };
        let ty = self.resolve(&texpr)?;
        let Type::Simd(item, lanes) = &ty else { unreachable!("resolved as SIMD") };
        if args.len() != 1 && args.len() as u64 != *lanes {
            return Err(Diagnostic::error(
                span,
                format!("`{ty}(...)` takes one value for every lane, or one for all"),
            ));
        }
        for arg in args.iter_mut() {
            self.check_value(arg, item)?;
        }
        Ok((Builtin::SimdNew, ty))
    }
}
