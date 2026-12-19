//! The polynomial functions of the uniform pattern (`div`, `pdiv`,
//! `monic`, `content`, `compose`, `decompose`, ...): SymPy's
//! `allowed_flags(args, ...)`, `[parallel_]poly_from_expr`, the `Poly`
//! method, and polys or expressions by `opt.polys`.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiResultantsContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsAlgebraicContext as _;
use bela_polytools::prelude::PolytoolsSequencesContext as _;
use bela_polytools::prelude::PolytoolsTermsGcdContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Error, Integer};

use super::options::{Options, allowed_flags};
use super::polify::{out, polify};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Op, Param, Ty, pos, varargs, varkw};
use crate::value::Value;

const ONE: &[Param] = &[pos("f", Ty::Expr), varargs("gens", Ty::Expr), varkw("args")];
const TWO: &[Param] = &[
    pos("f", Ty::Expr),
    pos("g", Ty::Expr),
    varargs("gens", Ty::Expr),
    varkw("args"),
];

const fn polytools(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    kernel: crate::op::Kernel,
) -> Op {
    Op::function(name, sympy, params, Ty::Any, kernel)
}

pub static PDIV: Op = polytools("pdiv", "sympy.polys.polytools.pdiv", TWO, pdiv);
pub static PREM: Op = polytools("prem", "sympy.polys.polytools.prem", TWO, prem);
pub static PQUO: Op = polytools("pquo", "sympy.polys.polytools.pquo", TWO, pquo);
pub static PEXQUO: Op = polytools("pexquo", "sympy.polys.polytools.pexquo", TWO, pexquo);
pub static DIV: Op = polytools("div", "sympy.polys.polytools.div", TWO, div);
pub static REM: Op = polytools("rem", "sympy.polys.polytools.rem", TWO, rem);
pub static QUO: Op = polytools("quo", "sympy.polys.polytools.quo", TWO, quo);
pub static EXQUO: Op = polytools("exquo", "sympy.polys.polytools.exquo", TWO, exquo);
pub static COMPOSE: Op = polytools("compose", "sympy.polys.polytools.compose", TWO, compose);
pub static SUBRESULTANTS: Op = polytools(
    "subresultants",
    "sympy.polys.polytools.subresultants",
    TWO,
    subresultants,
);
pub static MONIC: Op = polytools("monic", "sympy.polys.polytools.monic", ONE, monic);
pub static CONTENT: Op = polytools("content", "sympy.polys.polytools.content", ONE, content);
pub static PRIMITIVE: Op = polytools(
    "primitive",
    "sympy.polys.polytools.primitive",
    ONE,
    primitive,
);
pub static SQF_PART: Op = polytools("sqf_part", "sympy.polys.polytools.sqf_part", ONE, sqf_part);
pub static DECOMPOSE: Op = polytools(
    "decompose",
    "sympy.polys.polytools.decompose",
    ONE,
    decompose,
);
pub static STURM: Op = polytools("sturm", "sympy.polys.polytools.sturm", ONE, sturm);
pub static GFF_LIST: Op = polytools("gff_list", "sympy.polys.polytools.gff_list", ONE, gff_list);
pub static DISCRIMINANT: Op = polytools(
    "discriminant",
    "sympy.polys.polytools.discriminant",
    ONE,
    discriminant,
);
pub static SQF_NORM: Op = polytools("sqf_norm", "sympy.polys.polytools.sqf_norm", ONE, sqf_norm);
pub static DEGREE_LIST: Op = polytools(
    "degree_list",
    "sympy.polys.polytools.degree_list",
    ONE,
    degree_list,
);
pub static TRUNC: Op = polytools(
    "trunc",
    "sympy.polys.polytools.trunc",
    &[
        pos("f", Ty::Expr),
        pos("p", Ty::Expr),
        varargs("gens", Ty::Expr),
        varkw("args"),
    ],
    trunc,
);
pub static TERMS_GCD: Op = polytools(
    "terms_gcd",
    "sympy.polys.polytools.terms_gcd",
    ONE,
    terms_gcd,
);

const POLYS: &[&str] = &["polys"];
const AUTO_POLYS: &[&str] = &["auto", "polys"];

/// `opt.polys` read as SymPy's `if not opt.polys`.
fn polys(opt: &Options) -> bool {
    opt.polys() == Some(true)
}

/// A binary poly function `F.<method>(G)` with one poly result.
fn binary1(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    flags: &[&str],
    f: impl FnOnce(
        &Ctx<'_>,
        &Options,
        &bela_polytools::poly::Poly,
        &bela_polytools::poly::Poly,
    ) -> bela_core::Result<bela_polytools::poly::Poly>,
) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, name, 2, flags)?;
    let pure = ps[0].1;
    let r = f(ctx, &opt, &ps[0].0, &ps[1].0)?;
    Ok(out(ctx, r, pure, polys(&opt)))
}

