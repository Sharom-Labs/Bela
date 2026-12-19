//! Simplification helpers whose policies are shared by both adapters.
use crate::bind::Args;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varkw};
use crate::{Ctx, Value};
use bela_simplify::prelude::HyperexpandContext as _;
use bela_simplify::prelude::SumsimpContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
fn expr(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<bela_core::Expr> {
    ctx.sympify_expr(&a.value(i))
}
fn sub_pre_entry(core: &bela_core::Context, values: &[bela_core::Expr]) -> Result<Value> {
    Ok(Value::Expr(core.sub_pre_pub(&values[0])?))
}
fn sub_pre(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    sub_pre_entry(ctx.core, &[e])
}
fn sub_post(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    Ok(Value::Expr(ctx.core.sub_post_pub(&e)?))
}
fn sqrt_depth(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expr(ctx, a, 0)?;
    Ok(Value::Int(
        bela_core::build_sqrtdenest::sqrt_depth(&e).into(),
    ))
}
fn sqrt_biquadratic_denest(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, p, q, r, d) = (
        expr(ctx, a, 0)?,
        expr(ctx, a, 1)?,
        expr(ctx, a, 2)?,
        expr(ctx, a, 3)?,
        expr(ctx, a, 4)?,
    );
    Ok(ctx
        .detached(|| ctx.core.sqrt_biquadratic_denest(&e, &p, &q, &r, &d))?
        .map_or(Value::None, Value::Expr))
}
fn expanded(ctx: &Ctx<'_>, e: Value, hints: &[(String, Value)], flag: &str) -> Result<Value> {
    let mut hints = hints
        .iter()
        .filter(|(k, _)| k != flag)
        .cloned()
        .collect::<Vec<_>>();
    hints.push((flag.into(), Value::Bool(true)));
    let op = crate::find("expand").expect("shared expand");
    let bound = crate::bind(op, vec![e], hints)?;
    (op.kernel)(ctx, &bound)
}
fn fraction_expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    expanded(ctx, a.value(0), &a.varkw, "frac")
}
fn part_expand(ctx: &Ctx<'_>, a: &Args, numerator: bool) -> Result<Value> {
    let exact = a
        .varkw
        .iter()
        .find(|(k, _)| k == "exact")
        .map_or(Ok(false), |(_, v)| ctx.truthy(v))?;
    let op = crate::find("fraction").expect("shared fraction");
    let bound = crate::bind(
        op,
        vec![a.value(0), Value::Bool(exact)],
        Vec::<(String, Value)>::new(),
    )?;
    let Value::Tuple(mut pair) = (op.kernel)(ctx, &bound)? else {
        unreachable!("fraction pair")
    };
    let d = pair.pop().unwrap();
    let n = pair.pop().unwrap();
    let (n, d) = if numerator {
        (expanded(ctx, n, &a.varkw, "numer")?, d)
    } else {
        (n, expanded(ctx, d, &a.varkw, "denom")?)
    };
    Ok(Value::Expr(
        ctx.core
            .div(&ctx.sympify_expr(&n)?, &ctx.sympify_expr(&d)?)?,
    ))
}
fn numer_expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    part_expand(ctx, a, true)
}
fn denom_expand(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    part_expand(ctx, a, false)
}

pub static SUB_PRE: Op = Op::function(
    "sub_pre",
    "sympy.simplify.cse_opts.sub_pre",
    &[pos("e", Ty::Any)],
    Ty::Any,
    sub_pre,
)
.fast(crate::Fast::Exprs(sub_pre_entry));

pub static SUB_POST: Op = Op::function(
    "sub_post",
    "sympy.simplify.cse_opts.sub_post",
    &[pos("e", Ty::Any)],
    Ty::Any,
    sub_post,
);

pub static NUMER_EXPAND: Op = Op::function(
    "numer_expand",
    "sympy.simplify.radsimp.numer_expand",
    &[pos("expr", Ty::Any), varkw("hints")],
    Ty::Any,
    numer_expand,
);

pub static DENOM_EXPAND: Op = Op::function(
    "denom_expand",
    "sympy.simplify.radsimp.denom_expand",
    &[pos("expr", Ty::Any), varkw("hints")],
    Ty::Any,
    denom_expand,
);

pub static FRACTION_EXPAND: Op = Op::function(
    "fraction_expand",
    "sympy.simplify.radsimp.fraction_expand",
    &[pos("expr", Ty::Any), varkw("hints")],
    Ty::Any,
    fraction_expand,
);

