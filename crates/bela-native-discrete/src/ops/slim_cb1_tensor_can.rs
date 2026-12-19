//! CB1 tensor-can helpers not already served by the shared table.
use crate::{Result, Value};
use crate::op::{Op, Ty, pos};
use crate::ops::combinatorics::support as s;
use super::slim_cb1_support as t;
use bela_combinatorics::tensor_can::bsgs;

pub static RIEMANN: Op = Op::function(
    "_slim_cb1_riemann_bsgs", "sympy_bela.ext._slim_cb1._slim_cb1_riemann_bsgs", &[], Ty::Any,
    |c, _| {
        let (base, gens) = bsgs::riemann_bsgs();
        Ok(Value::Tuple(vec![s::ints(&base), s::perms(c, &gens)?]))
    },
);
pub static IS_MINIMAL: Op = Op::function(
    "_is_minimal_bsgs", "sympy.combinatorics.tensor_can._is_minimal_bsgs",
    &[pos("base", Ty::Any), pos("gens", Ty::Any)], Ty::Any,
    |c, a| {
        // The old Python wrapper materialized BOTH sequences before decoding.
        let base = s::items(c, &a.value(0))?;
        let gens = s::items(c, &a.value(1))?;
        let base = base.iter().map(|v| t::usize_(c, v)).collect::<Result<Vec<_>>>()?;
        let gens = gens.iter().map(|v| s::af(c, v)).collect::<Result<Vec<_>>>()?;
        Ok(Value::Bool(bsgs::is_minimal_bsgs(&base, &gens)))
    },
);
crate::register_ops! { RIEMANN, IS_MINIMAL, }
