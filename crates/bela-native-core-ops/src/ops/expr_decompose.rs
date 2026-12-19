//! `Expr`'s generic decompositions (SymPy 1.14's `sympy/core/expr.py`;
//! `Add` and `Mul` define their own): `as_coeff_mul`, `primitive` and
//! `args_cnc`.

use bela_core::assume::{Fact, ask};
use bela_core::{Expr, Node, Number};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

pub static EXPR_AS_COEFF_MUL: Op = Op::method(
    "Expr.as_coeff_mul",
    "sympy.core.expr.Expr.as_coeff_mul",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("deps", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    as_coeff_mul,
);
pub static EXPR_PRIMITIVE: Op = Op::method(
    "Expr.primitive",
    "sympy.core.expr.Expr.primitive",
    "Expr",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    primitive,
);
pub static EXPR_ARGS_CNC: Op = Op::method(
    "Expr.args_cnc",
    "sympy.core.expr.Expr.args_cnc",
    "Expr",
    &[
        pos("self", Ty::Basic),
        opt("cset", Ty::Truthy, Lit::Bool(false)),
        opt("warn", Ty::Truthy, Lit::Bool(true)),
        opt("split_1", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    args_cnc,
);

/// `as_coeff_mul(*deps)`: `(self, ())` when `self` has none of `deps`,
/// else `(S.One, (self,))`.
fn as_coeff_mul(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    if !a.varargs.is_empty() {
        let mut args = vec![e.clone()];
        args.extend(a.varargs.iter().cloned());
        let has = crate::bind::run_op(ctx, &crate::ops::basic::HAS, args, vec![])?;
        if !ctx.truthy(&has)? {
            return Ok(Value::Tuple(vec![e, Value::Tuple(vec![])]));
        }
    }
    let one = Value::Expr(ctx.core.integer(1));
    Ok(Value::Tuple(vec![one, Value::Tuple(vec![e])]))
}

/// `primitive()`: `(c, p)` with `self == c*p` and `c` a positive
/// Rational (`(1, 0)` for zero).
fn primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.value(0);
    if !ctx.truthy(&e)? {
        let c = ctx.core;
        return Ok(Value::Tuple(vec![
            Value::Expr(c.integer(1)),
            Value::Expr(c.integer(0)),
        ]));
    }
    let (c, r) = ctx.host.as_coeff_mul(ctx.core, &e, true)?;
    let negative = matches!(&c, Value::Expr(x) if ask(x, Fact::Negative) == Some(true));
    if negative {
        let m1 = Value::Expr(ctx.core.integer(-1));
        let c = ctx.host.mul(ctx.core, &m1, &c)?;
        let r = ctx.host.mul(ctx.core, &m1, &r)?;
        return Ok(Value::Tuple(vec![c, r]));
    }
    Ok(Value::Tuple(vec![c, r]))
}

/// `e.is_Number`: a number, or `oo`, `-oo`, `zoo` or `nan`.
fn is_number(e: &Expr) -> bool {
    use bela_core::Special;
    e.as_number().is_some()
        || matches!(
            e.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            )
        )
}

/// `args_cnc(cset=False, warn=True, split_1=True)`: `[commutative
/// factors, noncommutative factors]` of `Mul.make_args(self)`; a
/// negative leading number other than -1 is split off as -1 (with
/// `split_1`); with `cset` the commutative part is a set (repeated
/// factors a `ValueError` with `warn`).
fn args_cnc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.convert(&a.value(0))?;
    let (cset, warn, split_1) = (
        ctx.truthy(&a.value(1))?,
        ctx.truthy(&a.value(2))?,
        ctx.truthy(&a.value(3))?,
    );
    let (c, nc) = args_cnc_of(ctx, &e, cset, warn, split_1)?;
    let list = |xs: Vec<Expr>| Value::List(xs.into_iter().map(Value::Expr).collect());
    Ok(Value::List(vec![
        if cset {
            Value::Set(c.into_iter().map(Value::Expr).collect())
        } else {
            list(c)
        },
        list(nc),
    ]))
}

/// [`args_cnc`]'s parts: the commutative factors (distinct, with `cset`)
/// and the noncommutative ones.
pub fn args_cnc_of(
    ctx: &Ctx<'_>,
    e: &Expr,
    cset: bool,
    warn: bool,
    split_1: bool,
) -> Result<(Vec<Expr>, Vec<Expr>)> {
    let e = e.clone();
    // `Mul.make_args` is `isinstance(expr, Mul)` (subclasses included).
    let args: Vec<Expr> = make_args(&e, true);
    let split = args
        .iter()
        .position(|x| ask(x, Fact::Commutative) != Some(true))
        .unwrap_or(args.len());
    let mut c = args;
    let nc = c.split_off(split);
    if split_1
        && let Some(c0) = c.first()
        && is_number(c0)
        && ask(c0, Fact::ExtendedNegative) == Some(true)
        && !matches!(c0.as_number(), Some(Number::Integer(i)) if i.to_i64() == Some(-1))
    {
        let m1 = ctx.core.integer(-1);
        let neg = ctx.core.mul([m1.clone(), c0.clone()])?;
        c.splice(0..1, [m1, neg]);
    }
    if !cset {
        return Ok((c, nc));
    }
    let mut set: Vec<Expr> = Vec::with_capacity(c.len());
    for x in &c {
        if !set.contains(x) {
            set.push(x.clone());
        }
    }
    if !c.is_empty() && warn && set.len() != c.len() {
        let own = e.args();
        let repeated: Vec<String> = set
            .iter()
            .filter(|x| own.iter().filter(|o| o == x).count() > 1)
            .map(bela_core::display::to_str)
            .collect();
        return Err(crate::error::NativeError::Core(
            bela_core::Error::InvalidArgument(format!(
                "repeated commutative arguments: [{}]",
                repeated.join(", ")
            )),
        ));
    }
    Ok((set, nc))
}

