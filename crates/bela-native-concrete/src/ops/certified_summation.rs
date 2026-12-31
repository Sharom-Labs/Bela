//! Shared Python/C descriptors for opt-in certified summation.
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_concrete::certified_summation::{
    Failure, Ratio, Telescoper, check_gosper, check_zeilberger, gosper, zeilberger,
};
use bela_core::{Error, Expr};

const GOSPER: &str = "exact rational antidifference identity";
const ZEILBERGER: &str = "exact finite telescoping identity, zero boundaries and initial values";
const LOCAL: &str = "integer k on the common factorial domain where both multipliers are finite";
const FINITE: &str = "integer n >= 0; sum over the natural finite support on integer k";

fn tuple(items: impl IntoIterator<Item = Expr>) -> Value {
    Value::Tuple(items.into_iter().map(Value::Expr).collect())
}

fn seq(c: &Ctx<'_>, v: Value, max: usize) -> Result<Vec<Expr>> {
    match v {
        Value::List(items) | Value::Tuple(items) if items.len() <= max => {
            items.iter().map(|x| c.sympify_expr(x)).collect()
        }
        _ => Err(Error::InvalidArgument("expected a bounded list or tuple".into()).into()),
    }
}

fn report(
    proof: std::result::Result<(Value, Value), Failure>,
    method: &'static str,
    condition: &'static str,
) -> Value {
    let (evidence, detail, result, certificate) = match proof {
        Ok((r, cert)) => ("proved", method, r, cert),
        Err(e) => {
            let (kind, reason) = match e {
                Failure::Domain => ("unsupported", "outside the supported factorial domain"),
                Failure::Budget => ("inconclusive", "exact algebra budget exhausted"),
                Failure::NoResult => ("inconclusive", "no solution in the bounded search"),
                Failure::Invalid(reason) => ("failed", reason),
            };
            (kind, reason, Value::None, Value::None)
        }
    };
    Value::Dict(vec![
        (Value::str("result"), result),
        (
            Value::str("conditions"),
            Value::Tuple(vec![Value::str(condition)]),
        ),
        (Value::str("evidence"), Value::str(evidence)),
        (Value::str("evidence_detail"), Value::str(detail)),
        (Value::str("certificate"), certificate),
    ])
}

pub static GOSPER_SUM: Op = Op::function(
    "ext.summation.gosper",
    "sympy_bela.ext.summation.gosper",
    &[pos("term", Ty::Expr), pos("k", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let term = c.sympify_expr(&a.value(0))?;
        let k = c.sympify_expr(&a.value(1))?;
        let proof = c.detached_value(|| gosper(c.core, &term, &k))?.map(|p| {
            let primitive = c
                .core
                .mul_(vec![term, c.core.div_(&p.numerator, &p.denominator)]);
            (Value::Expr(primitive), tuple([p.numerator, p.denominator]))
        });
        Ok(report(proof, GOSPER, LOCAL))
    },
);

pub static CHECK_GOSPER: Op = Op::function(
    "ext.summation.check_gosper",
    "sympy_bela.ext.summation.check_gosper",
    &[
        pos("term", Ty::Expr),
        pos("k", Ty::Expr),
        pos("numerator", Ty::Expr),
        pos("denominator", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        let term = c.sympify_expr(&a.value(0))?;
        let k = c.sympify_expr(&a.value(1))?;
        let p = Ratio {
            numerator: c.sympify_expr(&a.value(2))?,
            denominator: c.sympify_expr(&a.value(3))?,
        };
        let proof = c.detached_value(|| check_gosper(c.core, &term, &k, &p))?;
        Ok(report(
            proof.map(|()| (Value::None, Value::None)),
            GOSPER,
            LOCAL,
        ))
    },
);

pub static ZEILBERGER_SUM: Op = Op::function(
    "ext.summation.zeilberger",
    "sympy_bela.ext.summation.zeilberger",
    &[
        pos("term", Ty::Expr),
        pos("n", Ty::Expr),
        pos("k", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        let term = c.sympify_expr(&a.value(0))?;
        let n = c.sympify_expr(&a.value(1))?;
        let k = c.sympify_expr(&a.value(2))?;
        let proof = c.detached_value(|| zeilberger(c.core, &term, &n, &k))?.map(|p| {
            (
                Value::Tuple(vec![tuple(p.coefficients), tuple(p.initial)]),
                tuple([p.witness, p.ratio.numerator, p.ratio.denominator]),
            )
        });
        Ok(report(proof, ZEILBERGER, FINITE))
    },
);

pub static CHECK_ZEILBERGER: Op = Op::function(
    "ext.summation.check_zeilberger",
    "sympy_bela.ext.summation.check_zeilberger",
    &[
        pos("term", Ty::Expr),
        pos("n", Ty::Expr),
        pos("k", Ty::Expr),
        pos("coefficients", Ty::Any),
        pos("initial", Ty::Any),
        pos("witness", Ty::Expr),
        pos("numerator", Ty::Expr),
        pos("denominator", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        let term = c.sympify_expr(&a.value(0))?;
        let n = c.sympify_expr(&a.value(1))?;
        let k = c.sympify_expr(&a.value(2))?;
        let p = Telescoper {
            coefficients: seq(c, a.value(3), 4)?,
            initial: seq(c, a.value(4), 15)?,
            witness: c.sympify_expr(&a.value(5))?,
            ratio: Ratio {
                numerator: c.sympify_expr(&a.value(6))?,
                denominator: c.sympify_expr(&a.value(7))?,
            },
        };
        let proof = c.detached_value(|| check_zeilberger(c.core, &term, &n, &k, &p))?;
        Ok(report(
            proof.map(|()| (Value::None, Value::None)),
            ZEILBERGER,
            FINITE,
        ))
    },
);

crate::register_ops! { GOSPER_SUM, CHECK_GOSPER, ZEILBERGER_SUM, CHECK_ZEILBERGER }
