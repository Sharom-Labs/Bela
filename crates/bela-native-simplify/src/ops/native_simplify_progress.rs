//! Demand-driven simplification. The same owned iterator is consumed by
//! Python's next() and by the C adapter's bela_val_next.
use super::native_simplify::{SIMPLIFY_METHODS, selection};
use crate::op::{Lit, Op, Ty, kwonly, opt, posonly};
use crate::value::Value;
use bela_fullsimplify::packs::{Run, Step, Strategy};

pub static PROGRESS: Op = Op::function(
    "native.simplify.progressively",
    "sympy_bela.Expression.simplify.progressively",
    &[
        posonly("e", Ty::Expr),
        opt("method", Ty::Any, Lit::Str("all")),
        kwonly("method_exclude", Ty::Any, Lit::EmptyTuple),
        kwonly("budget", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let source = c.sympify_expr(&a.value(0))?;
        let budget = crate::ops::patterns::budget::budget(c, &a.value(3))?;
        let limit = budget.work.unwrap_or(u64::MAX);
        let deadline = budget.time.and_then(|t| std::time::Instant::now().checked_add(t));
        let kinds = selection(
            c,
            "simplify.progressively",
            &a.value(1),
            &a.value(2),
            SIMPLIFY_METHODS,
        )?;
        let mut run = Run::new(source, kinds, Strategy::Search)?;
        let mut finished = false;
        Ok(Value::iter(move || {
            while !finished {
                match run.step(limit, deadline) {
                    Ok(Step::Smaller) => return Ok(Some(Value::Expr(run.expression().clone()))),
                    Ok(Step::NoChange) => {}
                    Ok(Step::Stopped) => finished = true,
                    Err(e) => {
                        finished = true;
                        return Err(e.into());
                    }
                }
            }
            Ok(None)
        }))
    },
)
.positional_overflow_hint("e.simplify.progressively([{names}])");
crate::register_ops! { PROGRESS }
