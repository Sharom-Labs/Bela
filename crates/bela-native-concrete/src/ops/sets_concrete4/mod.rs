//! Remaining finite set and summation helpers: engine-backed operations.
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt, pos, varargs, varkw},
};
use bela_concrete::prelude::DeltaSumProductContext as _;
use bela_concrete::prelude::SummationsContext as _;
use bela_concrete::prelude::SummationsDirectContext as _;
use bela_concrete::prelude::SummationsHypergeometricContext as _;
use bela_concrete::prelude::SummationsResiduesContext as _;
use bela_concrete::prelude::SummationsSymbolicContext as _;
use bela_concrete::prelude::SummationsTelescopingContext as _;
#[allow(unused_imports)]
use bela_concrete::prelude::*;
use bela_core::{Compound, Error, Expr, Node};
use bela_polytools::prelude::GosperContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_sets::prelude::FancysetsComplexRegionContext as _;
use bela_sets::prelude::FancysetsNormalizeThetaContext as _;
use bela_sets::prelude::RootContext as _;
use bela_sets::prelude::SetexprContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;
use bela_sets::setexpr::SetOp;
fn seq(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let it = c.host.iterator(v)?;
    let mut out = vec![];
    while let Some(x) = c.host.next_item(&it)? {
        out.push(x)
    }
    Ok(out)
}
fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    seq(c, v)?.iter().map(|x| c.sympify_expr(x)).collect()
}
fn option(v: Option<Expr>) -> Value {
    v.map_or(Value::None, Value::Expr)
}
fn sets(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    Ok(Value::Expr(match a.op.name {
        "set_add" | "set_sub" | "set_mul" | "set_div" | "set_pow" => c.core.set_operation(
            SetOp::from_name(&a.op.name[4..]).unwrap(),
            &e,
            &a.expr(c, 1)?,
        )?,
        "Complement.reduce" => c.core.set_complement(&e, &a.expr(c, 1)?, true)?,
        "SymmetricDifference.reduce" => {
            c.core.set_symmetric_difference(&e, &a.expr(c, 1)?, true)?
        }
        "normalize_theta_set" => c.core.normalize_theta_set(&e)?,
        "ImageSet.doit" => {
            // `ImageSet.doit` reads `self.lamda` first.
            if !matches!(e.node(), Node::Compound(Compound::ImageSet, _)) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'lamda'",
                    c.host.type_name(&a.value(0))
                ))
                .into());
            }
            c.core.imageset_doit(&e)?
        }
        "ProductSet.flatten" => {
            fn walk(e: &Expr, v: &mut Vec<Expr>) {
                if matches!(e.node(), Node::Compound(Compound::ProductSet, _)) {
                    for x in e.args() {
                        walk(x, v)
                    }
                } else {
                    v.push(e.clone())
                }
            }
            let mut v = vec![];
            walk(&e, &mut v);
            c.core.product_set(v)?
        }
        _ => unreachable!(),
    }))
}
fn simplify_sets(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = exprs(c, &a.value(0))?;
    Ok(Value::Expr(if a.op.name == "simplify_union" {
        c.core.set_union(xs, true)?
    } else {
        c.core.set_intersection(xs, true)?
    }))
}
fn convert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(if a.op.name == "Ordinal.convert" {
        c.core.ordinal_convert(&a.expr(c, 1)?)?
    } else {
        c.core.complex_region_from_real(&a.expr(c, 1)?)?
    }))
}
fn accum(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    // C dispatches on the name: another receiver lacks the method.
    if !matches!(
        e.node(),
        bela_core::Node::Compound(bela_core::Compound::AccumBounds, _)
    ) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            c.host.type_name(&a.value(0)),
            a.op.name.rsplit('.').next().unwrap_or(a.op.name)
        ))
        .into());
    }
    let x = a.expr(c, 1)?;
    Ok(option(if a.op.name.ends_with("intersection") {
        c.core.accum_intersection(&e, &x)?
    } else {
        c.core.accum_union(&e, &x)?
    }))
}
fn limits(c: &Ctx<'_>, v: &Value) -> Result<[Expr; 3]> {
    let x = exprs(c, v)?;
    x.try_into()
        .map_err(|x: Vec<Expr>| Error::Type(format!("expected 3 limits, got {}", x.len())).into())
}
fn sums(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.expr(c, 0)?;
    if a.op.name == "gosper_term" {
        return Ok(option(c.core.gosper_term(&f, &a.expr(c, 1)?)?));
    }
    if a.op.name == "gosper_sum" {
        let k = a.value(1);
        let result = if let Ok(ks) = limits(c, &k) {
            c.core.gosper_sum(&f, &ks[0], &ks[1], &ks[2])?
        } else {
            c.core.gosper_sum_indefinite(&f, &c.sympify_expr(&k)?)?
        };
        return Ok(option(result));
    }
    if a.op.name == "telescopic" || a.op.name == "telescopic_direct" {
        let r = a.expr(c, 1)?;
        let n = if a.op.name == "telescopic_direct" {
            a.value(2)
        } else {
            Value::None
        };
        let ks = limits(c, &a.value(if n.is_none() { 2 } else { 3 }))?;
        return Ok(option(if n.is_none() {
            c.core.telescopic_pub(&f, &r, &ks[0], &ks[1], &ks[2])?
        } else {
            Some(
                c.core
                    .telescopic_direct(&f, &r, c.index(&n, "n")?, &ks[0], &ks[1], &ks[2])?,
            )
        }));
    }
    let v = a.value(1);
    let raw = seq(c, &v)?;
    let xs = raw
        .iter()
        .map(|x| c.sympify_expr(x))
        .collect::<Result<Vec<_>>>()?;
    let ks: [Expr; 3] = xs
        .try_into()
        .map_err(|xs: Vec<Expr>| Error::Type(format!("expected 3 limits, got {}", xs.len())))?;
    // This helper reads attributes of the raw limits before doing any
    // sympification, including the short circuit on the lower endpoint.
    if a.op.name == "eval_sum_residue" {
        let plain_int = |v: &Value| matches!(v, Value::Int(_) | Value::Bool(_));
        let bad = if plain_int(&raw[1]) {
            Some(&raw[1])
        } else if plain_int(&raw[2]) && bela_core::is_comparable(&ks[1]) {
            Some(&raw[2])
        } else {
            None
        };
        if let Some(v) = bad {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_comparable'",
                c.host.type_name(v)
            ))
            .into());
        }
    }
    Ok(match a.op.name {
        "deltaproduct" => Value::Expr(c.core.deltaproduct(
            &f,
            &ks[0],
            &ks[1],
            &ks[2],
            matches!(raw[1], Value::Int(_)) && matches!(raw[2], Value::Int(_)),
        )?),
        "deltasummation" => Value::Expr(c.core.deltasummation(
            &f,
            &ks[0],
            &ks[1],
            &ks[2],
            c.truthy(&a.value(2))?,
        )?),
        "eval_sum" => option(c.core.eval_sum(&f, &ks[0], &ks[1], &ks[2])?),
        "eval_sum_direct" => Value::Expr(c.core.eval_sum_direct(&f, &ks[0], &ks[1], &ks[2])?),
        "eval_sum_symbolic" => option(c.core.eval_sum_symbolic(&f, &ks[0], &ks[1], &ks[2])?),
        "eval_sum_hyper" => option(c.core.eval_sum_hyper(&f, &ks[0], &ks[1], &ks[2])?),
        "eval_sum_residue" => option(c.core.eval_sum_residue(&f, &ks[0], &ks[1], &ks[2])?),
        _ => unreachable!(),
    })
}

