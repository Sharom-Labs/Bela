//! Opt-in native wrappers; ordinary producer descriptors are untouched.
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_result_checkers::{
    InitialCondition, Point, PointPredicate, Verdict, check_dsolve, check_factor, check_integrate,
    check_simplify, check_solve,
};

fn record(fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Dict(
        fields
            .into_iter()
            .map(|(k, v)| (Value::str(k), v))
            .collect(),
    )
}

fn point(p: Point) -> Value {
    record([
        (
            "substitutions",
            Value::List(
                p.substitutions
                    .into_iter()
                    .map(|(k, v)| Value::Tuple(vec![Value::Expr(k), Value::Expr(v)]))
                    .collect(),
            ),
        ),
        (
            "bounds",
            p.bounds.map_or(Value::None, |pairs| {
                Value::Tuple(
                    pairs
                        .into_iter()
                        .map(|pair| Value::Tuple(pair.into_iter().map(Value::Expr).collect()))
                        .collect(),
                )
            }),
        ),
        ("left", Value::Expr(p.left)),
        ("right", Value::Expr(p.right)),
        (
            "bits",
            p.bits.map_or(Value::None, |b| Value::int(i64::from(b))),
        ),
    ])
}

fn verdict(v: Verdict) -> Value {
    let s = Value::str;
    match v {
        Verdict::ProvenByExactCheck { method } => {
            record([("kind", s("proven-by-exact-check")), ("method", s(method))])
        }
        Verdict::CertifiedAtPoints {
            seed,
            predicate,
            points,
        } => record([
            ("kind", s("certified-at-points")),
            ("seed", Value::int_u64(seed)),
            (
                "predicate",
                s(match predicate {
                    PointPredicate::ExactEquality => "exact-equality",
                    PointPredicate::TightEnclosureOverlap => "tight-enclosure-overlap",
                    PointPredicate::SolutionResidualAndConditions => {
                        "solution-residual-and-conditions"
                    }
                }),
            ),
            (
                "points",
                Value::List(points.into_iter().map(point).collect()),
            ),
        ]),
        Verdict::Refuted {
            obligation,
            counterexample,
        } => record([
            ("kind", s("refuted")),
            ("obligation", s(obligation)),
            ("counterexample", point(counterexample)),
        ]),
        Verdict::Complete { method, .. } | Verdict::AnalyticRemainder { method, .. } => {
            record([("kind", s("proven-by-exact-check")), ("method", s(method))])
        }
        Verdict::Unknown { reason } => record([("kind", s("unknown")), ("reason", s(reason))]),
    }
}

fn produce(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    let bound = crate::bind::bind::<&str>(op, args, vec![])?;
    op.run(c, &bound)
}

