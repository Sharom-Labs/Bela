//! More methods of `sympy.polys.polytools.Poly`: generators injected,
//! ejected and trimmed, slices, shifts and transforms, the dense list,
//! roots (counts, isolation, candidates), algebraic lifts and norms, and
//! the factorizations with their coefficient included.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::IsolateApiContext as _;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyApiTransformsContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsAlgebraicContext as _;
use bela_polytools::prelude::PolytoolsDegreeContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::PolytoolsRootsContext as _;
use bela_polytools::prelude::PolytoolsSequencesContext as _;
use bela_polytools::prelude::PolytoolsShapeContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Error;
use bela_core::Expr;
use bela_core::Node;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;
use bela_polytools::polytools::Nested;

use super::gcd::iterable;
use super::methods::{recv, unify_values, wrap};
use super::roots::{bound, group, rational};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Kernel, Lit, Op, Param, Ty, opt, pos, varargs};
use crate::value::Value;

const fn method(
    name: &'static str,
    sympy: &'static str,
    params: &'static [Param],
    k: Kernel,
) -> Op {
    Op::method(name, sympy, "Poly", params, Ty::Any, k)
}

macro_rules! poly_method {
    ($stat:ident, $name:literal, $params:expr, $kernel:ident) => {
        pub static $stat: Op = method(
            concat!("Poly.", $name),
            concat!("sympy.polys.polytools.Poly.", $name),
            $params,
            $kernel,
        );
    };
}

const F: &[Param] = &[pos("f", Ty::Any)];
const F_GENS: &[Param] = &[pos("f", Ty::Any), varargs("gens", Ty::Expr)];
const ROOTS: &[Param] = &[
    pos("f", Ty::Any),
    opt("multiple", Ty::Truthy, Lit::Bool(true)),
    opt("radicals", Ty::Truthy, Lit::Bool(true)),
];