fn piecewise_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![];
    for v in &a.varargs {
        let x = exprs(c, v)?;
        if x.len() != 2 {
            return Err(
                Error::Type("Piecewise arguments must be (expr, cond) pairs".into()).into(),
            );
        }
        args.push(c.core.expr_cond_pair_new(&x[0], &x[1])?)
    }
    Ok(option(
        c.core.func_eval(bela_core::Func::Piecewise, &args)?,
    ))
}

pub static B0: Op = Op::function(
    "deltaproduct",
    "sympy.concrete.delta.deltaproduct",
    &[pos("f", Ty::Any), pos("limit", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B1: Op = Op::function(
    "deltasummation",
    "sympy.concrete.delta.deltasummation",
    &[
        pos("f", Ty::Any),
        pos("limit", Ty::Any),
        opt("no_piecewise", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    sums,
);

pub static B2: Op = Op::function(
    "gosper_sum",
    "sympy.concrete.gosper.gosper_sum",
    &[pos("f", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B3: Op = Op::function(
    "gosper_term",
    "sympy.concrete.gosper.gosper_term",
    &[pos("f", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B4: Op = Op::function(
    "eval_sum",
    "sympy.concrete.summations.eval_sum",
    &[pos("f", Ty::Any), pos("limits", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B5: Op = Op::function(
    "eval_sum_direct",
    "sympy.concrete.summations.eval_sum_direct",
    &[pos("expr", Ty::Any), pos("limits", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B6: Op = Op::function(
    "eval_sum_hyper",
    "sympy.concrete.summations.eval_sum_hyper",
    &[pos("f", Ty::Any), pos("i_a_b", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B7: Op = Op::function(
    "eval_sum_residue",
    "sympy.concrete.summations.eval_sum_residue",
    &[pos("f", Ty::Any), pos("i_a_b", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B8: Op = Op::function(
    "eval_sum_symbolic",
    "sympy.concrete.summations.eval_sum_symbolic",
    &[pos("f", Ty::Any), pos("limits", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B9: Op = Op::function(
    "telescopic",
    "sympy.concrete.summations.telescopic",
    &[pos("L", Ty::Any), pos("R", Ty::Any), pos("limits", Ty::Any)],
    Ty::Any,
    sums,
);

pub static B10: Op = Op::function(
    "telescopic_direct",
    "sympy.concrete.summations.telescopic_direct",
    &[
        pos("L", Ty::Any),
        pos("R", Ty::Any),
        pos("n", Ty::Any),
        pos("limits", Ty::Any),
    ],
    Ty::Any,
    sums,
);

pub static B11: Op = Op::function(
    "normalize_theta_set",
    "sympy.sets.fancysets.normalize_theta_set",
    &[pos("theta", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B12: Op = Op::function(
    "set_add",
    "sympy.sets.sets.set_add",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B13: Op = Op::function(
    "set_div",
    "sympy.sets.sets.set_div",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B14: Op = Op::function(
    "set_mul",
    "sympy.sets.sets.set_mul",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B15: Op = Op::function(
    "set_pow",
    "sympy.sets.sets.set_pow",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B16: Op = Op::function(
    "set_sub",
    "sympy.sets.sets.set_sub",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B17: Op = Op::function(
    "simplify_intersection",
    "sympy.sets.sets.simplify_intersection",
    &[pos("args", Ty::Any)],
    Ty::Any,
    simplify_sets,
);

pub static B18: Op = Op::function(
    "simplify_union",
    "sympy.sets.sets.simplify_union",
    &[pos("args", Ty::Any)],
    Ty::Any,
    simplify_sets,
);

pub static B19: Op = Op::method(
    "AccumulationBounds.intersection",
    "sympy.calculus.accumulationbounds.AccumulationBounds.intersection",
    "AccumulationBounds",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    accum,
);

pub static B20: Op = Op::method(
    "AccumulationBounds.union",
    "sympy.calculus.accumulationbounds.AccumulationBounds.union",
    "AccumulationBounds",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    accum,
);

pub static B22: Op = Op::method(
    "Complement.reduce",
    "sympy.sets.sets.Complement.reduce",
    "Complement",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    sets,
)
.staticmethod();

pub static B23: Op = Op::method(
    "ComplexRegion.from_real",
    "sympy.sets.fancysets.ComplexRegion.from_real",
    "ComplexRegion",
    &[pos("cls", Ty::Any), pos("sets", Ty::Any)],
    Ty::Any,
    convert,
)
.classmethod();

pub static B25: Op = Op::method(
    "ImageSet.doit",
    "sympy.sets.fancysets.ImageSet.doit",
    "ImageSet",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    sets,
);

pub static B26: Op = Op::method(
    "Ordinal.convert",
    "sympy.sets.ordinals.Ordinal.convert",
    "Ordinal",
    &[pos("cls", Ty::Any), pos("integer_value", Ty::Any)],
    Ty::Any,
    convert,
)
.classmethod();

pub static B27: Op = Op::method(
    "Piecewise.eval",
    "sympy.functions.elementary.piecewise.Piecewise.eval",
    "Piecewise",
    &[pos("cls", Ty::Any), varargs("_args", Ty::Any)],
    Ty::Any,
    piecewise_eval,
)
.classmethod();

pub static B28: Op = Op::method(
    "ProductSet.flatten",
    "sympy.sets.sets.ProductSet.flatten",
    "ProductSet",
    &[pos("self", Ty::Any)],
    Ty::Any,
    sets,
);

pub static B29: Op = Op::method(
    "SymmetricDifference.reduce",
    "sympy.sets.sets.SymmetricDifference.reduce",
    "SymmetricDifference",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    sets,
)
.staticmethod();

/// Engine constructor for bounds fixtures; the legacy Python constructor
/// stays in place because its borrowed binding is faster.
pub static ACCUM_NEW: Op = Op::function(
    "_accum_bounds",
    "sympy_bela.calculus.accumulationbounds._accum_bounds",
    &[pos("min", Ty::Any), pos("max", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(
            c.core.accum_new(&a.expr(c, 0)?, &a.expr(c, 1)?)?,
        ))
    },
);
