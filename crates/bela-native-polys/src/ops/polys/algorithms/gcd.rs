//! `gcd`, `lcm`, `gcd_list`, `lcm_list`, `cofactors`, `gcdex`,
//! `half_gcdex`, `invert`, `resultant` and `cancel` of
//! `sympy.polys.polytools`: SymPy's function bodies over the options
//! processor, with the ground-domain fallback
//! (`construct_domain(exc.exprs)` and the domain's method) in the engine
//! (`Context::ground_binary`).
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyCancellationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyGcdContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolyRationalContext as _;
use bela_polytools::prelude::PolytoolsGroundContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use bela_core::{Compound, Error, Expr, Node};
use bela_polytools::polytools::GroundOp;

use super::options::{Options, allowed_flags};
use super::polify::{Failed, computation_failed, out, out_either, parallel_poly_from_expr};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, kwonly, opt, pos, varargs, varkw};
use crate::value::Value;

const TWO: &[Param] = &[
    pos("f", Ty::Expr),
    pos("g", Ty::Expr),
    varargs("gens", Ty::Expr),
    varkw("args"),
];
const PAIR_OR_SEQ: &[Param] = &[
    pos("f", Ty::Expr),
    opt("g", Ty::Expr, Lit::None),
    varargs("gens", Ty::Expr),
    varkw("args"),
];
const SEQ: &[Param] = &[
    pos("seq", Ty::Expr),
    varargs("gens", Ty::Expr),
    varkw("args"),
];

pub static GCD: Op = Op::function(
    "gcd",
    "sympy.polys.polytools.gcd",
    PAIR_OR_SEQ,
    Ty::Any,
    gcd,
);
pub static LCM: Op = Op::function(
    "lcm",
    "sympy.polys.polytools.lcm",
    PAIR_OR_SEQ,
    Ty::Any,
    lcm,
);
pub static GCD_LIST: Op = Op::function(
    "gcd_list",
    "sympy.polys.polytools.gcd_list",
    SEQ,
    Ty::Any,
    gcd_list,
);
pub static LCM_LIST: Op = Op::function(
    "lcm_list",
    "sympy.polys.polytools.lcm_list",
    SEQ,
    Ty::Any,
    lcm_list,
);
pub static COFACTORS: Op = Op::function(
    "cofactors",
    "sympy.polys.polytools.cofactors",
    TWO,
    Ty::Any,
    cofactors,
);
pub static GCDEX: Op = Op::function("gcdex", "sympy.polys.polytools.gcdex", TWO, Ty::Any, gcdex);
pub static HALF_GCDEX: Op = Op::function(
    "half_gcdex",
    "sympy.polys.polytools.half_gcdex",
    TWO,
    Ty::Any,
    half_gcdex,
);
pub static INVERT: Op = Op::function(
    "invert",
    "sympy.polys.polytools.invert",
    TWO,
    Ty::Any,
    invert,
);
pub static RESULTANT: Op = Op::function(
    "resultant",
    "sympy.polys.polytools.resultant",
    &[
        pos("f", Ty::Expr),
        pos("g", Ty::Expr),
        varargs("gens", Ty::Expr),
        kwonly("includePRS", Ty::Truthy, Lit::Bool(false)),
        varkw("args"),
    ],
    Ty::Any,
    resultant,
);
pub static CANCEL: Op = Op::function(
    "cancel",
    "sympy.polys.polytools.cancel",
    &[
        pos("f", Ty::Expr),
        varargs("gens", Ty::Expr),
        kwonly("_signsimp", Ty::Truthy, Lit::Bool(true)),
        varkw("args"),
    ],
    Ty::Any,
    cancel,
);

const POLYS: &[&str] = &["polys"];
const AUTO_POLYS: &[&str] = &["auto", "polys"];

fn polys(opt: &Options) -> bool {
    opt.polys() == Some(true)
}

