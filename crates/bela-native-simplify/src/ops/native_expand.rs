//! Shared native expansion entry point.
use super::native_simplify::{EXPAND_METHODS, public_method, selection};
use crate::op::{Lit, Op, Param, Ty, kwonly, opt, posonly};
use crate::value::Value;
use bela_simplify::native_expand;

use bela_native_report as transport;
use bela_result_traces::report::{Decision, Rewrite, Step};

const PARAMETERS: &[Param] = &[
    posonly("e", Ty::Expr),
    opt("method", Ty::Any, Lit::Str("products")),
    kwonly("method_exclude", Ty::Any, Lit::EmptyTuple),
];

pub static EXPAND: Op = Op::function(
    "native.expand",
    "sympy_bela.Expression.expand",
    PARAMETERS,
    Ty::Expr,
    |c, a| {
        let expr = c.sympify_expr(&a.value(0))?;
        let choices = selection(c, "expand", &a.value(1), &a.value(2), EXPAND_METHODS)?;
        let project = choices.iter().any(|(kind, _)| kind.is_none());
        let scalar: Vec<_> = choices
            .into_iter()
            .filter_map(|(kind, method)| Some((kind?, method)))
            .collect();
        Ok(Value::Expr(c.detached(|| {
            let expr = if project {
                bela_vector_core::expand_components(&expr.context(), &expr)?
            } else {
                expr
            };
            if scalar.is_empty() {
                Ok(expr)
            } else {
                native_expand::expand(&expr, &scalar)
            }
        })?))
    },
)
.positional_overflow_hint("e.expand([{names}])");
pub static EXPAND_REPORT: Op = Op::function(
    "native.expand.report",
    "sympy_bela.Expression.expand.report",
    PARAMETERS,
    Ty::Any,
    |c, a| {
        let source = c.sympify_expr(&a.value(0))?;
        let choices = selection(c, "expand", &a.value(1), &a.value(2), EXPAND_METHODS)?;
        let project = choices.iter().any(|(kind, _)| kind.is_none());
        let methods: Vec<_> = choices
            .into_iter()
            .filter_map(|(kind, method)| {
                Some((kind?, method, public_method(EXPAND_METHODS, kind, method)))
            })
            .collect();
        let report = c.detached(|| {
            let started = std::time::Instant::now();
            let projected = if project {
                bela_vector_core::expand_components(&source.context(), &source)?
            } else {
                source.clone()
            };
            let investment = started.elapsed();
            let mut report = native_expand::expand_report(&projected, &methods)?;
            if project {
                let size = |e: &bela_core::Expr| {
                    usize::try_from(e.context().count_ops(e).max(0)).unwrap_or(usize::MAX)
                };
                let size_after = size(&projected);
                let decision = if source == projected {
                    Decision::Rejected { size_after }
                } else {
                    Decision::Accepted {
                        after: projected.clone(),
                        size_after,
                        evidence: None,
                        rewrites: Box::new([Rewrite {
                            rule: "expand.components",
                            position: Box::new([]),
                            bindings: Box::new([]),
                            before: source.clone(),
                            after: projected,
                            conditions: Box::new([]),
                        }]),
                    }
                };
                let step = Step {
                    method: "components",
                    rule: "expand.components",
                    size_before: size(&source),
                    before: source,
                    elapsed: investment,
                    conditions: Box::new([]),
                    decision,
                };
                let mut steps = Vec::with_capacity(report.steps.len() + 1);
                steps.push(step);
                steps.extend(report.steps);
                report.steps = steps.into_boxed_slice();
            }
            report.elapsed = started.elapsed();
            Ok::<_, bela_core::Error>(report)
        })?;
        Ok(transport::value(report))
    },
)
.positional_overflow_hint("e.expand.report([{names}])");
crate::register_ops! { EXPAND, EXPAND_REPORT }