poly_method!(
    INJECT,
    "inject",
    &[
        pos("f", Ty::Any),
        opt("front", Ty::Truthy, Lit::Bool(false))
    ],
    inject
);
poly_method!(EJECT, "eject", F_GENS, eject);
poly_method!(EXCLUDE, "exclude", F, exclude);
poly_method!(
    LTRIM,
    "ltrim",
    &[pos("f", Ty::Any), pos("gen", Ty::Any)],
    ltrim
);
poly_method!(HAS_ONLY_GENS, "has_only_gens", F_GENS, has_only_gens);
poly_method!(
    HOMOGENIZE,
    "homogenize",
    &[pos("f", Ty::Any), pos("s", Ty::Any)],
    homogenize
);
poly_method!(
    SLICE,
    "slice",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        pos("m", Ty::Any),
        opt("n", Ty::Any, Lit::None),
    ],
    slice
);
poly_method!(
    SHIFT_LIST,
    "shift_list",
    &[pos("f", Ty::Any), pos("a", Ty::Any)],
    shift_list
);
poly_method!(
    TRANSFORM,
    "transform",
    &[pos("f", Ty::Any), pos("p", Ty::Any), pos("q", Ty::Any)],
    transform
);
poly_method!(
    AS_LIST,
    "as_list",
    &[
        pos("f", Ty::Any),
        opt("native", Ty::Truthy, Lit::Bool(false))
    ],
    as_list
);
poly_method!(
    AS_DICT,
    "as_dict",
    &[
        pos("f", Ty::Any),
        opt("native", Ty::Truthy, Lit::Bool(false)),
        opt("zero", Ty::Truthy, Lit::Bool(false)),
    ],
    as_dict
);
poly_method!(
    RETRACT,
    "retract",
    &[pos("f", Ty::Any), opt("field", Ty::Any, Lit::None)],
    retract
);
poly_method!(
    STURM,
    "sturm",
    &[
        pos("self", Ty::Any),
        opt("auto", Ty::Truthy, Lit::Bool(true))
    ],
    sturm
);
poly_method!(LIFT, "lift", F, lift);
poly_method!(NORM, "norm", F, norm);
poly_method!(
    COUNT_ROOTS,
    "count_roots",
    &[
        pos("f", Ty::Any),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
    ],
    count_roots
);
poly_method!(
    REFINE_ROOT,
    "refine_root",
    &[
        pos("f", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("fast", Ty::Truthy, Lit::Bool(false)),
        opt("check_sqf", Ty::Truthy, Lit::Bool(false)),
    ],
    refine_root
);
poly_method!(REAL_ROOTS, "real_roots", ROOTS, real_roots);
poly_method!(ALL_ROOTS, "all_roots", ROOTS, all_roots);
poly_method!(NTH, "nth", &[pos("f", Ty::Any), varargs("N", Ty::Any)], nth);
poly_method!(
    SQF_LIST_INCLUDE,
    "sqf_list_include",
    &[pos("f", Ty::Any), opt("all", Ty::Truthy, Lit::Bool(false))],
    sqf_list_include
);
poly_method!(
    FACTOR_LIST_INCLUDE,
    "factor_list_include",
    F,
    factor_list_include
);
poly_method!(
    CANCEL,
    "cancel",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("include", Ty::Truthy, Lit::Bool(false)),
    ],
    cancel
);
poly_method!(
    MAKE_MONIC_OVER_INTEGERS_BY_SCALING_ROOTS,
    "make_monic_over_integers_by_scaling_roots",
    F,
    make_monic
);
poly_method!(
    WHICH_REAL_ROOTS,
    "which_real_roots",
    &[pos("f", Ty::Any), pos("candidates", Ty::Any)],
    which_real_roots
);
poly_method!(
    WHICH_ALL_ROOTS,
    "which_all_roots",
    &[pos("f", Ty::Any), pos("candidates", Ty::Any)],
    which_all_roots
);
poly_method!(
    SAME_ROOT,
    "same_root",
    &[pos("f", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    same_root
);

fn inject(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let front = a.truthy(ctx, 1)?;
    Ok(wrap(ctx.core.poly_inject_gens(&p, front)?, pure))
}

fn eject(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let gens = a
        .varargs
        .iter()
        .map(|g| ctx.convert(g))
        .collect::<Result<Vec<_>>>()?;
    Ok(wrap(ctx.core.poly_eject_gens(&p, &gens)?, pure))
}

fn exclude(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(wrap(ctx.core.poly_exclude(&p), pure))
}

/// `f._gen_to_level(gen)`.
fn level(ctx: &Ctx<'_>, p: &Poly, v: &Value) -> Result<usize> {
    let g = match v {
        Value::Int(i) => ctx.core.integer(i.clone()),
        v => ctx.sympify_expr(v)?,
    };
    Ok(ctx.core.poly_gen_level(p, &g)?)
}

fn ltrim(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let j = level(ctx, &p, &a.value(1))?;
    Ok(wrap(ctx.core.poly_ltrim_gens(&p, j)?, pure))
}

fn has_only_gens(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let mut levels = Vec::with_capacity(a.varargs.len());
    for g in &a.varargs {
        let e = ctx.sympify_expr(g)?;
        match p.gens.iter().position(|x| *x == e) {
            Some(i) => levels.push(i),
            None => {
                return Err(NativeError::Core(Error::Polynomial(format!(
                    "GeneratorsError: {} doesn't have {} as generator",
                    ctx.host.to_str(&a.value(0))?,
                    ctx.host.to_str(g)?
                ))));
            }
        }
    }
    Ok(Value::Bool(ctx.core.poly_has_only_levels(&p, &levels)))
}

fn homogenize(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let s = a.value(1);
    let sym = match &s {
        Value::Expr(e) if matches!(e.node(), Node::Symbol(_)) => e.clone(),
        other => {
            return Err(NativeError::Core(Error::Type(format!(
                "``Symbol`` expected, got {}",
                ctx.host.type_repr(other)
            ))));
        }
    };
    Ok(wrap(ctx.core.poly_homogenize(&p, &sym), pure))
}

fn slice(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (j, m, n) = match a.value(3) {
        Value::None => (0, a.value(1), a.value(2)),
        n => (level(ctx, &p, &a.value(1))?, a.value(2), n),
    };
    let m = ctx.index(&m, "m")?.max(0) as usize;
    let n = ctx.index(&n, "n")?.max(0) as usize;
    Ok(wrap(ctx.core.poly_slice(&p, m, n, j), pure))
}

fn shift_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let v = a.value(1);
    let items = iterable(ctx, &v)?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(&v)
        )))
    })?;
    let xs = items
        .iter()
        .map(|x| ctx.convert(x))
        .collect::<Result<Vec<_>>>()?;
    Ok(wrap(ctx.core.poly_shift_list(&p, &xs)?, pure))
}

