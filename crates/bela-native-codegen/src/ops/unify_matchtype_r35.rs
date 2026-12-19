//! Match-type predicates retain Python's live cells and operand-valued logic.
use super::{strategies_core_rules_r35::local_in, strategies_core_switch_r35::global_in};
use crate::Value;
use crate::object::{attr, callable::closure_value};
use crate::op::{BindPolicy, Op, Ty, pos};

const MODULE: &str = "sympy.unify.usympy";
pub static MK_MATCHTYPE: Op = Op::function(
    "unify.mk_matchtype",
    "sympy.unify.usympy.mk_matchtype",
    &[pos("typ", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(local_in(
            MODULE,
            &MATCHTYPE,
            vec![a.value(0)],
            &["typ"],
            "matchtype",
            "mk_matchtype.<locals>.matchtype",
        ))
    },
)
.borrow_objects()
.bind_policy(BindPolicy {
    diagnostic_name: Some("mk_matchtype"),
});

pub static MATCHTYPE: Op = Op::function(
    "_Unify.matchtype",
    "sympy_bela._runtime.unify_matchtype",
    &[pos("_captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let isinstance = global_in(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
        let typ = closure_value(c, &a.value(0), 0, "typ")?;
        let first = c
            .host
            .call_kw_preserving(&isinstance, vec![a.value(1), typ], vec![])?;
        drop(isinstance);
        if c.truthy(&first)? {
            return Ok(first);
        }
        drop(first);
        let isinstance = global_in(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
        let compound = global_in(c, MODULE, "Compound", Value::None)?;
        let second = c
            .host
            .call_kw_preserving(&isinstance, vec![a.value(1), compound], vec![])?;
        drop(isinstance);
        if !c.truthy(&second)? {
            return Ok(second);
        }
        drop(second);
        // Resolve issubclass before the op getter; reread typ after the getter.
        let issubclass = global_in(c, MODULE, "issubclass", Value::Builtin("issubclass"))?;
        let op = attr::get(c, &a.value(1), "op")?;
        let typ = closure_value(c, &a.value(0), 0, "typ")?;
        c.host
            .call_kw_preserving(&issubclass, vec![op, typ], vec![])
    },
)
.borrow_objects()
.cell_captures();
crate::register_ops! { MK_MATCHTYPE, MATCHTYPE }
