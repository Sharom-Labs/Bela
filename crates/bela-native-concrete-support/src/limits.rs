//! `sympy.concrete.expr_with_limits`: `_process_limits` and
//! `ExprWithLimits.__new__` (SymPy's `_common_new`) of `Sum`, `Product`,
//! `Integral` and their subclasses, over values; and `Integral.__new__`
//! (the `_eval_Integral` hook and the `Poly` deprecation).
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Compound, Error, Expr, Func, Node, Special};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

fn type_error(m: &str) -> NativeError {
    NativeError::Core(Error::Type(m.into()))
}

/// The items of a limit given as a sequence (None for any other value).
fn limit_items(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    match v {
        Value::Foreign(_) => ctx.host.iter_items(v, true),
        _ => Ok(sequence_items(v)),
    }
}

/// The items of a tuple, list or `Tuple` (None for any other value).
fn sequence_items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Tuple(xs) | Value::List(xs) => Some(xs.clone()),
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, items) => {
                Some(items.iter().cloned().map(Value::Expr).collect())
            }
            _ => None,
        },
        _ => None,
    }
}

fn flatten(items: Vec<Value>, out: &mut Vec<Value>) {
    for x in items {
        match sequence_items(&x) {
            Some(inner) => flatten(inner, out),
            None => out.push(x),
        }
    }
}

fn compound(v: &Value) -> Option<Compound> {
    match v {
        Value::Expr(e) => match e.node() {
            Node::Compound(c, _) => Some(*c),
            _ => None,
        },
        _ => None,
    }
}

/// A `Symbol`, or another expression one can differentiate with respect
/// to (`_diff_wrt`).
fn is_variable(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => true,
        Value::Expr(_) | Value::Foreign(_) => ctx.host.diff_wrt(ctx.core, v),
        _ => false,
    }
}

/// An `Idx`'s `(lower, upper)` (None for an `Idx` without a range or
/// another value).
fn idx_bounds(v: &Value) -> Option<Option<(Expr, Expr)>> {
    let Value::Expr(e) = v else { return None };
    if bela_core::indexed::kind(e) != Some(bela_core::indexed::Kind::Idx) {
        return None;
    }
    Some(e.args().get(1).and_then(|r| match r.node() {
        Node::Compound(Compound::Tuple, b) if b.len() == 2 => Some((b[0].clone(), b[1].clone())),
        _ => None,
    }))
}

/// A limit: its expressions (`None` entries dropped by the caller).
pub type Limit = Vec<Expr>;

