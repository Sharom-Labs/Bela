//! Trig rewrite adapters retain source comparison and reconstruction ordering.
use super::{
    strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in,
    strategies_rl_distribute_r35::unpack,
};
use crate::Value;
use crate::object::{callable::closure_value, compare};
use crate::op::{BindPolicy, Op, Ty, pos};

const MODULE: &str = "sympy.integrals.manualintegrate";
pub static TRIG_REWRITER: Op = Op::function(
    "manualintegrate.trig_rewriter",
    "sympy.integrals.manualintegrate.trig_rewriter",
    &[pos("rewrite", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &RULE,
            vec![a.value(0)],
            &["rewrite"],
            "trig_rewriter_rl",
            "trig_rewriter.<locals>.trig_rewriter_rl",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("trig_rewriter"),
});

pub static RULE: Op = Op::function(
    "_ManualIntegration.trig_rewriter_rl",
    "sympy_bela._runtime.manual_trig_rewriter_rl",
    &[pos("_captures", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = a.value(0);
        let fields = unpack(c, &a.value(1), 6)?;
        // Vec drops in element order. Store the fields in CPython's
        // fast-local cleanup order, but bind arguments in source order.
        let mut fields = fields;
        let reverse = c.host.cpython_minor() >= 14;
        if reverse {
            fields.reverse();
        }
        let get = |index: usize| &fields[if reverse { 5 - index } else { index }];
        let (first, second, m, n, integrand, symbol) =
            (get(0), get(1), get(2), get(3), get(4), get(5));
        let rewrite = closure_value(c, &captures, 0, "rewrite")?;
        let rewritten = c.host.call_kw_preserving(
            &rewrite,
            vec![
                first.clone(),
                second.clone(),
                m.clone(),
                n.clone(),
                integrand.clone(),
                symbol.clone(),
            ],
            vec![],
        )?;
        drop(rewrite);
        let unequal = compare::rich_not_equal(c, &rewritten, integrand)?;
        let changed = c.truthy(&unequal)?;
        drop(unequal);
        if !changed {
            return Ok(Value::None);
        }
        // RewriteRule is resolved before evaluating integral_steps, which can
        // rebind the constructor without changing this invocation's snapshot.
        let constructor = global_in(c, MODULE, "RewriteRule", Value::None)?;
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
        c.host.call_kw_preserving(
            &constructor,
            vec![
                integrand.clone(),
                symbol.clone(),
                rewritten.clone(),
                substep,
            ],
            vec![],
        )
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { TRIG_REWRITER, RULE }