pub static FACTOR: Op = Op::function(
    "ext.verified.factor",
    "sympy_bela.ext.verified.factor",
    &[pos("f", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let f = c.sympify_expr(&a.value(0))?;
        let result = produce(c, &super::polys::FACTOR, vec![Value::Expr(f.clone())])?;
        let check = match &result {
            Value::Expr(candidate) => check_factor(&f, candidate),
            _ => Verdict::Unknown {
                reason: "unsupported factor result carrier",
            },
        };
        Ok(record([("result", result), ("verdict", verdict(check))]))
    },
);

pub static INTEGRATE: Op = Op::function(
    "ext.verified.integrate",
    "sympy_bela.ext.verified.integrate",
    &[pos("f", Ty::Expr), pos("x", Ty::Expr)],
    Ty::Any,
    |c, a| {
        let f = c.sympify_expr(&a.value(0))?;
        let x = c.sympify_expr(&a.value(1))?;
        if !matches!(x.node(), bela_core::Node::Symbol(_)) {
            return Err(bela_core::Error::InvalidArgument(
                "verified integration requires one symbol".into(),
            )
            .into());
        }
        let result = produce(
            c,
            &super::concrete_integral::INTEGRATE,
            vec![Value::Expr(f.clone()), Value::Expr(x.clone())],
        )?;
        let check = match &result {
            Value::Expr(candidate) => check_integrate(&f, &x, candidate),
            _ => Verdict::Unknown {
                reason: "unsupported integration result carrier",
            },
        };
        Ok(record([("result", result), ("verdict", verdict(check))]))
    },
);

/// Check a supplied primitive without asking the ordinary producer to run.
pub static CHECK_ANTIDERIVATIVE: Op = Op::function(
    "ext.verified.check_antiderivative",
    "sympy_bela.ext.verified.check_antiderivative",
    &[
        pos("f", Ty::Expr),
        pos("x", Ty::Expr),
        pos("candidate", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        let f = c.sympify_expr(&a.value(0))?;
        let x = c.sympify_expr(&a.value(1))?;
        let candidate = c.sympify_expr(&a.value(2))?;
        Ok(verdict(check_integrate(&f, &x, &candidate)))
    },
);

macro_rules! compare_op {
    ($name:ident, $key:literal, $check:ident) => {
        pub static $name: Op = Op::function(
            concat!("ext.verified.", $key),
            concat!("sympy_bela.ext.verified.", $key),
            &[pos("input", Ty::Expr), pos("candidate", Ty::Expr)],
            Ty::Any,
            |c, a| {
                Ok(verdict($check(
                    &c.sympify_expr(&a.value(0))?,
                    &c.sympify_expr(&a.value(1))?,
                )))
            },
        );
    };
}
compare_op!(CHECK_FACTOR, "check_factor", check_factor);
compare_op!(CHECK_SIMPLIFY, "check_simplify", check_simplify);

pub static CHECK_SOLUTION: Op = Op::function(
    "ext.verified.check_solution",
    "sympy_bela.ext.verified.check_solution",
    &[
        pos("residual", Ty::Expr),
        pos("x", Ty::Expr),
        pos("candidate", Ty::Expr),
    ],
    Ty::Any,
    |c, a| {
        Ok(verdict(check_solve(
            &c.sympify_expr(&a.value(0))?,
            &c.sympify_expr(&a.value(1))?,
            &c.sympify_expr(&a.value(2))?,
            &[],
            None,
        )))
    },
);

fn values(v: Value) -> Result<Vec<Value>> {
    match v {
        Value::List(items) | Value::Tuple(items) => Ok(items),
        _ => Err(bela_core::Error::InvalidArgument("expected a list or tuple".into()).into()),
    }
}

pub static CHECK_ODE: Op = Op::function(
    "ext.verified.check_ode",
    "sympy_bela.ext.verified.check_ode",
    &[
        pos("residual", Ty::Expr),
        pos("x", Ty::Expr),
        pos("jet", Ty::Any),
        pos("candidate", Ty::Expr),
        pos("initial", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let jet = values(a.value(2))?
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        let mut owned = Vec::new();
        for item in values(a.value(4))? {
            let Ok([order, at, value]) = <[Value; 3]>::try_from(values(item)?) else {
                return Err(bela_core::Error::InvalidArgument(
                    "expected (order, point, value)".into(),
                )
                .into());
            };
            let order = c
                .sympify_expr(&order)?
                .as_number()
                .and_then(|n| n.to_big_rational())
                .filter(|q| q.is_integer())
                .and_then(|q| usize::try_from(q.to_integer()).ok());
            let Some(order) = order else {
                return Err(bela_core::Error::InvalidArgument(
                    "expected nonnegative derivative order".into(),
                )
                .into());
            };
            owned.push((order, c.sympify_expr(&at)?, c.sympify_expr(&value)?));
        }
        let initial = owned
            .iter()
            .map(|(order, at, value)| InitialCondition {
                order: *order,
                at,
                value,
            })
            .collect::<Vec<_>>();
        Ok(verdict(check_dsolve(
            &c.sympify_expr(&a.value(0))?,
            &c.sympify_expr(&a.value(1))?,
            &jet,
            &c.sympify_expr(&a.value(3))?,
            &initial,
        )))
    },
);

crate::register_ops! {FACTOR, INTEGRATE, CHECK_ANTIDERIVATIVE, CHECK_FACTOR, CHECK_SIMPLIFY, CHECK_SOLUTION, CHECK_ODE}
