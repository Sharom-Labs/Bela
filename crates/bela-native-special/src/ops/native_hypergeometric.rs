//! Native `hypergeometric(z, upper=[...], lower=[...])`, SymPy's
//! `hyper(ap, bq, z)` with the main variable first and the parameter lists
//! keyword-only (native API design, "Functions sweep").
use bela_core::{Error, Expr, Func};

use crate::op::{Ty, kwonly_required, pos};
use crate::{Args, Ctx, Op, Result, Value};

/// Parameter `i`: a list or tuple of expressions.
fn parameters(c: &Ctx<'_>, a: &Args, i: usize) -> Result<Vec<Expr>> {
    let name = a.op.params[i].name;
    match a.value(i) {
        Value::List(items) | Value::Tuple(items) => items.iter().map(|v| c.convert(v)).collect(),
        other => Err(Error::Type(format!(
            "hypergeometric(): {name} must be a list of parameters (use [] for none), got {}",
            c.host.type_name(&other)
        ))
        .into()),
    }
}

pub static HYPERGEOMETRIC: Op = Op::function(
    "native.hypergeometric",
    "sympy_bela.ext.native.hypergeometric",
    &[
        pos("z", Ty::Basic),
        kwonly_required("upper", Ty::Any),
        kwonly_required("lower", Ty::Any),
    ],
    Ty::Basic,
    |c, a| {
        let z = a.expr(c, 0)?;
        let (upper, lower) = (parameters(c, a, 1)?, parameters(c, a, 2)?);
        Ok(Value::Expr(c.core.hyper_new(&upper, &lower, &z, true)?))
    },
)
.native_construction()
.missing_argument_hint(
    "pass both parameter lists by keyword: hypergeometric(z, upper=[a1, ...], lower=[b1, ...]), \
     using [] for an empty list",
)
.positional_overflow_hint(
    "hypergeometric(z, upper=[...], lower=[...]); the parameter lists are keyword-only",
)
.source_documentation(Some(
    "The generalized hypergeometric function pFq(upper; lower; z), the sum over n of \
     prod (a)_n / prod (b)_n * z**n / n!, with upper the a's and lower the b's.",
));

fn pair(value: Value, name: &str) -> Result<[Value; 2]> {
    if let Value::List(items) | Value::Tuple(items) = value {
        if let [left, right] = items.as_slice() {
            return Ok([left.clone(), right.clone()]);
        }
    }
    Err(Error::Type(format!("{name} must be a pair")).into())
}

fn split_parameters(c: &Ctx<'_>, value: Value, name: &str) -> Result<[Vec<Expr>; 2]> {
    let [first, rest] = pair(value, name)?;
    let list = |value: Value| -> Result<Vec<Expr>> {
        match value {
            Value::List(items) | Value::Tuple(items) => {
                items.iter().map(|v| c.convert(v)).collect()
            }
            _ => Err(Error::Type(format!("{name} must be a pair of parameter lists")).into()),
        }
    };
    Ok([list(first)?, list(rest)?])
}

pub static MEIJER_G: Op = Op::function(
    "native.meijer_g",
    "sympy_bela.ext.native.meijer_g",
    &[
        pos("z", Ty::Basic),
        kwonly_required("upper", Ty::Any),
        kwonly_required("lower", Ty::Any),
    ],
    Ty::Basic,
    |c, a| {
        let [an, ap] = split_parameters(c, a.value(1), "upper")?;
        let [bm, bq] = split_parameters(c, a.value(2), "lower")?;
        Ok(Value::Expr(c.core.meijerg_new(
            &an,
            &ap,
            &bm,
            &bq,
            &a.expr(c, 0)?,
            true,
        )?))
    },
)
.native_construction()
.missing_argument_hint("pass upper=(a_first, a_rest) and lower=(b_first, b_rest) by keyword")
.positional_overflow_hint("pass the two pairs of parameter lists by keyword: upper= and lower=")
.source_documentation(Some(
    "Meijer G at z. Each of upper and lower is a pair of lists giving the parameter split.",
));

pub static APPELL_F1: Op = Op::function(
    "native.appell_f1",
    "sympy_bela.ext.native.appell_f1",
    &[
        pos("x", Ty::Basic),
        pos("y", Ty::Basic),
        kwonly_required("upper", Ty::Basic),
        kwonly_required("upper_per_variable", Ty::Any),
        kwonly_required("lower", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        let [b1, b2] = pair(a.value(3), "upper_per_variable")?;
        Ok(Value::Expr(c.core.func(Func::Appellf1, &[
            a.expr(c, 2)?, c.convert(&b1)?, c.convert(&b2)?, a.expr(c, 4)?, a.expr(c, 0)?, a.expr(c, 1)?,
        ])?))
    },
)
.native_construction()
.missing_argument_hint("pass upper=a, upper_per_variable=(b1, b2), and lower=c by keyword")
.positional_overflow_hint("only x and y are positional; pass upper, upper_per_variable and lower by keyword")
.source_documentation(Some("The Appell hypergeometric function F1(a; b1, b2; c; x, y). The pair upper_per_variable gives b1 for x and b2 for y."));

crate::register_ops! { HYPERGEOMETRIC, MEIJER_G, APPELL_F1 }
