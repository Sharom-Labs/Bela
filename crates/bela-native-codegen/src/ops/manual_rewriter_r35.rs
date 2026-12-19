//! Manual rewrites preserve eager tracing and repeated original-iterable calls.
use super::{
    manual_uncurry_r35::apply, strategies_core_rules_r35::local_in,
    strategies_core_switch_r35::global_in, strategies_rl_distribute_r35::pair,
};
use crate::Value;
use crate::object::{attr, callable::closure_value, compare};
use crate::op::{BindPolicy, Op, Ty, pos};

const MODULE: &str = "sympy.integrals.manualintegrate";
pub static REWRITER: Op = Op::function(
    "manualintegrate.rewriter",
    "sympy.integrals.manualintegrate.rewriter",
    &[pos("condition", Ty::Any), pos("rewrite", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0), a.value(1)],
            &["condition", "rewrite"],
            "_rewriter",
            "rewriter.<locals>._rewriter",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("rewriter"),
});

pub static RULE: Op = Op::function(
    "_ManualIntegration.rewriter_rl",
    "sympy_bela._runtime.manual_rewriter_rl",
    &[pos("_captures", Ty::Any), pos("integral", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let integral = a.value(1);
        let [integrand, symbol]: [Value; 2] = pair(c, &integral)?.try_into().expect("two fields");
        let debug = global_in(c, MODULE, "debug", Value::Builtin("debug"))?;
        let format = attr::get(
            c,
            &Value::str("Integral: {} is rewritten with {} on symbol: {}"),
            "format",
        )?;
        let rewrite = closure_value(c, &captures, 1, "rewrite")?;
        let message = c.host.call_kw_preserving(
            &format,
            vec![integrand.clone(), rewrite, symbol.clone()],
            vec![],
        )?;
        drop(format);
        c.host.call_kw_preserving(&debug, vec![message], vec![])?;
        drop(debug);
        let condition = closure_value(c, &captures, 0, "condition")?;
        let result = apply(c, &condition, &integral)?;
        drop(condition);
        let accepted = c.truthy(&result)?;
        drop(result);
        if !accepted {
            return Ok(Value::None);
        }
        let rewrite = closure_value(c, &captures, 1, "rewrite")?;
        let rewritten = apply(c, &rewrite, &integral)?;
        drop(rewrite);
        let unequal = compare::rich_not_equal(c, &rewritten, &integrand)?;
        let changed = c.truthy(&unequal)?;
        drop(unequal);
        if !changed {
            return Ok(Value::None);
        }
        let steps = global_in(
            c,
            MODULE,
            "integral_steps",
            Value::Builtin("integral_steps"),
        )?;
        let substep =
            c.host
                .call_kw_preserving(&steps, vec![rewritten.clone(), symbol.clone()], vec![])?;
        drop(steps);
        let isinstance = global_in(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
        let dont_know = global_in(c, MODULE, "DontKnowRule", Value::None)?;
        let unknown =
            c.host
                .call_kw_preserving(&isinstance, vec![substep.clone(), dont_know], vec![])?;
        drop(isinstance);
        let unknown_truth = c.truthy(&unknown)?;
        drop(unknown);
        if unknown_truth || !c.truthy(&substep)? {
            return Ok(Value::None);
        }
        let constructor = global_in(c, MODULE, "RewriteRule", Value::None)?;
        c.host.call_kw_preserving(
            &constructor,
            vec![
                integrand.clone(),
                symbol.clone(),
                rewritten.clone(),
                substep.clone(),
            ],
            vec![],
        )
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { REWRITER, RULE }
