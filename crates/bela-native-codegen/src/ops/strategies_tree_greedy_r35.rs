//! Greedy trees compose the live source factories without prewalking the tree.
use super::strategies_core_switch_r35::global_in;
use crate::Value;
use crate::op::{BindPolicy, Lit, Op, Ty, opt, pos, varkw};

const MODULE: &str = "sympy.strategies.tree";
pub static GREEDY: Op = Op::function(
    "strategies.greedy",
    "sympy.strategies.tree.greedy",
    &[
        pos("tree", Ty::Any),
        opt("objective", Ty::Any, Lit::Captured(MODULE, "identity")),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let partial = global_in(c, MODULE, "partial", Value::None)?;
        let minimize = global_in(c, MODULE, "minimize", Value::Builtin("strategies.minimize"))?;
        let optimize = c.host.call_kw_preserving(
            &partial,
            vec![minimize],
            vec![("objective".into(), a.value(1))],
        )?;
        let treeapply = global_in(c, MODULE, "treeapply", Value::Builtin("treeapply"))?;
        // BUILD_MAP evaluates both key/value pairs before hashing either key.
        let list = global_in(c, MODULE, "list", Value::Class("builtins.list".into()))?;
        let tuple = global_in(c, MODULE, "tuple", Value::Class("builtins.tuple".into()))?;
        let chain = global_in(c, MODULE, "chain", Value::Builtin("strategies.chain"))?;
        let join = Value::Dict(vec![(list, optimize), (tuple, chain)]);
        c.host
            .call_kw_preserving(&treeapply, vec![a.value(0), join], a.varkw.clone())
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("greedy"),
});
crate::register_ops! { GREEDY }
