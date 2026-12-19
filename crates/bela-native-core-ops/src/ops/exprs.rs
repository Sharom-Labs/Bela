//! `Expr`'s own methods that are one engine operation (or another table
//! operation) of the receiver: order terms (`removeO`, `getO`, `getn`),
//! `normal`, the kind predicates (`is_polynomial`, ...), `taylor_term`,
//! `dir`, `factor`, `separate`, `conjugate`/`transpose`/`adjoint`,
//! `as_expr`; `Order`'s `removeO`/`getO` and `Limit.doit`.

use bela_core::build_predicates::ExprKind;
use bela_core::{Error, Expr, Func};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

const SELF: Param = pos("self", Ty::Basic);

macro_rules! method {
    ($stat:ident, $name:literal, $class:literal, $home:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method($name, $home, $class, $params, Ty::Any, $kernel);
    };
}

method!(
    EXPR_REMOVEO,
    "Expr.removeO",
    "Expr",
    "sympy.core.expr.Expr.removeO",
    &[SELF],
    remove_o
);
method!(
    EXPR_GETO,
    "Expr.getO",
    "Expr",
    "sympy.core.expr.Expr.getO",
    &[SELF],
    get_o
);
method!(
    EXPR_GETN,
    "Expr.getn",
    "Expr",
    "sympy.core.expr.Expr.getn",
    &[SELF],
    getn
);
method!(
    EXPR_NORMAL,
    "Expr.normal",
    "Expr",
    "sympy.core.expr.Expr.normal",
    &[SELF],
    normal
);
method!(
    EXPR_IS_POLYNOMIAL,
    "Expr.is_polynomial",
    "Expr",
    "sympy.core.expr.Expr.is_polynomial",
    &[SELF, varargs("syms", Ty::Expr)],
    |c, a| expr_kind(c, a, ExprKind::Polynomial)
);
method!(
    EXPR_IS_RATIONAL_FUNCTION,
    "Expr.is_rational_function",
    "Expr",
    "sympy.core.expr.Expr.is_rational_function",
    &[SELF, varargs("syms", Ty::Expr)],
    |c, a| expr_kind(c, a, ExprKind::RationalFunction)
);
method!(
    EXPR_IS_ALGEBRAIC_EXPR,
    "Expr.is_algebraic_expr",
    "Expr",
    "sympy.core.expr.Expr.is_algebraic_expr",
    &[SELF, varargs("syms", Ty::Expr)],
    |c, a| expr_kind(c, a, ExprKind::AlgebraicExpr)
);
method!(
    EXPR_TAYLOR_TERM,
    "Expr.taylor_term",
    "Expr",
    "sympy.core.expr.Expr.taylor_term",
    &[
        SELF,
        pos("n", Ty::Int),
        pos("x", Ty::Basic),
        varargs("previous_terms", Ty::Any)
    ],
    taylor_term
);
method!(
    EXPR_DIR,
    "Expr.dir",
    "Expr",
    "sympy.core.expr.Expr.dir",
    &[SELF, pos("x", Ty::Basic), pos("cdir", Ty::Basic)],
    dir
);
method!(
    EXPR_FACTOR,
    "Expr.factor",
    "Expr",
    "sympy.core.expr.Expr.factor",
    &[SELF, varargs("gens", Ty::Any), varkw("args")],
    factor
);
method!(
    EXPR_SEPARATE,
    "Expr.separate",
    "Expr",
    "sympy.core.expr.Expr.separate",
    &[
        SELF,
        opt("deep", Ty::Truthy, Lit::Bool(false)),
        opt("force", Ty::Truthy, Lit::Bool(false))
    ],
    separate
);
method!(
    EXPR_CONJUGATE,
    "Expr.conjugate",
    "Expr",
    "sympy.core.expr.Expr.conjugate",
    &[SELF],
    |c, a| apply(c, a, Func::Conjugate)
);
method!(
    EXPR_TRANSPOSE,
    "Expr.transpose",
    "Expr",
    "sympy.core.expr.Expr.transpose",
    &[SELF],
    |c, a| apply(c, a, Func::Transpose)
);
method!(
    EXPR_ADJOINT,
    "Expr.adjoint",
    "Expr",
    "sympy.core.expr.Expr.adjoint",
    &[SELF],
    |c, a| apply(c, a, Func::Adjoint)
);
method!(
    EXPR_AS_EXPR,
    "Expr.as_expr",
    "Expr",
    "sympy.core.expr.Expr.as_expr",
    &[SELF, varargs("gens", Ty::Any)],
    |_, a| Ok(a.value(0))
);
method!(
    LIMIT_DOIT,
    "Limit.doit",
    "Limit",
    "sympy.series.limits.Limit.doit",
    &[SELF, varkw("hints")],
    limit_doit
);
method!(
    ORDER_REMOVEO,
    "Order.removeO",
    "Order",
    "sympy.series.order.Order.removeO",
    &[SELF],
    |c, _| Ok(Value::Expr(c.core.zero()))
);
method!(
    ORDER_GETO,
    "Order.getO",
    "Order",
    "sympy.series.order.Order.getO",
    &[SELF],
    |_, a| Ok(a.value(0))
);