/// The items of `v` when it has `__iter__` (a list, tuple, `Tuple` or a
/// host iterable), else None.
pub fn iterable(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, a) => {
                Some(a.iter().cloned().map(Value::Expr).collect())
            }
            // A host class that defines `__iter__` (a `GroebnerBasis`).
            Node::Opaque(..) => ctx.host.iter_items(v, false)?,
            _ => None,
        },
        Value::Payload(__n16_payload_0)
            if crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            None
        }
        _ => ctx.host.iter_items(v, false)?,
    })
}

/// The polys of `parallel_poly_from_expr`, or its `PolificationFailed`.
type Polified = std::result::Result<Vec<super::polify::PolyArg>, Failed>;

/// `parallel_poly_from_expr(exprs, *gens, **args)` after
/// `allowed_flags(args, flags)`.
fn parallel(
    ctx: &Ctx<'_>,
    vs: &[Value],
    a: &Args,
    gens: &[Value],
    flags: &[&str],
) -> Result<(Polified, Options)> {
    allowed_flags(&a.varkw, flags)?;
    let mut opt = Options::build(ctx, gens, &a.varkw)?;
    let r = parallel_poly_from_expr(ctx, vs, &mut opt)?;
    Ok((r, opt))
}

/// The ground fallback of a binary function: the domain's method of the
/// expressions SymPy's `PolificationFailed` holds, else
/// `ComputationFailed(name, 2, exc)`.
fn ground(ctx: &Ctx<'_>, name: &str, op: GroundOp, f: &Failed) -> Result<Value> {
    let exprs: Option<Vec<Expr>> = f.0.iter().map(|v| v.to_expr()).collect();
    if let Some(es) = exprs.filter(|es| es.len() == 2) {
        let core = ctx.core;
        if let Some(r) = ctx.detached(|| core.ground_binary(op, &es[0], &es[1]))? {
            let mut items: Vec<Value> = r.into_iter().map(Value::Expr).collect();
            return Ok(if items.len() == 1 {
                items.pop().expect("one")
            } else {
                Value::Tuple(items)
            });
        }
    }
    Err(computation_failed(ctx, name, 2, f))
}

fn gcd(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    pair_or_list(ctx, a, false)
}

fn lcm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    pair_or_list(ctx, a, true)
}

fn gcd_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    list(ctx, a, &a.value(0), &a.varargs, false)
}

fn lcm_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    list(ctx, a, &a.value(0), &a.varargs, true)
}

/// `gcd(f, g=None, *gens, **args)` or `lcm`: of a sequence when `f` is
/// iterable (`g` then a generator).
fn pair_or_list(ctx: &Ctx<'_>, a: &Args, is_lcm: bool) -> Result<Value> {
    let name = if is_lcm { "lcm" } else { "gcd" };
    let f = a.value(0);
    let g = a.given(1).filter(|g| !g.is_none()).cloned();
    if iterable(ctx, &f)?.is_some() {
        let mut gens = Vec::new();
        if let Some(g) = g {
            gens.push(g);
        }
        gens.extend(a.varargs.iter().cloned());
        return list(ctx, a, &f, &gens, is_lcm);
    }
    let Some(g) = g else {
        return Err(NativeError::Core(Error::Type(format!(
            "{name}() takes 2 arguments or a sequence of arguments"
        ))));
    };
    let has_option = a
        .varkw
        .iter()
        .any(|(k, _)| matches!(k.as_str(), "polys" | "modulus" | "domain"));
    let core = ctx.core;
    let expr_op = |x: &Expr, y: &Expr, o: &bela_polytools::options::PolyOpts| {
        ctx.detached(|| {
            if is_lcm {
                core.poly_lcm_opts(x, y, o)
            } else {
                core.poly_gcd_opts(x, y, o)
            }
        })
    };
    if ctx.poly_of(&f)?.is_some() || ctx.poly_of(&g)?.is_some() || has_option {
        let (r, opt) = parallel(ctx, &[f.clone(), g.clone()], a, &a.varargs, POLYS)?;
        return match r {
            Ok(ps) => {
                let (pf, pure) = &ps[0];
                let r = if is_lcm {
                    core.poly_lcm2(pf, &ps[1].0)?
                } else {
                    core.poly_gcd2(pf, &ps[1].0)?
                };
                Ok(out(ctx, r, *pure, polys(&opt)))
            }
            Err(_) => {
                // No generators: the numbers' gcd or lcm.
                let as_expr = |v: &Value| -> Result<Expr> {
                    match ctx.poly_of(v)? {
                        Some((p, _)) => Ok(core.poly_as_expr(&p)),
                        None => ctx.sympify_expr(v),
                    }
                };
                let (x, y) = (as_expr(&f)?, as_expr(&g)?);
                Ok(Value::Expr(expr_op(&x, &y, &Default::default())?))
            }
        };
    }
    allowed_flags(&a.varkw, POLYS)?;
    let o = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    let (x, y) = (ctx.sympify_expr(&f)?, ctx.sympify_expr(&g)?);
    Ok(Value::Expr(expr_op(&x, &y, &o)?))
}

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(bela_core::Number::Integer(_) | bela_core::Number::Rational(_))
    )
}

