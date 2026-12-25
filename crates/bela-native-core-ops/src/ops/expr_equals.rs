//! `Expr.equals(other, failing_expression=False)` and the `is_constant`
//! methods of `Expr`, `Pow`, `Number` and `Symbol` (SymPy 1.14's
//! `sympy/core/expr.py`, `power.py`, `numbers.py`, `symbol.py`), over the
//! engine's [`bela_core::Context::equals_full`] and
//! [`bela_core::Context::is_constant_full`].
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::{Constant, EqualsValue, Error, Node};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

pub static EXPR_EQUALS: Op = Op::method(
    "Expr.equals",
    "sympy.core.expr.Expr.equals",
    "Expr",
    &[
        pos("self", Ty::Basic),
        pos("other", Ty::Expr),
        opt("failing_expression", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    expr_equals,
);

/// Internal binding for the default scalar comparison inside a larger
/// equality protocol. This is not a separately registered operation.
#[doc(hidden)]
pub static COMPONENT_EQUALS: Op = Op {
    kernel: component_equals,
    ..EXPR_EQUALS
};

const IS_CONSTANT_PARAMS: &[crate::op::Param] = &[
    pos("self", Ty::Basic),
    varargs("wrt", Ty::Any),
    varkw("flags"),
];

pub static EXPR_IS_CONSTANT: Op = Op::method(
    "Expr.is_constant",
    "sympy.core.expr.Expr.is_constant",
    "Expr",
    IS_CONSTANT_PARAMS,
    Ty::Any,
    is_constant,
);

pub static POW_IS_CONSTANT: Op = Op::method(
    "Pow.is_constant",
    "sympy.core.power.Pow.is_constant",
    "Pow",
    IS_CONSTANT_PARAMS,
    Ty::Any,
    is_constant,
);

pub static NUMBER_IS_CONSTANT: Op = Op::method(
    "Number.is_constant",
    "sympy.core.numbers.Number.is_constant",
    "Number",
    IS_CONSTANT_PARAMS,
    Ty::Any,
    number_is_constant,
);

pub static SYMBOL_IS_CONSTANT: Op = Op::method(
    "Symbol.is_constant",
    "sympy.core.symbol.Symbol.is_constant",
    "Symbol",
    IS_CONSTANT_PARAMS,
    Ty::Any,
    is_constant,
);

/// `self.equals(other, failing_expression)`: `sympify(other)` (its errors
/// are SymPy's), False for anything that is not an `Expr`, then the
/// engine's proof.
fn expr_equals(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    compare(ctx, a, bela_core::Context::equals_full)
}

fn component_equals(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    compare(ctx, a, bela_simplify::equals::full::component_equality)
}

fn compare(
    ctx: &Ctx<'_>,
    a: &Args,
    compare: fn(
        &bela_core::Context,
        &bela_core::Expr,
        &bela_core::Expr,
        bool,
    ) -> bela_core::Result<EqualsValue>,
) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    let other = a.value(1);
    if matches!(other, Value::None) {
        // `sympify(None)` is None.
        return Ok(Value::Bool(false));
    }
    let other = match ctx.sympify(&other)? {
        Value::Expr(o) => o,
        _ => return Ok(Value::Bool(false)),
    };
    // An explicit immutable matrix is an `Expr` (a `MatrixExpr`): SymPy's
    // `self - other` raises.
    let class = bela_core::order::class_name(&other);
    if e != other && matches!(class, "ImmutableDenseMatrix" | "ImmutableSparseMatrix") {
        return Err(NativeError::Core(Error::Type(format!(
            "unsupported operand type(s) for +: '{class}' and '{}'",
            bela_core::order::class_name(&e)
        ))));
    }
    // A matrix expression less a scalar: `Add`'s error.
    if e != other
        && bela_core::kind::kind(&other) == bela_core::kind::Kind::Matrix
        && bela_core::kind::kind(&e) != bela_core::kind::Kind::Matrix
    {
        return Err(NativeError::Core(Error::Type(
            "Mix of Matrix and Scalar symbols".into(),
        )));
    }
    let failing = a.truthy(ctx, 2)?;
    Ok(
        match ctx
            .detached(|| compare(ctx.core, &e, &other, failing))
            .map_err(NativeError::Core)?
        {
            EqualsValue::True => Value::Bool(true),
            EqualsValue::False => Value::Bool(false),
            EqualsValue::Unknown => Value::None,
            EqualsValue::Diff(d) => Value::Expr(d),
        },
    )
}

/// `flags.get(name, default)`, read by its truth.
fn flag(ctx: &Ctx<'_>, a: &Args, name: &str, default: bool) -> Result<bool> {
    match a.varkw.iter().find(|(k, _)| k == name) {
        Some((_, v)) => ctx.truthy(v),
        None => Ok(default),
    }
}

/// `Number.is_constant(*wrt, **flags)`: True.
fn number_is_constant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    a.basic(ctx, 0)?;
    Ok(Value::Bool(true))
}

/// `e.is_constant(*wrt, **flags)` by the receiver's class (`Number`'s,
/// `Symbol`'s, `Pow`'s, else `Expr`'s), as a call on the object finds it.
fn is_constant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    if matches!(e.node(), Node::Number(_)) {
        return Ok(Value::Bool(true));
    }
    // `set(wrt)`: the SymPy objects among `wrt` (other values are in no
    // set of free symbols).
    let mut wrt = Vec::with_capacity(a.varargs.len());
    let mut others = vec![];
    for w in &a.varargs {
        match ctx.convert(w) {
            Ok(x) => wrt.push(x),
            Err(_) => others.push(w),
        }
    }
    let symbol = matches!(e.node(), Node::Symbol(_));
    if let Some(w) = others.first()
        && !symbol
        && !matches!(e.node(), Node::Pow(_))
    {
        // `wrt & free` is empty unless a SymPy object of `wrt` is free;
        // then SymPy reads `sym.kind` of every item.
        let free = ctx.core.free_symbols(&e);
        if !bela_core::assume::is_number(&e)
            && !free.is_empty()
            && wrt.iter().any(|x| free.contains(x))
        {
            return Err(NativeError::Core(Error::Attribute(format!(
                "'{}' object has no attribute 'kind'",
                ctx.host.type_name(w)
            ))));
        }
        if wrt.is_empty() {
            return Ok(Value::Bool(true));
        }
    }
    if symbol && wrt.is_empty() && !others.is_empty() {
        // `self not in wrt`
        return Ok(Value::Bool(true));
    }
    let simplify = flag(ctx, a, "simplify", true)?;
    let failing = flag(ctx, a, "failing_number", false)?;
    let r = ctx
        .detached(|| ctx.core.is_constant_full(&e, &wrt, simplify, failing))
        .map_err(NativeError::Core)?;
    Ok(constant_value(r))
}

fn constant_value(c: Constant) -> Value {
    match c {
        Constant::True => Value::Bool(true),
        Constant::False => Value::Bool(false),
        Constant::Unknown => Value::None,
        Constant::Failing(n) => Value::Expr(n),
    }
}
