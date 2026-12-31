//! Narrow native rational-tool signatures; evaluation stays in the engines.

use bela_assumptions_checked::native_holes as holes;
use bela_core::{Error, Expr, Func, Node};
use bela_native_report as transport;
use bela_polytools::options::PolyOpts;
use bela_polytools::partfrac::PartfracContext as _;
use bela_polytools::poly::coefficients as coeff;
use bela_polytools::poly::holes::{lost_poles, lost_poles_with_options};
use bela_polytools::prelude::*;
use bela_result_traces::report::{
    Decision, Recorder, Rewrite,
    evidence::{Claim, Evidence},
};

use super::polys::options::Options;
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs};
use crate::{Value, bind::Args, context::Ctx, error::Result};

const FACTOR_ARGS: [crate::op::Param; 3] = [
    pos("f", Ty::Basic),
    kwonly("extension", Ty::Any, Lit::None),
    kwonly("modulus", Ty::Int, Lit::None),
];

pub static FACTOR: Op = Op::function(
    "native.factor",
    "sympy_bela.Expression.factor",
    &FACTOR_ARGS,
    Ty::Basic,
    |c, a| factor(c, a, &a.expr(c, 0)?).map(Value::Expr),
);

pub static FACTOR_REPORT: Op = Op::function(
    "native.factor.report",
    "sympy_bela.Expression.factor.report",
    &[
        FACTOR_ARGS[0],
        FACTOR_ARGS[1],
        FACTOR_ARGS[2],
        kwonly("minimum_evidence", Ty::Str, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let minimum = transport::minimum(c, &a.value(3))?;
        let source = a.expr(c, 0)?;
        let size = |e: &Expr| usize::try_from(c.core.count_ops(e).max(0)).unwrap_or(usize::MAX);
        let mut recorder = Recorder::new(source.clone(), size(&source));
        let started = std::time::Instant::now();
        let result = factor(c, a, &source)?;
        let elapsed = started.elapsed();
        let modulus = a.given(2).filter(|value| !value.is_none());
        let evidence = minimum.map(|_| {
            if modulus.is_some() {
                Evidence::unsupported(
                    "factor reconstruction in the requested field",
                    "modular reconstruction checker unavailable",
                )
            } else {
                Evidence::check(Claim::FactorReconstruction, &source, &result)
            }
        });
        let size_after = size(&result);
        let decision = if result == source {
            Decision::Rejected { size_after }
        } else {
            let mut bindings = vec![("product", result.clone())];
            if let Some(modulus) = modulus {
                bindings.push(("modulus", c.sympify_expr(modulus)?));
            }
            Decision::Accepted {
                after: result.clone(),
                size_after,
                rewrites: Box::new([Rewrite {
                    rule: "factor.reconstruct",
                    position: Box::new([]),
                    bindings: bindings.into_boxed_slice(),
                    before: source.clone(),
                    after: result,
                    conditions: Box::new([]),
                }]),
                evidence: evidence.clone(),
            }
        };
        recorder.record(
            "factor",
            "factor.reconstruct",
            elapsed,
            Box::new([]),
            decision,
        );
        transport::finish(c, "factor", recorder.finish(evidence), minimum)
    },
);

fn factor(c: &Ctx<'_>, a: &Args, e: &Expr) -> Result<Expr> {
    let mut opts = Vec::new();
    if let Some(extension) = a.given(1).filter(|value| !value.is_none()) {
        if matches!(extension, Value::Bool(_)) {
            return Err(
                Error::Type("extension expects a number or a sequence of numbers".into()).into(),
            );
        }
        opts.push(("extension".to_owned(), extension.clone()));
    }
    let modulus = a.given(2).filter(|value| !value.is_none());
    if let Some(modulus) = modulus {
        // Factoring needs a field: say so rather than fail on a zero divisor.
        // Nonpositive values keep the option parser's own error.
        if let Value::Int(_) = modulus {
            let m = c.index_big(modulus, "modulus")?;
            if m > num_bigint::BigInt::from(0) && !bela_ntheory::isprime(&m) {
                return Err(Error::InvalidArgument(format!(
                    "modulus must be a prime number (factoring needs a field), got {m}"
                ))
                .into());
            }
        }
        opts.push(("modulus".to_owned(), modulus.clone()));
    }
    let domain = Options::build(c, &[], &opts)?.poly_opts();
    if opts.is_empty()
        && matches!(
            bela_result_checkers::polynomial_bounds(e, &mut None, &mut 256, 16),
            Err(bela_result_checkers::PolynomialAdmission::Budget)
        )
    {
        return Err(Error::Runtime("native polynomial budget exhausted".into()).into());
    }
    if modulus.is_some() {
        // An explicit modulus changes the coefficient field, not just the
        // spelling of a rational function over the original field. Over
        // GF(p) a numerator factor can cancel a denominator factor that
        // does not divide it over the rationals (`(x**2 + 1)/(x - 2)` is
        // `x + 2` mod 5), so the result would read as a false identity
        // with a lost pole. Only polynomials are factored mod p.
        let symbolic_denominator = c.detached_value(|| {
            let (_, denominator) = c.core.as_numer_denom(e);
            !c.core.free_symbols(&denominator).is_empty()
        })?;
        if symbolic_denominator {
            return Err(Error::InvalidArgument(
                "factor(modulus=) factors polynomials only; a rational function \
                 can cancel mod p across a pole that does not cancel over the \
                 rationals. Factor the numerator and denominator separately"
                    .into(),
            )
            .into());
        }
        return Ok(c.detached(|| c.core.factor_opts(e, &domain, false))?);
    }
    transform_expr(c, e, Some(&domain), |body| {
        c.core.factor_opts(body, &domain, false)
    })
}

pub static PARTIAL_FRACTIONS: Op = Op::function(
    "native.partial_fractions",
    "sympy_bela.Expression.partial_fractions",
    &[
        pos("expr", Ty::Basic),
        opt("variable", Ty::Basic, Lit::None),
    ],
    Ty::Basic,
    |c, a| {
        let e = a.expr(c, 0)?;
        let variable = a.opt_expr(c, 1)?;
        let symbols = c.core.free_symbols_sorted(&e);
        let has_parameters = symbols.len() > 1;
        if variable.is_none() && has_parameters {
            let symbols = symbols
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(Error::InvalidArgument(format!(
                "partial_fractions requires variable= for several free symbols: {symbols}"
            ))
            .into());
        }
        transform(c, &e, |body| {
            let result = c.core.apart(body, variable.as_ref(), false).map_err(|e| {
                if let Error::Polynomial(detail) = e {
                    let variable = variable.as_ref().or_else(|| symbols.first());
                    let in_variable = variable.map_or_else(String::new, |v| format!(" in {v}"));
                    Error::Polynomial(format!(
                        "partial_fractions requires a rational function{in_variable}: {detail}"
                    ))
                } else {
                    e
                }
            })?;
            // Over a parameter field, distinct poles can coalesce under
            // specialization. Decline rather than introducing a new pole.
            if has_parameters
                && !lost_poles(c.core, &result, body)?.is_some_and(|poles| poles.is_empty())
            {
                return Ok(body.clone());
            }
            Ok(result)
        })
    },
);

pub static COMBINE_FRACTIONS: Op = Op::function(
    "native.combine_fractions",
    "sympy_bela.Expression.combine_fractions",
    &[
        pos("e", Ty::Basic),
        opt("deep", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Basic,
    |c, a| {
        let e = a.expr(c, 0)?;
        let deep = a.truthy(c, 1)?;
        if deep {
            Ok(Value::Expr(combine_deep(c, &e)?))
        } else {
            transform(c, &e, |body| c.core.together_opts(body, false, true))
        }
    },
);

fn combine_deep(c: &Ctx<'_>, input: &Expr) -> Result<Expr> {
    bela_core::recursion::nested(|| combine_deep_inner(c, input))?
}

fn combine_deep_inner(c: &Ctx<'_>, input: &Expr) -> Result<Expr> {
    // Walk expression arguments, not binders or Piecewise conditions. Each
    // rational subexpression is checked on its own domain before rebuilding
    // its parent; a lost pole inside an argument must not become a value.
    let rebuilt = match input.node() {
        Node::Func(Func::Piecewise, _) => input.clone(),
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) | Node::Apply(..) => {
            let mut guards = Vec::new();
            let args = input
                .args()
                .iter()
                .map(|arg| {
                    let combined = combine_deep(c, arg)?;
                    if &combined != arg
                        && let Some((body, guard)) = holes::branch(&combined)
                    {
                        guards.push(guard.clone());
                        return Ok(body.clone());
                    }
                    Ok(combined)
                })
                .collect::<Result<Vec<_>>>()?;
            if args == input.args() && guards.is_empty() {
                input.clone()
            } else {
                let body = c.core.rebuild_r(input, args)?;
                // A parent evaluation (for example cos(0)) must not see a
                // newly guarded value as an unconditional constant.
                let guard = (!guards.is_empty())
                    .then(|| c.core.and_or(true, guards))
                    .transpose()?;
                holes::exclude_poles(c.core, body, vec![], guard)?
            }
        }
        _ => input.clone(),
    };
    transform_expr(c, &rebuilt, None, |body| {
        c.core.together_opts(body, false, true)
    })
}

pub static COLLECT: Op = Op::function(
    "native.collect",
    "sympy_bela.Expression.collect",
    &[pos("expr", Ty::Basic), pos("variable", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        let e = a.expr(c, 0)?;
        let variable = a.expr(c, 1)?;
        transform(c, &e, |body| {
            c.core
                .collect_opts(body, &[variable], true, Some(false), true)?
                .map_err(|_| Error::InvalidArgument("collect did not return an expression".into()))
        })
    },
);

fn transform(
    c: &Ctx<'_>,
    input: &Expr,
    f: impl FnOnce(&Expr) -> bela_core::Result<Expr> + Send,
) -> Result<Value> {
    transform_expr(c, input, None, f).map(Value::Expr)
}

fn transform_expr(
    c: &Ctx<'_>,
    input: &Expr,
    opts: Option<&PolyOpts>,
    f: impl FnOnce(&Expr) -> bela_core::Result<Expr> + Send,
) -> Result<Expr> {
    let (body, inherited) = holes::branch(input).map_or((input, None), |(body, condition)| {
        (body, Some(condition.clone()))
    });
    let (result, lost) = c.detached(|| {
        let result = f(body)?;
        let lost = lost_poles_with_options(c.core, body, &result, opts)?;
        Ok::<_, Error>((result, lost))
    })?;
    match lost {
        Some(poles) => Ok(holes::exclude_poles(c.core, result, poles, inherited)?),
        None => Ok(input.clone()),
    }
}

pub static COEFFICIENTS: Op = Op::method(
    "Expr.coefficients",
    "sympy_bela.ext.native.Expr.coefficients",
    "Expr",
    &[pos("self", Ty::Basic), varargs("symbols", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        let symbols = a.varargs_exprs(c)?;
        Ok(Value::Dict(
            coeff::coefficients(c.core, &e, &symbols)?
                .into_iter()
                .map(|(m, v)| (Value::Expr(m), Value::Expr(v)))
                .collect(),
        ))
    },
);

pub static COEFFICIENT_OF: Op = Op::method(
    "Expr.coefficient_of",
    "sympy_bela.ext.native.Expr.coefficient_of",
    "Expr",
    &[pos("self", Ty::Basic), pos("monomial", Ty::Basic)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(coeff::coefficient_of(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
        )?))
    },
);

crate::register_ops! { FACTOR, PARTIAL_FRACTIONS, COMBINE_FRACTIONS, COLLECT, COEFFICIENTS, COEFFICIENT_OF, FACTOR_REPORT }
