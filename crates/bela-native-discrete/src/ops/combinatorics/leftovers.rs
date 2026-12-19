//! Remaining value-representable combinatorics operations.

use bela_combinatorics::{
    perm::{self, forms},
    prufer as pr,
};
use bela_core::{Error, Func};

use super::support::*;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Ty, pos, varargs};
use crate::value::Value;

macro_rules! static_method {
    ($id:ident, $class:literal, $module:literal, $name:literal, [$($p:expr),*], $kernel:expr) => {
        pub static $id: Op = Op::method(concat!($class, ".", $name),
            concat!("sympy.combinatorics.", $module, ".", $class, ".", $name),
            $class, &[$($p),*], Ty::Any, $kernel).staticmethod();
    }
}

static_method!(
    EDGES,
    "Prufer",
    "prufer",
    "edges",
    [varargs("runs", Ty::Any)],
    |ctx, a| {
        if a.varargs.is_empty() {
            return Err(Error::Index("tuple index out of range".into()).into());
        }
        let rows = a
            .varargs
            .iter()
            .map(|r| i64_list(ctx, r))
            .collect::<Result<Vec<_>>>()?;
        if rows[0].is_empty() {
            return Err(Error::Index("list index out of range".into()).into());
        }
        if rows.iter().all(|r| r.len() < 2) {
            return Err(Error::Type(
                "unsupported operand type(s) for +: 'NoneType' and 'int'".into(),
            )
            .into());
        }
        let (edges, n) = pr::edges(&rows).map_err(cerr)?;
        Ok(Value::Tuple(vec![
            Value::List(
                edges
                    .iter()
                    .map(|r| Value::List(r.iter().copied().map(Value::int).collect()))
                    .collect(),
            ),
            Value::int(n),
        ]))
    }
);

