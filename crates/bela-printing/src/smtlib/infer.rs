//! `_auto_infer_smtlib_types`: the types of the symbols of a system, from
//! how they are used.
//!
//! - A symbol alone, or an argument of a Boolean function, is `bool`.
//! - A symbol passed for a `bool` / `int` parameter of a function in the
//!   symbol table is that type.
//! - An integer symbol is `int`; a real one that isn't integer, `float`.
//! - In `Eq(X, Y)` with `X` a symbol, `X` takes `Y`'s type.

use std::collections::HashSet;

use crate::assume::{Fact, ask};
use crate::expr::{Compound, Expr, Node};
use crate::hash::{ExprSet, MixBuildHasher};
use crate::order::sympy_args;
use crate::traverse::post_order;

use super::{
    Key, SmtError, SmtResult, SymKind, SymVal, SymbolTable, TypeKey, class_key, is_a,
    is_boolean_attr, is_function,
};

/// The distinct nodes of `exprs` that satisfy `keep` (SymPy's `atoms`).
pub(crate) fn atoms(exprs: &[Expr], keep: impl Fn(&Expr) -> bool) -> Vec<Expr> {
    if !exprs.iter().any(|e| e.has_opaque()) {
        return post_order(exprs).into_iter().filter(|e| keep(e)).collect();
    }
    // The source printer walks the custom node's arguments, not its free
    // symbols: bound variables still need sorts but are not declared at
    // top level. An extension can set `_args` after calling Boolean.__new__.
    let mut seen = HashSet::<usize, MixBuildHasher>::default();
    let mut emitted = ExprSet::default();
    let mut out = Vec::new();
    let mut stack: Vec<_> = exprs.iter().rev().map(|e| (e.clone(), false)).collect();
    while let Some((e, expanded)) = stack.pop() {
        if expanded {
            if keep(&e) && emitted.insert(e.clone()) {
                out.push(e);
            }
        } else if seen.insert(e.id()) {
            let args = match e.node() {
                Node::Opaque(class, _) => class.def().runtime_args(&e),
                _ => None,
            };
            let args = args.as_deref().unwrap_or_else(|| e.args());
            stack.push((e.clone(), true));
            stack.extend(args.iter().rev().map(|a| (a.clone(), false)));
        }
    }
    out
}

pub(crate) fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

/// `safe_update(syms, inf)`.
fn safe_update(table: &mut SymbolTable, syms: &[Expr], inf: &SymVal) -> SmtResult<()> {
    for s in syms {
        let key = Key::Expr(s.clone());
        match table.get(&key) {
            None => table.insert(key, inf.clone()),
            Some(old) if old != inf => {
                return Err(SmtError::Conflict {
                    sym: s.clone(),
                    old: old.clone(),
                    new: inf.clone(),
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// The symbols passed for the parameters of type `t` of the functions of
/// the symbol table.
fn param_symbols(exprs: &[Expr], table: &SymbolTable, t: &TypeKey) -> Vec<Expr> {
    let mut out = Vec::new();
    for f in atoms(exprs, |e| is_a(e, "Function")) {
        let Some(params) = table.get(&class_key(&f)).and_then(SymVal::args) else {
            continue;
        };
        for (a, p) in sympy_args(&f).iter().zip(params) {
            if is_symbol(a) && p == t {
                out.push(a.clone());
            }
        }
    }
    out
}

/// `_auto_infer_smtlib_types(*exprs, symbol_table=table)`.
pub fn infer_types(exprs: &[Expr], table: &SymbolTable) -> SmtResult<SymbolTable> {
    let mut t = table.clone();
    let boolean = SymVal::of(TypeKey::Bool);
    let int = SymVal::of(TypeKey::Int);
    let float = SymVal::of(TypeKey::Float);

    let alone: Vec<Expr> = exprs.iter().filter(|e| is_symbol(e)).cloned().collect();
    safe_update(&mut t, &alone, &boolean)?;

    let mut in_bool = Vec::new();
    for f in atoms(exprs, |e| is_a(e, "BooleanFunction")) {
        in_bool.extend(sympy_args(&f).into_iter().filter(is_symbol));
    }
    safe_update(&mut t, &in_bool, &boolean)?;

    let bool_params = param_symbols(exprs, &t, &TypeKey::Bool);
    safe_update(&mut t, &bool_params, &boolean)?;
    let int_params = param_symbols(exprs, &t, &TypeKey::Int);
    safe_update(&mut t, &int_params, &int)?;

    let symbols = atoms(exprs, is_symbol);
    let integer = |s: &Expr| ask(s, Fact::Integer) == Some(true);
    let ints: Vec<Expr> = symbols.iter().filter(|s| integer(s)).cloned().collect();
    safe_update(&mut t, &ints, &int)?;
    let reals: Vec<Expr> = symbols
        .iter()
        .filter(|s| ask(s, Fact::Real) == Some(true) && !integer(s))
        .cloned()
        .collect();
    safe_update(&mut t, &reals, &float)?;

    // The equality relation rule.
    let rels: Vec<Vec<Expr>> = atoms(exprs, |e| {
        matches!(e.node(), Node::Compound(Compound::Equality, _))
    })
    .iter()
    .map(sympy_args)
    .collect();
    let pairs: Vec<(Expr, Expr)> = rels
        .iter()
        .filter(|r| is_symbol(&r[0]))
        .map(|r| (r[0].clone(), r[1].clone()))
        .chain(
            rels.iter()
                .filter(|r| is_symbol(&r[1]))
                .map(|r| (r[1].clone(), r[0].clone())),
        )
        .collect();
    for (infer, reltd) in pairs {
        if let Some(inf) = related_type(&t, &infer, &reltd)? {
            safe_update(&mut t, &[infer], &inf)?;
        }
    }
    Ok(t)
}

/// The type `infer` takes from `Eq(infer, reltd)`.
fn related_type(t: &SymbolTable, infer: &Expr, reltd: &Expr) -> SmtResult<Option<SymVal>> {
    if let Some(v) = t.get(&Key::Expr(infer.clone())) {
        return Ok(Some(v.clone()));
    }
    if let Some(v) = t.get(&Key::Expr(reltd.clone())) {
        return Ok(Some(v.clone()));
    }
    if is_function(reltd)
        && let Some(v) = t.get(&class_key(reltd))
    {
        // `__args__[-1]` (the bindings index other objects alike as types
        // and as values).
        let Some(args) = v.args() else {
            return Err(SmtError::NoArgs(v.clone()));
        };
        return Ok(match args.last() {
            Some(TypeKey::Other(i)) => Some(SymVal {
                kind: SymKind::Type(TypeKey::Other(*i)),
                id: Some(*i),
            }),
            Some(r) => Some(SymVal::of(r.clone())),
            None => return Err(SmtError::IndexError),
        });
    }
    Ok(if is_boolean_attr(reltd) {
        Some(SymVal::of(TypeKey::Bool))
    } else if ask(reltd, Fact::Integer) == Some(true)
        || matches!(
            reltd.node(),
            Node::Number(crate::number::Number::Integer(_))
        )
    {
        Some(SymVal::of(TypeKey::Int))
    } else if ask(reltd, Fact::Real) == Some(true) {
        Some(SymVal::of(TypeKey::Float))
    } else {
        None
    })
}