fn transform(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, pure) = recv(ctx, a)?;
    let poly = |i: usize| -> Result<Poly> {
        match ctx.poly_of(&a.value(i))? {
            Some((p, _)) => Ok(p),
            None => Err(NativeError::Core(Error::Type(format!(
                "'{}' object has no attribute 'gens'",
                ctx.host.type_name(&a.value(i))
            )))),
        }
    };
    let (p, q) = (poly(1)?, poly(2)?);
    if [&f, &p, &q]
        .iter()
        .any(|g| g.gens.len() != 1 || g.gens != f.gens)
    {
        return Err(NativeError::Core(Error::InvalidArgument(
            "Polynomials must be univariate in the same variable".into(),
        )));
    }
    let (p, q) = ctx.core.poly_unify(&p, &q)?;
    let (f, p) = ctx.core.poly_unify(&f, &p)?;
    let (f, q) = ctx.core.poly_unify(&f, &q)?;
    let (p, _) = ctx.core.poly_unify(&p, &f)?;
    Ok(wrap(ctx.core.poly_transform(&f, &p, &q)?, pure))
}

fn nested(n: Nested) -> Value {
    match n {
        Nested::Leaf(e) => Value::Expr(e),
        Nested::List(xs) => Value::List(xs.into_iter().map(nested).collect()),
    }
}

fn as_list(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if a.truthy(ctx, 1)? {
        return Err(NativeError::Core(Error::NotImplemented(
            "as_list(native=True)".into(),
        )));
    }
    Ok(nested(ctx.core.poly_as_list(&p)))
}

fn as_dict(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if a.truthy(ctx, 1)? {
        return Err(NativeError::Core(Error::NotImplemented(
            "as_dict(native=True)".into(),
        )));
    }
    let zero = a.truthy(ctx, 2)?;
    let mut terms = ctx.core.poly_as_dict(&p);
    if terms.is_empty() && zero {
        terms.push((vec![0; p.gens.len()], ctx.core.zero()));
    }
    Ok(Value::Dict(
        terms
            .into_iter()
            .map(|(m, c)| {
                (
                    Value::Tuple(m.into_iter().map(|e| Value::int(e as i64)).collect()),
                    Value::Expr(c),
                )
            })
            .collect(),
    ))
}

fn retract(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let field = match a.value(1) {
        Value::None => false,
        v => ctx.truthy(&v)?,
    };
    Ok(wrap(ctx.core.poly_retract_to(&p, field)?, pure))
}

fn sturm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let f = if a.truthy(ctx, 1)? {
        ctx.core.poly_to_field(&p)?
    } else {
        p
    };
    Ok(Value::List(
        ctx.core
            .poly_sturm(&f)?
            .into_iter()
            .map(|g| wrap(g, pure))
            .collect(),
    ))
}

fn lift(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(wrap(ctx.core.poly_lift(&p)?, pure))
}

fn norm(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    Ok(wrap(ctx.core.poly_norm(&p)?, pure))
}

fn count_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let inf = bound(ctx, &a.value(1))?;
    let sup = bound(ctx, &a.value(2))?;
    let n = ctx.core.poly_count_roots(&p, inf.as_ref(), sup.as_ref())?;
    Ok(Value::Expr(ctx.core.integer(n)))
}

fn refine_root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, _) = recv(ctx, a)?;
    if a.truthy(ctx, 6)? && !ctx.core.poly_is_sqf(&f)? {
        return Err(NativeError::Core(Error::Polynomial(
            "only square-free polynomials supported".into(),
        )));
    }
    let eps = match a.value(3) {
        Value::None => None,
        v => {
            let q = rational(ctx, &v)?;
            if q <= num_rational::BigRational::from_integer(0.into()) {
                return Err(NativeError::Core(Error::InvalidArgument(
                    "'eps' must be a positive rational".into(),
                )));
            }
            Some(q)
        }
    };
    let steps = match a.value(4) {
        Value::None if eps.is_none() => Some(1),
        Value::None => None,
        v => Some(ctx.index(&v, "steps")?.max(0) as usize),
    };
    let fast = a.truthy(ctx, 5)?;
    let s = rational(ctx, &a.value(1))?;
    let t = rational(ctx, &a.value(2))?;
    let (x, y) = ctx
        .core
        .poly_refine_root(&f, &s, &t, eps.as_ref(), steps, fast)?;
    Ok(Value::Tuple(vec![Value::Expr(x), Value::Expr(y)]))
}