fn receiver(ctx: &Ctx<'_>, a: &Args) -> Result<Expr> {
    a.basic(ctx, 0)
}

/// `Limit(...).doit(deep=True)` (the other hints are not read).
fn limit_doit(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let deep = match crate::context::options::option(&a.varkw, "deep") {
        Some(v) => ctx.truthy(v)?,
        None => true,
    };
    let e = receiver(ctx, a)?;
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.limit_doit(&e, deep))?))
}

fn remove_o(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.remove_o(&receiver(ctx, a)?)))
}

fn get_o(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(ctx
        .core
        .get_o(&receiver(ctx, a)?)
        .map_or(Value::None, Value::Expr))
}

fn getn(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = receiver(ctx, a)?;
    let c = ctx.core;
    Ok(ctx
        .detached(|| c.getn(&e))?
        .map_or(Value::None, Value::Expr))
}

fn normal(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(ctx.core.normal_pub(&receiver(ctx, a)?)))
}

fn expr_kind(ctx: &Ctx<'_>, a: &Args, kind: ExprKind) -> Result<Value> {
    let e = receiver(ctx, a)?;
    let syms = a
        .varargs
        .iter()
        .map(|s| ctx.sympify_expr(s))
        .collect::<Result<Vec<_>>>()?;
    Ok(ctx
        .core
        .is_expr_kind(&e, &syms, kind)
        .map_or(Value::None, Value::Bool))
}

/// `e.taylor_term(n, x)` for an expression without its own: the `n`th
/// derivative at 0 times `x**n/n!`.
fn taylor_term(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = receiver(ctx, a)?;
    let n = ctx.index(&a.value(1), "n")?;
    if n < 0 {
        // `diff(_x, n)`: Derivative's count check.
        return Err(NativeError::Core(Error::InvalidArgument(
            "order of differentiation must be nonnegative".into(),
        )));
    }
    let n = u32::try_from(n)
        .map_err(|_| NativeError::Core(Error::Overflow("int too big to convert".into())))?;
    let x = a.basic(ctx, 2)?;
    let r = ctx.detached(|| {
        let c = e.context();
        let d = c.dummy(Some("x"), &[], None)?;
        // self.subs(x, _x).diff(_x, n): one derivative of order n
        let t = c.subs(&e, &x, &d)?;
        let t = c.derivative(&t, &[(d.clone(), c.integer(i64::from(n)))], true)?;
        let t = c.subs(&c.subs(&t, &d, &x)?, &x, &c.zero())?;
        let factorial = c.func(Func::Factorial, &[c.integer(i64::from(n))])?;
        let scale = c.div(&c.one(), &factorial)?;
        c.mul([t, c.pow(&x, &c.integer(i64::from(n)))?, scale])
    })?;
    Ok(Value::Expr(r))
}

fn dir(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = receiver(ctx, a)?;
    let (x, cdir) = (a.basic(ctx, 1)?, a.basic(ctx, 2)?);
    let c = ctx.core;
    Ok(Value::Expr(ctx.detached(|| c.dir(&e, &x, &cdir))?))
}

/// `factor(self, *gens, **args)`.
fn factor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut positional = vec![a.value(0)];
    positional.extend(a.varargs.iter().cloned());
    let op = &crate::ops::polys::FACTOR;
    op.run(ctx, &bind(op, positional, a.varkw.clone())?)
}

/// `expand_power_base(self, deep=deep, force=force)`.
fn separate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = &crate::ops::expand::EXPAND_POWER_BASE;
    let kw = vec![("deep", a.value(1)), ("force", a.value(2))];
    op.run(ctx, &bind(op, vec![a.value(0)], kw)?)
}

/// `f(self)` for the built-in function `f`, evaluated unless evaluation
/// is off.
fn apply(ctx: &Ctx<'_>, a: &Args, f: Func) -> Result<Value> {
    let e = vec![receiver(ctx, a)?];
    let c = ctx.core;
    Ok(Value::Expr(if bela_core::parameters::evaluate() {
        c.func(f, &e)?
    } else {
        c.func_unevaluated(f, &e)?
    }))
}