pub static SQRT_DEPTH: Op = Op::function(
    "sqrt_depth",
    "sympy.simplify.sqrtdenest.sqrt_depth",
    &[pos("p", Ty::Any)],
    Ty::Any,
    sqrt_depth,
);

pub static SQRT_BIQUADRATIC_DENEST: Op = Op::function(
    "sqrt_biquadratic_denest",
    "sympy.simplify.sqrtdenest.sqrt_biquadratic_denest",
    &[
        pos("expr", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("r", Ty::Any),
        pos("d2", Ty::Any),
    ],
    Ty::Any,
    sqrt_biquadratic_denest,
);

fn combine_pair(ctx: &Ctx<'_>, a: &Args, product: bool) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    let method = a.value(2);
    let method = if ctx.host.eq(&method, &Value::int(0))? {
        0
    } else if ctx.host.eq(&method, &Value::int(1))? {
        1
    } else {
        2
    };
    // These helpers don't coerce equal-typed inputs before accessing
    // .limits/.function. Preserve AttributeError on ordinary scalars.
    let l = ctx.sympify_expr(&left)?;
    let r = ctx.sympify_expr(&right)?;
    let expected = if product {
        bela_core::Compound::Product
    } else {
        bela_core::Compound::Sum
    };
    let class = |v: &Value| -> Result<Value> {
        Ok(match v {
            Value::Expr(e) => Value::Class(bela_printing::mro::mro(e)[0].into()),
            v if v.builtin_type_name().is_some() => {
                Value::Class(v.builtin_type_name().unwrap().into())
            }
            v => return ctx.host.class_of(v),
        })
    };
    let same_type = match (class(&left)?, class(&right)?) {
        (Value::Class(l), Value::Class(r)) => l == r,
        (l, r) => ctx.host.eq(&l, &r)?,
    };
    if method < 2
        && same_type
        && !matches!(l.node(), bela_core::Node::Compound(k, _) if *k == expected)
        && (product || !matches!(l.node(), bela_core::Node::Mul(_)))
    {
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '{}'",
            ctx.host.type_name(&left),
            if method == 0 { "limits" } else { "function" },
        ))
        .into());
    }
    Ok(Value::Expr(if product {
        ctx.core.product_mul(&l, &r, method)?
    } else {
        ctx.core.sum_add(&l, &r, method)?
    }))
}
macro_rules! combine_op {
    ($id:ident, $name:literal, $product:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.simplify.simplify.", $name),
            &[
                pos("self", Ty::Any),
                pos("other", Ty::Any),
                crate::op::opt("method", Ty::Any, crate::op::Lit::Int(0)),
            ],
            Ty::Any,
            |ctx, a| combine_pair(ctx, a, $product),
        );
    };
}
combine_op!(SUM_ADD, "sum_add", false);
combine_op!(PRODUCT_MUL, "product_mul", true);

pub static HYPEREXPAND_SPECIAL: Op = Op::function(
    "hyperexpand_special",
    "sympy.simplify.hyperexpand.hyperexpand_special",
    &[pos("ap", Ty::Any), pos("bq", Ty::Any), pos("z", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let params = |v: &Value| -> Result<Vec<bela_core::Expr>> {
            let values = match ctx.items(v)? {
                Some(crate::Items::Sequence(xs) | crate::Items::Set(xs)) => xs,
                Some(crate::Items::Mapping(xs)) => xs.into_iter().map(|(k, _)| k).collect(),
                None => ctx.host.iter_items(v, false)?.ok_or_else(|| {
                    bela_core::Error::Type(format!(
                        "object of type '{}' has no len()",
                        ctx.host.type_name(v),
                    ))
                })?,
            };
            values.iter().map(|x| ctx.sympify_expr(x)).collect()
        };
        let ap = params(&a.value(0))?;
        let bq = params(&a.value(1))?;
        let z = ctx.sympify_expr(&a.value(2))?;
        let value = ctx.detached(|| -> bela_core::Result<_> {
            let zu = ctx.core.unpolarify(&z, false)?;
            match ctx.core.hx_special_value(&ap, &bq, &zu)? {
                Some(e) => Ok(e),
                None => ctx.core.hyper_new(&ap, &bq, &z, true),
            }
        })?;
        Ok(Value::Expr(value))
    },
);