fn roots_of(ctx: &Ctx<'_>, a: &Args, real: bool) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let multiple = a.truthy(ctx, 1)?;
    let radicals = a.truthy(ctx, 2)?;
    let core = ctx.core;
    let roots = ctx.detached(|| {
        if real {
            core.rootof_real_roots(&p, radicals)
        } else {
            core.rootof_all_roots(&p, radicals)
        }
    })?;
    Ok(Value::List(if multiple {
        roots.into_iter().map(Value::Expr).collect()
    } else {
        group(roots)
    }))
}

fn real_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    roots_of(ctx, a, true)
}

fn all_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    roots_of(ctx, a, false)
}

fn nth(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    if a.varargs.len() != p.gens.len() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "exponent of each generator must be specified".into(),
        )));
    }
    let mut negative = None;
    let n = a
        .varargs
        .iter()
        .enumerate()
        .map(|(axis, v)| {
            let exponent = ctx.index(v, "N")?;
            if exponent < 0 && negative.is_none() {
                negative = Some((axis, exponent));
            }
            Ok(exponent as usize)
        })
        .collect::<Result<Vec<_>>>()?;
    if let Some((axis, exponent)) = negative {
        // A missing outer coefficient exits before indexing its descendants.
        // Do not clamp a negative index to the constant coefficient.
        let mut dense = &p.rep;
        for &index in &n[..axis] {
            if index >= dense.len() {
                return Ok(Value::Expr(ctx.core.poly_nth(&p, &[])));
            }
            if let bela_polys::densebasic::Dmp::N(children) = dense {
                dense = &children[children.len() - 1 - index];
            }
        }
        return Err(Error::Index(format!("`n` must be non-negative, got {exponent}")).into());
    }
    Ok(Value::Expr(ctx.core.poly_nth(&p, &n)))
}

fn factor_pairs(fs: Vec<(Poly, usize)>, pure: bool) -> Value {
    Value::List(
        fs.into_iter()
            .map(|(g, k)| Value::Tuple(vec![wrap(g, pure), Value::int(k as i64)]))
            .collect(),
    )
}

fn sqf_list_include(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let all = a.truthy(ctx, 1)?;
    Ok(factor_pairs(ctx.core.poly_sqf_list_include(&p, all)?, pure))
}

fn factor_list_include(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let core = ctx.core;
    let (c, mut fs) = ctx.detached(|| core.poly_factor_list_pub(&p))?;
    if fs.is_empty() {
        let o = PolyOpts {
            domain: Some(p.dom.clone()),
            ..PolyOpts::with_gens(&p.gens)
        };
        return Ok(factor_pairs(vec![(core.poly_new_opts(&c, &o)?, 1)], pure));
    }
    fs[0].0 = core.poly_ground_op(&fs[0].0, "mul", &c)?;
    Ok(factor_pairs(fs, pure))
}

fn cancel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g, pure) = unify_values(ctx, &a.value(0), &a.value(1))?;
    if a.truthy(ctx, 2)? {
        let (p, q) = ctx.core.poly_cancel_include(&f, &g)?;
        return Ok(Value::Tuple(vec![wrap(p, pure), wrap(q, pure)]));
    }
    let (c, p, q) = ctx.core.poly_cancel_pair(&f, &g)?;
    Ok(Value::Tuple(vec![
        Value::Expr(c),
        wrap(p, pure),
        wrap(q, pure),
    ]))
}

fn make_monic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    let (g, c) = ctx.core.poly_make_monic_over_integers(&p)?;
    // The already-monic ZZ shortcut returns the literal scaling factor 1;
    // computing a scale in QQ returns a symbolic integer even when it is 1.
    let scale = if p.dom == bela_polys::domain::Dom::ZZ && ctx.core.poly_lc(&p).is_one() {
        Value::int(1)
    } else {
        Value::Expr(c)
    };
    Ok(Value::Tuple(vec![wrap(g, pure), scale]))
}

fn candidates(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let items = iterable(ctx, v)?.ok_or_else(|| {
        NativeError::Core(Error::Type(format!(
            "'{}' object is not iterable",
            ctx.host.type_name(v)
        )))
    })?;
    items.iter().map(|x| ctx.sympify_expr(x)).collect()
}