/// `gcd_list(seq, *gens, **args)` (`is_lcm` false) or `lcm_list`.
fn list(ctx: &Ctx<'_>, a: &Args, seq: &Value, gens: &[Value], is_lcm: bool) -> Result<Value> {
    let name = if is_lcm { "lcm_list" } else { "gcd_list" };
    let core = ctx.core;
    // `seq = sympify(seq)`.
    let seq = ctx.sympify(seq)?;
    let Some(items) = iterable(ctx, &seq)? else {
        return Err(NativeError::Core(Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(&seq)
        ))));
    };
    let items: Vec<Value> = items
        .iter()
        .map(|x| ctx.sympify(x))
        .collect::<Result<_>>()?;
    let plain = gens.is_empty() && a.varkw.is_empty();
    let exprs: Option<Vec<Expr>> = items
        .iter()
        .map(|v| match v {
            Value::Expr(e) => Some(e.clone()),
            _ => None,
        })
        .collect();
    if plain && let Some(es) = &exprs {
        let mut nums = es.iter().all(is_rational).then(|| es.clone());
        if nums.is_none() {
            let expanded = es
                .iter()
                .map(|e| core.expand(e))
                .collect::<bela_core::Result<Vec<_>>>()?;
            nums = expanded.iter().all(is_rational).then_some(expanded);
        }
        if let Some(nums) = nums {
            // construct_domain(seq) is ZZ or QQ: no numbers give ZZ's zero
            // (a ground integer) for gcd_list and S.One for lcm_list.
            if nums.is_empty() {
                return Ok(if is_lcm {
                    Value::Expr(core.one())
                } else {
                    Value::int(0)
                });
            }
            if let Some(r) = ctx.detached(|| core.numeric_gcd_list(&nums, !is_lcm))? {
                return Ok(Value::Expr(r));
            }
        }
        if let Some(r) = ctx.detached(|| core.numeric_gcd_list(es, !is_lcm))? {
            return Ok(Value::Expr(r));
        }
    }
    let (r, opt) = parallel(ctx, &items, a, gens, POLYS)?;
    let ps = match r {
        Ok(ps) => ps,
        Err(f) => return Err(computation_failed(ctx, name, items.len(), &f)),
    };
    let as_polys = polys(&opt);
    if ps.is_empty() {
        let v = if is_lcm { core.one() } else { core.zero() };
        if !as_polys {
            return Ok(Value::Expr(v));
        }
        let p = core.poly_new_opts(&v, &opt.poly_opts())?;
        return Ok(Value::poly(p, false));
    }
    // The algebraic shortcut asks each element is_algebraic: a Poly is not.
    if let Some(es) = &exprs
        && !es.iter().any(bela_core::is_poly_node)
        && let Some(r) = ctx.detached(|| core.algebraic_gcd_list_shortcut(es, !is_lcm))?
    {
        return Ok(Value::Expr(r));
    }
    let pure = ps[0].1;
    let mut result = ps[0].0.clone();
    for (p, _) in &ps[1..] {
        result = if is_lcm {
            core.poly_lcm2(&result, p)?
        } else {
            core.poly_gcd2(&result, p)?
        };
        if !is_lcm && core.poly_as_expr(&result) == core.one() {
            break;
        }
    }
    Ok(out(ctx, result, pure, as_polys))
}

