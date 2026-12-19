//! `poly_from_expr` and `parallel_poly_from_expr` over values: SymPy's
//! `_poly_from_expr` / `_parallel_poly_from_expr` (with `Poly._from_poly`
//! for polys), the engine building the polynomials.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_polytools::poly::Poly;

use super::options::{Options, allowed_flags};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::value::Value;

/// A polynomial argument: the poly and whether its class is `PurePoly`.
pub type PolyArg = (Poly, bool);

/// `PolificationFailed`: the expressions as SymPy's exception holds them
/// (`exc.exprs`).
pub struct Failed(pub Vec<Value>);

/// `ComputationFailed(func, nargs, exc)`: `"func(a, b) failed without
/// generators"`.
pub fn computation_failed(ctx: &Ctx<'_>, func: &str, nargs: usize, f: &Failed) -> NativeError {
    let shown: Result<Vec<String>> = f.0.iter().take(nargs).map(|e| ctx.host.to_str(e)).collect();
    match shown {
        Ok(s) => NativeError::Core(Error::Polynomial(format!(
            "ComputationFailed: {func}({}) failed without generators",
            s.join(", ")
        ))),
        Err(e) => e,
    }
}

/// `Poly._from_poly(rep, opt)`.
pub fn from_poly(ctx: &Ctx<'_>, p: &Poly, opt: &Options) -> Result<Poly> {
    let gens = opt.gens();
    let mut rep = p.clone();
    if !gens.is_empty() && rep.gens != gens {
        let same_set = rep.gens.len() == gens.len() && gens.iter().all(|g| rep.gens.contains(g));
        if !same_set {
            let e = ctx.core.poly_as_expr(&rep);
            return Ok(ctx.core.poly_new_opts(&e, &opt.poly_opts())?);
        }
        let perm: Vec<usize> = gens
            .iter()
            .map(|g| rep.gens.iter().position(|h| h == g).expect("same set"))
            .collect();
        rep = ctx.core.poly_reorder(&rep, &perm);
    }
    if let Some(d) = opt.domain().filter(|_| opt.contains("domain")) {
        rep = ctx.core.poly_set_domain(&rep, &d)?;
    } else if opt.flag("field") == Some(true) {
        rep = ctx.core.poly_to_field(&rep)?;
    }
    Ok(rep)
}

/// `_poly_from_expr(expr, opt)`: the poly (updating `opt`), or
/// `PolificationFailed`.
pub fn poly_from_expr(
    ctx: &Ctx<'_>,
    v: &Value,
    opt: &mut Options,
) -> Result<std::result::Result<PolyArg, Failed>> {
    let s = ctx.sympify(v)?;
    if let Some((p, pure)) = ctx.poly_of(&s)? {
        let p = from_poly(ctx, &p, opt)?;
        opt.record(&p.gens, &p.dom, true);
        return Ok(Ok((p, pure)));
    }
    let Value::Expr(e) = &s else {
        return Ok(Err(Failed(vec![s])));
    };
    let opts = opt.poly_opts();
    let e = e.clone();
    let core = ctx.core;
    match ctx.detached(|| core.poly_from_expr_api(&e, &opts))? {
        Some(p) => {
            opt.record(&p.gens, &p.dom, false);
            Ok(Ok((p, false)))
        }
        None => {
            let once = if opts.expand { ctx.core.expand(&e)? } else { e };
            Ok(Err(Failed(vec![Value::Expr(once)])))
        }
    }
}

/// `_parallel_poly_from_expr(exprs, opt)`.
pub fn parallel_poly_from_expr(
    ctx: &Ctx<'_>,
    vs: &[Value],
    opt: &mut Options,
) -> Result<std::result::Result<Vec<PolyArg>, Failed>> {
    if let [f, g] = vs
        && let (Some((f, fpure)), Some((g, _))) = (ctx.poly_of(f)?, ctx.poly_of(g)?)
    {
        let f = from_poly(ctx, &f, opt)?;
        let g = from_poly(ctx, &g, opt)?;
        let (f, g) = ctx.core.poly_unify(&f, &g)?;
        opt.record(&f.gens, &f.dom, true);
        return Ok(Ok(vec![(f, fpure), (g, fpure)]));
    }
    let mut sympified = Vec::with_capacity(vs.len());
    let mut exprs = Vec::with_capacity(vs.len());
    let mut is_poly = Vec::with_capacity(vs.len());
    let mut failed = false;
    for v in vs {
        let s = ctx.sympify(v)?;
        match ctx.poly_of(&s)? {
            Some((p, _)) => {
                exprs.push(ctx.core.poly_as_expr(&p));
                is_poly.push(true);
            }
            None => match &s {
                Value::Expr(e) => {
                    exprs.push(e.clone());
                    is_poly.push(false);
                }
                _ => failed = true,
            },
        }
        sympified.push(s);
    }
    if failed {
        return Ok(Err(Failed(sympified)));
    }
    let opts = opt.poly_opts();
    let core = ctx.core;
    let r = ctx.detached(|| core.parallel_poly_from_expr_mixed(&exprs, &is_poly, &opts))?;
    match r {
        Ok(ps) => {
            if let Some(f) = ps.first() {
                let (gens, dom) = (f.gens.clone(), f.dom.clone());
                opt.record(&gens, &dom, is_poly.iter().any(|&p| p));
            }
            Ok(Ok(ps.into_iter().map(|p| (p, false)).collect()))
        }
        Err(once) => Ok(Err(Failed(once.into_iter().map(Value::Expr).collect()))),
    }
}

/// The common head of the polynomial functions (`div`, `monic`, ...):
/// `allowed_flags(args, flags)`, then `poly_from_expr` of the first
/// argument (`n == 1`) or `parallel_poly_from_expr` of the first `n`,
/// with `PolificationFailed` as `ComputationFailed(name, n, exc)`.
pub fn polify(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    n: usize,
    flags: &[&str],
) -> Result<(Vec<PolyArg>, Options)> {
    allowed_flags(&a.varkw, flags)?;
    let mut opt = Options::build(ctx, &a.varargs, &a.varkw)?;
    let r = if n == 1 {
        poly_from_expr(ctx, &a.value(0), &mut opt)?.map(|p| vec![p])
    } else {
        let vs: Vec<Value> = (0..n).map(|i| a.value(i)).collect();
        parallel_poly_from_expr(ctx, &vs, &mut opt)?
    };
    match r {
        Ok(ps) => Ok((ps, opt)),
        Err(f) => Err(computation_failed(ctx, name, n, &f)),
    }
}

/// A poly result: the `Poly` (of the first argument's class) when
/// `opt.polys`, else its expression.
pub fn out(ctx: &Ctx<'_>, p: Poly, pure: bool, polys: bool) -> Value {
    if polys {
        Value::poly(p, pure)
    } else {
        Value::Expr(ctx.core.poly_as_expr(&p))
    }
}

/// A poly-or-expression result (`resultant` of univariate polys).
pub fn out_either(
    ctx: &Ctx<'_>,
    r: std::result::Result<Poly, Expr>,
    pure: bool,
    polys: bool,
) -> Value {
    match r {
        Ok(p) => out(ctx, p, pure, polys),
        Err(e) => Value::Expr(e),
    }
}