/// SymPy's `_process_limits(*symbols, discrete=...)`: each limit as 1 to
/// 4 expressions, and the orientation. `discrete` is None when called
/// directly.
pub fn process_limits(
    ctx: &Ctx<'_>,
    symbols: &[Value],
    discrete: Option<bool>,
) -> Result<(Vec<Limit>, i64)> {
    let c = ctx.core;
    let mut limits = Vec::new();
    let mut orientation = 1;
    let err_msg = match discrete {
        None => "discrete must be True or False",
        Some(true) => "use Range, not Interval or Relational",
        Some(false) => "use Interval or Relational, not Range",
    };
    let discrete_true = discrete == Some(true);
    for v in symbols {
        let mut v = v.clone();
        if let (Some(k), Value::Expr(e)) = (compound(&v), &v)
            && k.is_boolean()
        {
            if discrete_true {
                return Err(type_error(err_msg));
            }
            let first = c.free_symbols(e).into_iter().next().ok_or_else(|| {
                NativeError::Core(Error::InvalidArgument("no symbol in the condition".into()))
            })?;
            v = Value::Tuple(vec![Value::Expr(first), Value::Expr(c.as_set(e)?)]);
        } else if is_variable(ctx, &v) {
            let Value::Expr(e) = &v else {
                return Err(ctx.convert(&v).err().unwrap_or_else(|| type_error(err_msg)));
            };
            match idx_bounds(&v) {
                Some(Some((lo, hi))) => limits.push(vec![e.clone(), lo, hi]),
                _ => limits.push(vec![e.clone()]),
            }
            continue;
        }
        if let Some(mut items) = limit_items(ctx, &v)? {
            if items.len() == 2
                && let Some(k) = compound(&items[1])
                && k.is_set()
            {
                let Value::Expr(s) = items[1].clone() else {
                    unreachable!("a set")
                };
                let var = items[0].clone();
                match k {
                    Compound::Interval => {
                        if discrete_true {
                            return Err(type_error(err_msg));
                        }
                        let a = s.args();
                        items = vec![var, Value::Expr(a[0].clone()), Value::Expr(a[1].clone())];
                    }
                    Compound::Range => {
                        if !discrete_true {
                            return Err(type_error(err_msg));
                        }
                        let (lo, hi) = (c.set_inf(&s)?, c.set_sup(&s)?);
                        let dx = c.func(Func::Abs, &[s.args()[2].clone()])?;
                        let var_e = ctx.sympify_expr(&var)?;
                        let zero = Value::int(0);
                        items = if dx.is_one() {
                            vec![var, Value::Expr(lo), Value::Expr(hi)]
                        } else if !matches!(lo.node(), Node::Special(Special::NegativeInfinity)) {
                            let n = c.func(Func::Floor, &[c.div(&c.sub(&hi, &lo)?, &dx)?])?;
                            let sub = c.add([c.mul([dx.clone(), var_e])?, lo])?;
                            vec![var, zero, Value::Expr(n), Value::Expr(sub)]
                        } else {
                            let sub = c.add([c.mul([c.neg(&dx)?, var_e])?, hi])?;
                            let oo = c.special(Special::Infinity);
                            vec![var, zero, Value::Expr(oo), Value::Expr(sub)]
                        };
                    }
                    _ => {
                        return Err(NativeError::Core(Error::NotImplemented(
                            if discrete_true {
                                "expecting Range"
                            } else {
                                "Relational or single Interval"
                            }
                            .into(),
                        )));
                    }
                }
            }
            let mut flat = Vec::new();
            flatten(items, &mut flat);
            let mut vals = flat
                .iter()
                .map(|x| match x {
                    Value::None => Ok(None),
                    x => ctx.sympify(x).map(Some),
                })
                .collect::<Result<Vec<_>>>()?;
            if vals.is_empty() {
                // `V[0]` of an empty limit.
                return Err(NativeError::Core(Error::Index(
                    "list index out of range".into(),
                )));
            }
            if let Some(Some(first)) = vals.first().cloned()
                && is_variable(ctx, &first)
            {
                if vals.len() == 3 {
                    if vals[2].is_none() && vals[1].is_some() {
                        orientation *= -1;
                    }
                    vals = std::iter::once(Some(first.clone()))
                        .chain(vals[1..].iter().filter(|i| i.is_some()).cloned())
                        .collect();
                }
                let idx = idx_bounds(&first);
                if idx.is_none() || vals.len() == 3 {
                    let exprs = |vals: &[Option<Value>]| -> Result<Vec<Expr>> {
                        vals.iter()
                            .map(|v| ctx.convert(v.as_ref().expect("not None")))
                            .collect()
                    };
                    match vals.len() {
                        4 => {
                            limits.push(exprs(&vals)?);
                            continue;
                        }
                        3 => {
                            let l = exprs(&vals)?;
                            if let Some(bounds) = idx {
                                check_idx_bounds(ctx, bounds, &l[1], &l[2])?;
                            }
                            limits.push(l);
                            continue;
                        }
                        1 => {
                            limits.push(exprs(&vals[..1])?);
                            continue;
                        }
                        2 if vals[1].is_none() => {
                            limits.push(exprs(&vals[..1])?);
                            continue;
                        }
                        2 => {
                            limits.push(exprs(&vals)?);
                            continue;
                        }
                        _ => {}
                    }
                }
            }
        }
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "Invalid limits given: {}",
            ctx.host.to_str(&Value::Tuple(symbols.to_vec()))?
        ))));
    }
    Ok((limits, orientation))
}

/// The bounds of a summation over an `Idx` with a range must lie in it
/// (undecided comparisons pass).
fn check_idx_bounds(ctx: &Ctx<'_>, bounds: Option<(Expr, Expr)>, a: &Expr, b: &Expr) -> Result<()> {
    let Some((lo, hi)) = bounds else {
        return Ok(());
    };
    let c = ctx.core;
    let decided = |k: Compound, x: &Expr, y: &Expr| -> Result<Option<bool>> {
        Ok(match c.relational(k, x, y)?.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            _ => None,
        })
    };
    if decided(Compound::GreaterThan, a, &lo)? == Some(false) {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Summation will set Idx value too low.".into(),
        )));
    }
    if decided(Compound::LessThan, b, &hi)? == Some(false) {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Summation will set Idx value too high.".into(),
        )));
    }
    Ok(())
}

const INDEFINITE_EQ: &str = "
                Creating a indefinite integral with an Eq() argument is
                deprecated.

                This is because indefinite integrals do not preserve equality
                due to the arbitrary constants. If you want an equality of
                indefinite integrals, use Eq(Integral(a, x), Integral(b, x))
                explicitly.
                ";