fn which_roots(ctx: &Ctx<'_>, a: &Args, real: bool) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let cs = candidates(ctx, &a.value(1))?;
    let core = ctx.core;
    let rs = ctx.detached(|| core.poly_which_roots(&p, &cs, real))?;
    Ok(Value::List(rs.into_iter().map(Value::Expr).collect()))
}

fn which_real_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    which_roots(ctx, a, true)
}

fn which_all_roots(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    which_roots(ctx, a, false)
}

fn same_root(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let x = ctx.sympify_expr(&a.value(1))?;
    let y = ctx.sympify_expr(&a.value(2))?;
    Ok(Value::Bool(ctx.core.poly_same_root(&p, &x, &y)?))
}

poly_method!(
    INTERVALS,
    "intervals",
    &[
        pos("f", Ty::Any),
        opt("all", Ty::Truthy, Lit::Bool(false)),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Truthy, Lit::Bool(false)),
        opt("sqf", Ty::Truthy, Lit::Bool(false)),
    ],
    intervals
);
poly_method!(
    INTEGRATE,
    "integrate",
    &[
        pos("self", Ty::Any),
        varargs("specs", Ty::Any),
        crate::op::varkw("args"),
    ],
    integrate
);

poly_method!(
    DIFF,
    "diff",
    &[
        pos("f", Ty::Any),
        varargs("specs", Ty::Any),
        crate::op::varkw("kwargs"),
    ],
    diff
);

/// `QQ.convert(v)` of an optional bound.
fn opt_rational(ctx: &Ctx<'_>, v: &Value) -> Result<Option<num_rational::BigRational>> {
    if v.is_none() {
        return Ok(None);
    }
    rational(ctx, v).map(Some)
}

/// `Poly.intervals(all, eps, inf, sup, fast, sqf)`: isolating intervals
/// of the real roots (and with `all` the complex rectangles), with their
/// multiplicities unless `sqf`.
fn intervals(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let all = a.truthy(ctx, 1)?;
    let eps = opt_rational(ctx, &a.value(2))?;
    if let Some(e) = &eps
        && *e <= num_rational::BigRational::from_integer(0.into())
    {
        return Err(NativeError::Core(Error::InvalidArgument(
            "'eps' must be a positive rational".into(),
        )));
    }
    let inf = opt_rational(ctx, &a.value(3))?;
    let sup = opt_rational(ctx, &a.value(4))?;
    let fast = a.truthy(ctx, 5)?;
    let sqf = a.truthy(ctx, 6)?;
    let core = ctx.core;
    let (real, cplx) = ctx.detached(|| {
        core.poly_intervals(&p, all, eps.as_ref(), inf.as_ref(), sup.as_ref(), fast, sqf)
    })?;
    let side = |v: Vec<((Expr, Expr), usize)>| -> Value {
        Value::List(
            v.into_iter()
                .map(|((s, t), k)| {
                    let iv = Value::Tuple(vec![Value::Expr(s), Value::Expr(t)]);
                    if sqf {
                        iv
                    } else {
                        Value::Tuple(vec![iv, Value::int(k as i64)])
                    }
                })
                .collect(),
        )
    };
    Ok(if all {
        Value::Tuple(vec![side(real), side(cplx)])
    } else {
        side(real)
    })
}

/// `Poly.integrate(*specs, auto=True)`: each spec a generator or
/// `(gen, m)`, over the field of a ring domain.
fn integrate(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, pure) = recv(ctx, a)?;
    for (k, v) in &a.varkw {
        if k == "auto" && !ctx.truthy(v)? {
            return Err(NativeError::Core(Error::NotImplemented(
                "integrate with auto=False".into(),
            )));
        }
    }
    if a.varargs.is_empty() {
        return Ok(wrap(ctx.core.poly_integrate(&p, 0, 1)?, pure));
    }
    let mut f = p;
    for spec in &a.varargs {
        let (g, m) = match tuple_items(spec) {
            Some(xs) if xs.len() == 2 => (xs[0].clone(), ctx.index(&xs[1], "m")?),
            _ => (spec.clone(), 1),
        };
        let j = level(ctx, &f, &g)?;
        f = ctx.core.poly_integrate(&f, j, m.max(0) as usize)?;
    }
    Ok(wrap(f, pure))
}