static_method!(
    TO_TREE,
    "Prufer",
    "prufer",
    "to_tree",
    [pos("prufer", Ty::Any)],
    |ctx, a| {
        let seq = items(ctx, &a.value(0))?;
        let ns = seq
            .iter()
            .map(|v| py_i64(ctx, v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::List(
            pr::to_tree(&ns)
                .into_iter()
                .enumerate()
                .map(|(i, edge)| {
                    Value::List(
                        edge.into_iter()
                            .map(|node| match node {
                                pr::Node::Seq(_) => seq[i].clone(),
                                pr::Node::Count(n) => Value::int(n),
                            })
                            .collect(),
                    )
                })
                .collect(),
        ))
    }
);

pub static TO_PRUFER: Op = Op::method(
    "Prufer.to_prufer", "sympy.combinatorics.prufer.Prufer.to_prufer", "Prufer",
    &[pos("tree", Ty::Any), pos("n", Ty::Any)], Ty::Any, |ctx, a| {
        let tree = a.value(0);
        let mut rows = items(ctx, &tree)?;
        let mut parsed = Vec::new();
        for row in &rows {
            let r = items(ctx, row)?;
            if r.len() < 2 { return Err(Error::Index("list index out of range".into()).into()); }
            parsed.push([py_i64(ctx, &r[0])?, py_i64(ctx, &r[1])?]);
        }
        let n = py_i64(ctx, &a.value(1))?;
        let mut result = Vec::new();
        for (v, deleted) in pr::to_prufer_steps(&parsed, n) {
            let Some(i) = deleted else {
                return Err(if parsed.is_empty() {
                    Error::UnboundLocal("cannot access local variable 'edge' where it is not associated with a value".into())
                } else {
                    Error::InvalidArgument("list.remove(x): x not in list".into())
                }.into());
            };
            let edge = rows.remove(i);
            let cells = items(ctx, &edge)?;
            let value = match v {
                None => Value::None,
                Some(n) => cells.into_iter().take(2).find(|v| py_i64(ctx, v).ok() == Some(n)).unwrap(),
            };
            // Host containers retain the documented destructive conversion.
            // Native C containers are owned snapshots, as with other list APIs.
            if matches!(tree, Value::Tuple(_)) {
                return Err(Error::Attribute("'tuple' object has no attribute 'remove'".into()).into());
            }
            if matches!(tree, Value::Foreign(_)) {
                ctx.host.call_method(&tree, "remove", vec![edge], vec![])?;
            }
            result.push(value);
        }
        Ok(Value::List(result))
    }
).staticmethod().borrow_objects();

pub static PRUFER_RANK: Op = Op::method(
    "Prufer.prufer_rank",
    "sympy.combinatorics.prufer.Prufer.prufer_rank",
    "Prufer",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| ctx.host.get_attr(&a.value(0), "rank"),
);

fn operand_af(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Vec<usize>>> {
    if let Some(p) = try_af(ctx, value)? {
        return Ok(Some(p));
    }
    if ctx.host.flag(value, "is_Permutation") {
        let expr = ctx.host.convert(ctx.core, value)?;
        return try_af(ctx, &Value::Expr(expr));
    }
    Ok(None)
}

fn permutation_arg(ctx: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    if let Some(p) = operand_af(ctx, value)? {
        return Ok(p);
    }
    if ctx.items(value)?.is_some() {
        let seq = items(ctx, value)?;
        if seq
            .first()
            .is_some_and(|v| ctx.items(v).ok().flatten().is_some())
        {
            return forms::from_cycles(
                &seq.iter()
                    .map(|r| i64_list(ctx, r))
                    .collect::<Result<Vec<_>>>()?,
                None,
            )
            .map_err(cerr);
        }
        return forms::from_array(
            &seq.iter()
                .map(|v| py_i64(ctx, v))
                .collect::<Result<Vec<_>>>()?,
            None,
        )
        .map_err(cerr);
    }
    forms::identity_upto(py_i64(ctx, value)?, None).map_err(cerr)
}

fn result_like(ctx: &Ctx<'_>, proto: &Value, af: &[usize]) -> Result<Value> {
    if matches!(proto, Value::Expr(_)) {
        perm_like(ctx, proto, af)
    } else {
        perm_of_class(ctx, &ctx.host.class_of(proto)?, af)
    }
}

pub static RMUL: Op = Op::method(
    "Permutation.rmul",
    "sympy.combinatorics.permutations.Permutation.rmul",
    "Permutation",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let Some(first) = a.varargs.first() else {
            return Err(Error::Index("tuple index out of range".into()).into());
        };
        if a.varargs.len() == 1 {
            return Ok(first.clone());
        }
        let mut result = first.clone();
        for arg in &a.varargs[1..] {
            if let Some(left) = operand_af(ctx, arg)? {
                let right = operand_af(ctx, &result)?.ok_or_else(|| {
                    NativeError::Core(Error::Attribute(format!(
                        "'{}' object has no attribute 'array_form'",
                        ctx.host.type_name(&result)
                    )))
                })?;
                result = result_like(ctx, arg, &perm::mul(&left, &right))?;
            } else if let Some(right) = operand_af(ctx, &result)? {
                let left = permutation_arg(ctx, arg)?;
                result = result_like(ctx, &result, &perm::mul(&left, &right))?;
            } else {
                result = ctx.host.mul(ctx.core, arg, &result)?;
            }
        }
        Ok(result)
    },
)
.staticmethod()
.fast(crate::op::Fast::SingleArgIdentity);

fn range_index(ctx: &Ctx<'_>, value: &Value) -> Result<i64> {
    ctx.host.index_integer(value)?.to_i64().ok_or_else(|| {
        Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
    })
}

pub static RANDOM_BITSTRING: Op = Op::function(
    "random_bitstring",
    "sympy.combinatorics.graycode.random_bitstring",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = range_index(ctx, &a.value(0))?.max(0) as usize;
        let mut out = String::with_capacity(n);
        if n != 0 {
            let mut rng = ctx.host.stdlib_index_rng()?;
            for _ in 0..n {
                out.push(
                    *['0', '1']
                        .get(rng.below(2)?)
                        .ok_or_else(|| Error::Index("string index out of range".into()))?,
                );
            }
        }
        Ok(Value::str(&out))
    },
);

pub static SYMMETRIC_ORDER: Op = Op::method(
    "SymmetricPermutationGroup.order",
    "sympy.combinatorics.perm_groups.SymmetricPermutationGroup.order",
    "SymmetricPermutationGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = a.value(0);
        let degree = if let Value::Expr(e) = &this {
            e.args().first().cloned().ok_or_else(|| {
                NativeError::Core(Error::Attribute(
                    "'int' object has no attribute '_order'".into(),
                ))
            })?
        } else {
            ctx.sympify_expr(&ctx.host.get_attr(&this, "degree")?)?
        };
        Ok(Value::Expr(ctx.core.func(Func::Factorial, &[degree])?))
    },
);