/// A binary poly function with a pair of poly results.
fn binary2(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    flags: &[&str],
    f: impl FnOnce(
        &Ctx<'_>,
        &Options,
        &bela_polytools::poly::Poly,
        &bela_polytools::poly::Poly,
    )
        -> bela_core::Result<(bela_polytools::poly::Poly, bela_polytools::poly::Poly)>,
) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, name, 2, flags)?;
    let pure = ps[0].1;
    let (q, r) = f(ctx, &opt, &ps[0].0, &ps[1].0)?;
    let p = polys(&opt);
    Ok(Value::Tuple(vec![
        out(ctx, q, pure, p),
        out(ctx, r, pure, p),
    ]))
}

fn pdiv(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary2(ctx, a, "pdiv", POLYS, |c, _, f, g| c.core.poly_pdiv(f, g))
}

fn prem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "prem", POLYS, |c, _, f, g| c.core.poly_prem(f, g))
}

fn pquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "pquo", POLYS, |c, _, f, g| c.core.poly_pquo(f, g))
}

fn pexquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "pexquo", POLYS, |c, _, f, g| {
        c.core.poly_pexquo(f, g)
    })
}

/// `F.div(G, auto=opt.auto)` (`which`: 0 div, 1 rem, 2 quo, 3 exquo).
fn divide(
    c: &Ctx<'_>,
    opt: &Options,
    f: &bela_polytools::poly::Poly,
    g: &bela_polytools::poly::Poly,
    which: u8,
) -> bela_core::Result<Vec<bela_polytools::poly::Poly>> {
    if !opt.auto() {
        return c.core.poly_div_in_domain(f, g, which);
    }
    Ok(match which {
        0 => {
            let (q, r) = c.core.poly_div(f, g)?;
            vec![q, r]
        }
        1 => vec![c.core.poly_rem(f, g)?],
        2 => vec![c.core.poly_quo(f, g)?],
        _ => vec![c.core.poly_exquo(f, g)?],
    })
}

fn div(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary2(ctx, a, "div", AUTO_POLYS, |c, o, f, g| {
        let mut qr = divide(c, o, f, g, 0)?;
        let r = qr.pop().expect("two");
        Ok((qr.pop().expect("two"), r))
    })
}

fn rem(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "rem", AUTO_POLYS, |c, o, f, g| {
        Ok(divide(c, o, f, g, 1)?.remove(0))
    })
}

fn quo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "quo", AUTO_POLYS, |c, o, f, g| {
        Ok(divide(c, o, f, g, 2)?.remove(0))
    })
}

fn exquo(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "exquo", AUTO_POLYS, |c, o, f, g| {
        Ok(divide(c, o, f, g, 3)?.remove(0))
    })
}

fn compose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary1(ctx, a, "compose", POLYS, |c, _, f, g| {
        c.core.poly_compose(f, g)
    })
}

fn subresultants(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "subresultants", 2, POLYS)?;
    let pure = ps[0].1;
    let rs = ctx.core.poly_subresultants(&ps[0].0, &ps[1].0)?;
    let p = polys(&opt);
    Ok(Value::List(
        rs.into_iter().map(|r| out(ctx, r, pure, p)).collect(),
    ))
}

/// A unary poly function with one poly result.
fn unary1(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    flags: &[&str],
    f: impl FnOnce(
        &Ctx<'_>,
        &Options,
        &bela_polytools::poly::Poly,
    ) -> Result<bela_polytools::poly::Poly>,
) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, name, 1, flags)?;
    let (p, pure) = &ps[0];
    let r = f(ctx, &opt, p)?;
    Ok(out(ctx, r, *pure, polys(&opt)))
}

fn monic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary1(ctx, a, "monic", AUTO_POLYS, |c, o, f| {
        Ok(if o.auto() {
            c.core.poly_monic(f)?
        } else {
            c.core.poly_monic_in_domain(f)?
        })
    })
}

fn sqf_part(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    unary1(ctx, a, "sqf_part", POLYS, |c, _, f| {
        Ok(c.core.poly_sqf_part(f)?)
    })
}

fn trunc(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    allowed_flags(&a.varkw, AUTO_POLYS)?;
    let mut opt = Options::build(ctx, &a.varargs, &a.varkw)?;
    let (p, pure) = match super::polify::poly_from_expr(ctx, &a.value(0), &mut opt)? {
        Ok(p) => p,
        Err(f) => return Err(super::polify::computation_failed(ctx, "trunc", 1, &f)),
    };
    let m = ctx.sympify_expr(&a.value(1))?;
    let r = ctx.core.poly_trunc(&p, &m)?;
    Ok(out(ctx, r, pure, polys(&opt)))
}