/// `Poly.diff(*specs, **kwargs)`: with `evaluate=False` the unevaluated
/// `Derivative(f, *specs, **kwargs)`; else each spec a generator or
/// `(gen, m)` (`int(m)`), by default once by the first generator.
fn diff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some((_, ev)) = a.varkw.iter().find(|(k, _)| k == "evaluate")
        && !ctx.truthy(ev)?
    {
        return crate::derivative_policy::derivative_new(
            ctx,
            a.value(0),
            a.varargs.clone(),
            a.varkw.clone(),
            true,
        );
    }
    let (p, pure) = recv(ctx, a)?;
    if a.varargs.is_empty() {
        return Ok(wrap(ctx.core.poly_diff(&p, 0, 1)?, pure));
    }
    let mut f = p;
    for spec in &a.varargs {
        let (g, m) = match spec {
            Value::List(xs) | Value::Tuple(xs) => {
                if xs.len() != 2 {
                    return Err(NativeError::Core(Error::InvalidArgument(if xs.len() > 2 {
                        format!("too many values to unpack (expected 2, got {})", xs.len())
                    } else {
                        format!("not enough values to unpack (expected 2, got {})", xs.len())
                    })));
                }
                let m = ctx.host.int(&xs[1])?;
                (xs[0].clone(), m.to_i64().unwrap_or(i64::MAX))
            }
            _ => (spec.clone(), 1),
        };
        let j = level(ctx, &f, &g)?;
        f = ctx.core.poly_diff(&f, j, m.max(0) as usize)?;
    }
    Ok(wrap(f, pure))
}

/// The items of a tuple or list argument (a native one or a `Tuple`).
pub fn tuple_items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Expr(e) => match e.node() {
            Node::Compound(bela_core::Compound::Tuple, a) => {
                Some(a.iter().cloned().map(Value::Expr).collect())
            }
            _ => None,
        },
        _ => None,
    }
}

poly_method!(
    COEFF_MONOMIAL,
    "coeff_monomial",
    &[pos("f", Ty::Any), pos("monom", Ty::Any)],
    coeff_monomial
);
poly_method!(
    COEFF,
    "coeff",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("n", Ty::Any, Lit::Int(1)),
        opt("right", Ty::Any, Lit::Bool(false)),
    ],
    coeff
);

/// `f.coeff_monomial(monom)`: `f.nth(*Monomial(monom, f.gens).exponents)`.
fn coeff_monomial(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, _) = recv(ctx, a)?;
    let m = a.value(1);
    let exps: Vec<i64> = match &m {
        Value::List(xs) | Value::Tuple(xs) => xs
            .iter()
            .map(|v| ctx.index(v, "monom"))
            .collect::<Result<_>>()?,
        v => {
            let e = ctx.sympify_expr(v)?;
            let bad = || {
                NativeError::Core(Error::InvalidArgument(format!(
                    "Expected a monomial got {}",
                    bela_core::display::to_str(&e)
                )))
            };
            let mut exps = vec![0i64; p.gens.len()];
            let factors: Vec<Expr> = match e.node() {
                Node::Mul(xs) => xs.to_vec(),
                _ => vec![e.clone()],
            };
            for f in &factors {
                if f.as_number().is_some_and(|n| n.is_one()) {
                    continue;
                }
                let (b, x) = match f.node() {
                    Node::Pow([b, x]) => (b.clone(), x.clone()),
                    _ => (f.clone(), ctx.core.one()),
                };
                let k = match x.as_number() {
                    Some(bela_core::Number::Integer(i)) => i.to_i64().filter(|k| *k > 0),
                    _ => None,
                };
                match (p.gens.iter().position(|g| *g == b), k) {
                    (Some(i), Some(k)) => exps[i] += k,
                    _ => return Err(bad()),
                }
            }
            exps
        }
    };
    if exps.len() != p.gens.len() {
        return Err(NativeError::Core(Error::InvalidArgument(
            "exponent of each generator must be specified".into(),
        )));
    }
    let n: Vec<usize> = exps.iter().map(|e| (*e).max(0) as usize).collect();
    Ok(Value::Expr(ctx.core.poly_nth(&p, &n)))
}

/// `f.coeff(x, n=1, right=False)`: SymPy refuses it on a `Poly`.
fn coeff(_ctx: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(NativeError::Core(Error::NotImplemented(
        "Either convert to Expr with `as_expr` method to use Expr's coeff method or else use the `coeff_monomial` method of Polys.".into(),
    )))
}