/// A binary function with the ground fallback and a tuple of poly results.
fn binary_ground(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    op: GroundOp,
    flags: &[&str],
    f: impl FnOnce(
        &Options,
        &bela_polytools::poly::Poly,
        &bela_polytools::poly::Poly,
    ) -> Result<Vec<bela_polytools::poly::Poly>>,
) -> Result<Value> {
    let vs = [a.value(0), a.value(1)];
    let (r, opt) = parallel(ctx, &vs, a, &a.varargs, flags)?;
    let ps = match r {
        Ok(ps) => ps,
        Err(fail) => return ground(ctx, name, op, &fail),
    };
    let pure = ps[0].1;
    let mut rs = f(&opt, &ps[0].0, &ps[1].0)?;
    let p = polys(&opt);
    if rs.len() == 1 {
        return Ok(out(ctx, rs.pop().expect("one"), pure, p));
    }
    Ok(Value::Tuple(
        rs.into_iter().map(|r| out(ctx, r, pure, p)).collect(),
    ))
}

fn cofactors(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary_ground(
        ctx,
        a,
        "cofactors",
        GroundOp::Cofactors,
        POLYS,
        |_, f, g| {
            let (h, cff, cfg) = ctx.core.poly_cofactors(f, g)?;
            Ok(vec![h, cff, cfg])
        },
    )
}

/// `F.gcdex(G, auto=opt.auto)` and friends (`which`: 0 `gcdex`, 1
/// `half_gcdex`, 2 `invert`).
fn gcdex_family(ctx: &Ctx<'_>, a: &Args, name: &str, op: GroundOp, which: u8) -> Result<Value> {
    binary_ground(ctx, a, name, op, AUTO_POLYS, |o, f, g| {
        Ok(ctx.core.poly_gcdex_auto(f, g, o.auto(), which)?)
    })
}

fn gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, "gcdex", GroundOp::Gcdex, 0)
}

fn half_gcdex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, "half_gcdex", GroundOp::HalfGcdex, 1)
}

fn invert(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    gcdex_family(ctx, a, "invert", GroundOp::Invert, 2)
}

/// `resultant(f, g, *gens, includePRS=False, **args)`.
fn resultant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let include = a.truthy(ctx, a.op.index("includePRS").expect("includePRS"))?;
    let vs = [a.value(0), a.value(1)];
    let (r, opt) = parallel(ctx, &vs, a, &a.varargs, POLYS)?;
    let ps = match r {
        Ok(ps) => ps,
        Err(f) => return Err(computation_failed(ctx, "resultant", 2, &f)),
    };
    let pure = ps[0].1;
    let p = polys(&opt);
    let core = ctx.core;
    if include {
        let (res, prs) = ctx.detached(|| core.poly_resultant_prs(&ps[0].0, &ps[1].0))?;
        let prs = prs.into_iter().map(|r| out(ctx, r, pure, p)).collect();
        return Ok(Value::Tuple(vec![
            out_either(ctx, res, pure, p),
            Value::List(prs),
        ]));
    }
    let res = ctx.detached(|| core.poly_resultant(&ps[0].0, &ps[1].0))?;
    Ok(out_either(ctx, res, pure, p))
}