fn discriminant(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "discriminant", 1, POLYS)?;
    let (p, pure) = &ps[0];
    let r = ctx.core.poly_discriminant(p)?;
    Ok(super::polify::out_either(ctx, r, *pure, polys(&opt)))
}

fn sqf_norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "sqf_norm", 1, POLYS)?;
    let (p, pure) = &ps[0];
    let (s, g, r) = ctx.core.poly_sqf_norm(p)?;
    let s = s
        .into_iter()
        .map(|si| Value::Expr(ctx.core.integer(Integer::from(si))))
        .collect();
    let pl = polys(&opt);
    Ok(Value::Tuple(vec![
        Value::List(s),
        out(ctx, g, *pure, pl),
        out(ctx, r, *pure, pl),
    ]))
}

fn content(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, _) = polify(ctx, a, "content", 1, POLYS)?;
    Ok(Value::Expr(ctx.core.poly_content(&ps[0].0)))
}

fn primitive(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "primitive", 1, POLYS)?;
    let (p, pure) = &ps[0];
    let (c, r) = ctx.core.poly_primitive(p)?;
    Ok(Value::Tuple(vec![
        Value::Expr(c),
        out(ctx, r, *pure, polys(&opt)),
    ]))
}

fn decompose(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "decompose", 1, POLYS)?;
    let (p, pure) = &ps[0];
    let rs = ctx.core.poly_decompose(p)?;
    let pl = polys(&opt);
    Ok(Value::List(
        rs.into_iter().map(|r| out(ctx, r, *pure, pl)).collect(),
    ))
}

fn sturm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "sturm", 1, AUTO_POLYS)?;
    let (p, pure) = &ps[0];
    let f = if opt.auto() {
        ctx.core.poly_to_field(p)?
    } else {
        p.clone()
    };
    let rs = ctx.core.poly_sturm(&f)?;
    let pl = polys(&opt);
    Ok(Value::List(
        rs.into_iter().map(|r| out(ctx, r, *pure, pl)).collect(),
    ))
}

fn gff_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, opt) = polify(ctx, a, "gff_list", 1, POLYS)?;
    let (p, pure) = &ps[0];
    let rs = ctx.core.poly_gff_list(p)?;
    let pl = polys(&opt);
    Ok(Value::List(
        rs.into_iter()
            .map(|(g, k)| Value::Tuple(vec![out(ctx, g, *pure, pl), Value::int(k as i64)]))
            .collect(),
    ))
}

fn degree_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (ps, _) = polify(ctx, a, "degree_list", 1, POLYS)?;
    let p = &ps[0].0;
    let u = p.gens.len().saturating_sub(1);
    let degs = bela_polys::densebasic::dmp_degree_list(&p.rep, u);
    let mut items = Vec::with_capacity(degs.len());
    for d in degs {
        if d < 0 {
            return Err(NativeError::Core(Error::Type(
                "Argument of Integer should be of numeric type, got -oo.".into(),
            )));
        }
        items.push(Value::Expr(ctx.core.integer(Integer::from(d))));
    }
    Ok(Value::Tuple(items))
}

/// `terms_gcd(f, *gens, deep=False, clear=True, **args)` (the flags read
/// from `args`).
fn terms_gcd(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let orig = a.value(0);
    let f = ctx.sympify(&orig)?;
    // `isinstance(f, Expr)` of the argument as given: anything else (a
    // string, a number, a poly) and atoms come back sympified.
    let e = match &orig {
        Value::Expr(e) if !bela_core::is_poly_node(e) => e.clone(),
        _ => return Ok(f),
    };
    if e.args().is_empty() {
        return Ok(f);
    }
    let mut args = a.varkw.clone();
    let mut pop = |name: &str, default: bool| -> Result<bool> {
        match args.iter().position(|(k, _)| k == name) {
            Some(i) => {
                let (_, v) = args.remove(i);
                ctx.truthy(&v)
            }
            None => Ok(default),
        }
    };
    let deep = pop("deep", false)?;
    let clear = pop("clear", true)?;
    allowed_flags(&args, POLYS)?;
    let opt = Options::build(ctx, &a.varargs, &args)?;
    let opts = opt.poly_opts();
    let core = ctx.core;
    let r = ctx.detached(|| core.terms_gcd_opts(&e, &opts, deep, clear))?;
    Ok(Value::Expr(r))
}