const INTEGRATE_POLY: &str = "
        integrate(Poly) and Integral(Poly) are deprecated. Instead,
        use the Poly.integrate() method, or convert the Poly to an
        Expr first with the Poly.as_expr() method.
        ";

/// Whether `kind` is an integral class (continuous limits).
fn is_integral(kind: Compound) -> bool {
    matches!(kind, Compound::Integral | Compound::NonElementaryIntegral)
}

/// `cls(function, *symbols)` for the class with limits `kind`: an
/// integral class runs `Integral.__new__` (its hooks), the others
/// `ExprWithLimits.__new__`.
pub fn construct(
    ctx: &Ctx<'_>,
    kind: Compound,
    function: Value,
    symbols: &[Value],
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if is_integral(kind) {
        integral_new(ctx, kind, function, symbols, kwargs)
    } else {
        limits_new(ctx, kind, function, symbols)
    }
}

/// `Integral.__new__(cls, function, *symbols, **assumptions)`: the
/// function's own `_eval_Integral`, a `Poly` as its expression
/// (deprecated), else `ExprWithLimits.__new__`.
pub fn integral_new(
    ctx: &Ctx<'_>,
    kind: Compound,
    function: Value,
    symbols: &[Value],
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    if ctx.host.has_attr(&function, "_eval_Integral") {
        return ctx
            .host
            .call_method(&function, "_eval_Integral", symbols.to_vec(), kwargs);
    }
    let function = match &function {
        Value::Payload(__n16_payload_0)
            if bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            {
                warn_poly(ctx, 2)?;
                Value::Expr(ctx.core.poly_as_expr(&p.poly))
            }
        }
        _ => function,
    };
    limits_new(ctx, kind, function, symbols)
}

/// SymPy's deprecation of `integrate(Poly)` and `Integral(Poly)`.
pub fn warn_poly(ctx: &Ctx<'_>, stacklevel: i64) -> Result<()> {
    ctx.host.deprecation_warning(
        INTEGRATE_POLY,
        "1.6",
        "deprecated-integrate-poly",
        stacklevel,
    )
}

/// `ExprWithLimits.__new__` (SymPy's `_common_new`) of the class with
/// limits `kind`: `cls(function, *symbols)`.
pub fn limits_new(
    ctx: &Ctx<'_>,
    kind: Compound,
    function: Value,
    symbols: &[Value],
) -> Result<Value> {
    let c = ctx.core;
    let function = ctx.sympify(&function)?;
    let discrete = !is_integral(kind);
    if let Some(Compound::Equality) = compound(&function) {
        let (limits, _) = process_limits(ctx, symbols, Some(discrete))?;
        if limits.is_empty() || !limits.iter().all(|l| l.len() == 3) {
            // The caller of Integral(...), Sum(...) or integrate(...),
            // whose implementations are native (no Python frame between):
            // SymPy's stacklevel=5 counts _common_new and the __new__ chain.
            ctx.host.deprecation_warning(
                INDEFINITE_EQ,
                "1.6",
                "deprecated-indefinite-integral-eq",
                2,
            )?;
        }
        let Value::Expr(eq) = &function else {
            unreachable!("an equality")
        };
        let side = |e: &Expr| construct(ctx, kind, Value::Expr(e.clone()), symbols, vec![]);
        let (l, r) = (side(&eq.args()[0])?, side(&eq.args()[1])?);
        let (l, r) = (ctx.convert(&l)?, ctx.convert(&r)?);
        return Ok(Value::Expr(c.relational(Compound::Equality, &l, &r)?));
    }
    let mut f = ctx.convert(&function)?;
    // `if function is S.NaN: return S.NaN`, before the limits are read.
    if matches!(f.node(), Node::Special(Special::NaN)) {
        return Ok(Value::Expr(f));
    }
    let (mut limits, orientation) = if symbols.is_empty() {
        let free = c.free_symbols(&f);
        if free.len() != 1 {
            return Err(NativeError::Core(Error::InvalidArgument(format!(
                "specify dummy variables for {}",
                ctx.host.to_str(&function)?
            ))));
        }
        (free.into_iter().map(|s| vec![s]).collect::<Vec<_>>(), 1)
    } else {
        process_limits(ctx, symbols, Some(discrete))?
    };
    for li in limits.iter_mut() {
        if li.len() == 4 {
            f = c.subs(&f, &li[0], &li[3])?;
            li.truncate(3);
        }
    }
    let ls = limits
        .iter()
        .map(|l| c.tuple(l))
        .collect::<bela_core::Result<Vec<_>>>()?;
    let evaluate = bela_core::parameters::evaluate();
    let r = ctx.detached(|| c.limits_new_evaluate(kind, &f, &ls, orientation, evaluate))?;
    Ok(Value::Expr(r))
}