/// `cancel(f, *gens, _signsimp=True, **args)`: `f` in lowest terms; for
/// a pair `(p, q)`, `(c, p', q')` (polys when both are polys or
/// `polys=True`).
fn cancel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    // `_signsimp=True` is how the engine always cancels.
    let _ = a.truthy(ctx, a.op.index("_signsimp").expect("_signsimp"))?;
    let core = ctx.core;
    let f = a.value(0);
    let pair = match &f {
        Value::Tuple(xs) => Some((xs.clone(), false)),
        Value::Expr(e) => match e.node() {
            Node::Compound(Compound::Tuple, items) => {
                Some((items.iter().cloned().map(Value::Expr).collect(), true))
            }
            _ => None,
        },
        _ => None,
    };
    if let Some((items, sym_tuple)) = pair {
        if let [p, q] = items.as_slice() {
            return cancel_pair(ctx, a, p, q);
        }
        if sym_tuple {
            let e = ctx.sympify_expr(&f)?;
            return Ok(Value::Expr(core.factor_terms_pub(&e)?));
        }
        return Err(NativeError::Core(Error::InvalidArgument(format!(
            "unexpected argument: {}",
            ctx.host.repr(&f)?
        ))));
    }
    let e = ctx.sympify_expr(&f)?;
    allowed_flags(&a.varkw, POLYS)?;
    let o = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    Ok(Value::Expr(ctx.detached(|| core.cancel_opts(&e, &o))?))
}

fn cancel_pair(ctx: &Ctx<'_>, a: &Args, p: &Value, q: &Value) -> Result<Value> {
    let core = ctx.core;
    let polys_flag = match a.varkw.iter().find(|(k, _)| k == "polys") {
        Some((_, v)) => Some(ctx.truthy(v)?),
        None => None,
    };
    let (pp, qp) = (ctx.poly_of(p)?, ctx.poly_of(q)?);
    let both = pp.is_some() && qp.is_some();
    let as_expr = |v: &Value, poly: &Option<(bela_polytools::poly::Poly, bool)>| -> Result<Expr> {
        match poly {
            Some((x, _)) => Ok(core.poly_as_expr(x)),
            None => ctx.sympify_expr(v),
        }
    };
    let as_polys = polys_flag.unwrap_or(both);
    let (pe, qe) = (as_expr(p, &pp)?, as_expr(q, &qp)?);
    allowed_flags(&a.varkw, POLYS)?;
    let o = Options::build(ctx, &a.varargs, &a.varkw)?.poly_opts();
    use bela_polytools::poly::cancellation::CancelPairResult;
    let ((c, n, d), ring_gens) = match ctx.detached(|| core.cancel_pair_result(&pe, &qe, &o))? {
        CancelPairResult::Cancelled(parts, gens) => (parts, gens),
        CancelPairResult::Fallback(pair) => return Ok(Value::Expr(pair)),
    };
    let c = match c {
        bela_polytools::poly::cancellation::CancelCoefficient::Int(n) => Value::Int(n),
        bela_polytools::poly::cancellation::CancelCoefficient::Expr(e) => Value::Expr(e),
    };
    if !as_polys {
        return Ok(Value::Tuple(vec![c, Value::Expr(n), Value::Expr(d)]));
    }
    let mut po = bela_polytools::options::PolyOpts::with_gens(&ring_gens);
    if let Some((x, _)) = &pp
        && both
    {
        po = bela_polytools::options::PolyOpts::with_gens(&x.gens);
        po.domain = Some(x.dom.clone());
    }
    let mk = |x: Expr| -> Result<Value> { Ok(Value::poly(core.poly_new_opts(&x, &po)?, false)) };
    Ok(Value::Tuple(vec![c, mk(n)?, mk(d)?]))
}

pub static TOGETHER: Op = Op::function(
    "together",
    "sympy.polys.rationaltools.together",
    &[
        pos("expr", Ty::Expr),
        opt("deep", Ty::Truthy, Lit::Bool(false)),
        opt("fraction", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    together,
);

/// `together(expr, deep=False, fraction=True)`.
fn together(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = ctx.sympify_expr(&a.value(0))?;
    let deep = a.truthy(ctx, 1)?;
    let fraction = a.truthy(ctx, 2)?;
    let core = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| core.together_opts(&e, deep, fraction))?,
    ))
}