pub static EXPR_AS_INDEPENDENT: Op = Op::method(
    "Expr.as_independent",
    "sympy.core.expr.Expr.as_independent",
    "Expr",
    &[
        pos("self", Ty::Basic),
        varargs("deps", Ty::Any),
        varkw("hint"),
    ],
    Ty::Any,
    as_independent,
);

/// `isinstance(e, Add)` (`Mul` with `mul`), subclasses included (a host
/// class, `MatAdd`/`MatMul`).
pub fn is_assoc(e: &Expr, mul: bool) -> bool {
    match e.node() {
        Node::Add(_) => !mul,
        Node::Mul(_) => mul,
        Node::Opaque(c, _) => c.def().assoc_is_mul() == Some(mul),
        Node::Number(_) | Node::Symbol(_) | Node::Pow(_) | Node::Func(..) => false,
        _ => bela_printing::mro::mro(e).contains(&if mul { "Mul" } else { "Add" }),
    }
}

/// `Add.make_args(e)` (`Mul.make_args` with `mul`): the arguments of an
/// instance of the class, else `[e]`.
pub fn make_args(e: &Expr, mul: bool) -> Vec<Expr> {
    match e.node() {
        Node::Opaque(c, _) if c.def().assoc_is_mul() == Some(mul) => e.args().to_vec(),
        _ if is_assoc(e, mul) => bela_core::order::sympy_args(e),
        _ => vec![e.clone()],
    }
}

/// `as_independent(*deps, **hint)`: `(independent, dependent)` parts of
/// `self` with respect to `deps`, as terms of a sum (`as_Add`, by default
/// for an `Add`) or factors of a product. A `Symbol` dependency counts
/// only as a free symbol; any other through `has`.
fn as_independent(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let c = ctx.core;
    let e = a.basic(ctx, 0)?;
    if e.is_zero() && matches!(e.as_number(), Some(Number::Integer(_))) {
        return Ok(Value::Tuple(vec![Value::Expr(e.clone()), Value::Expr(e)]));
    }
    let as_add = match a.varkw.iter().find(|(k, _)| k == "as_Add") {
        Some((_, v)) => ctx.truthy(v)?,
        None => is_assoc(&e, false),
    };
    let (mut sym, mut other) = (vec![], vec![]);
    for d in &a.varargs {
        match d {
            Value::Expr(x) if matches!(x.node(), Node::Symbol(_)) => sym.push(x.clone()),
            _ => other.push(d.clone()),
        }
    }
    let has = |t: &Expr| -> Result<bool> {
        if !other.is_empty() {
            let mut args = vec![Value::Expr(t.clone())];
            args.extend(other.iter().cloned());
            let r = crate::bind::run_op(ctx, &crate::ops::basic::HAS, args, vec![])?;
            if ctx.truthy(&r)? {
                return Ok(true);
            }
        }
        if sym.is_empty() {
            return Ok(false);
        }
        let free = c.free_symbols(t);
        Ok(sym.iter().any(|s| free.contains(s)))
    };
    // `want is func`: exactly `Add` or `Mul` (a subclass such as `MatAdd`
    // is whole, against `want.identity`).
    let wanted = if as_add {
        matches!(e.node(), Node::Add(_))
    } else {
        matches!(e.node(), Node::Mul(_))
    };
    if !wanted {
        let identity = Value::Expr(c.integer(i64::from(!as_add)));
        let e = Value::Expr(e.clone());
        return Ok(Value::Tuple(if has(&a.basic(ctx, 0)?)? {
            vec![identity, e]
        } else {
            vec![e, identity]
        }));
    }
    let (args, nc): (Vec<Expr>, Vec<Expr>) = if as_add {
        (bela_core::order::sympy_args(&e), vec![])
    } else {
        let r = crate::bind::run_op(ctx, &EXPR_ARGS_CNC, vec![Value::Expr(e.clone())], vec![])?;
        let Value::List(parts) = r else {
            unreachable!("args_cnc returns a list")
        };
        let exprs = |v: &Value| -> Vec<Expr> {
            match v {
                Value::List(xs) => xs
                    .iter()
                    .filter_map(|x| match x {
                        Value::Expr(e) => Some(e.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => vec![],
            }
        };
        (exprs(&parts[0]), exprs(&parts[1]))
    };
    let (mut depend, mut indep) = (vec![], vec![]);
    for t in args {
        if has(&t)? {
            depend.push(t);
        } else {
            indep.push(t);
        }
    }
    let node = Value::Expr(e.clone());
    let rebuild = |xs: Vec<Expr>| {
        ctx.host
            .rebuild(c, &node, xs.into_iter().map(Value::Expr).collect())
    };
    if as_add {
        let dep = c.unevaluated_add(depend);
        return Ok(Value::Tuple(vec![rebuild(indep)?, Value::Expr(dep)]));
    }
    // Noncommutative factors: stop at the first dependent one.
    let has_nc = !nc.is_empty();
    let mut rest = nc.into_iter();
    while let Some(f) = rest.next() {
        if has(&f)? {
            depend.push(f);
            depend.extend(rest.by_ref());
            break;
        }
        indep.push(f);
    }
    let dep = if has_nc {
        c.mul_unevaluated(depend)?
    } else {
        c.unevaluated_mul(depend)
    };
    Ok(Value::Tuple(vec![rebuild(indep)?, Value::Expr(dep)]))
}
