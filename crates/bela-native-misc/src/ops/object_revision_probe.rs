//! Optional mapping revision transport probe; metadata, never state authority.
use crate::op::{Ty, pos};
use crate::{Op, Value};

pub static REVISION: Op = Op::function(
    "_obj_mapping_revision",
    "sympy_bela._runtime.obj_mapping_revision",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(match c.host.mapping_revision(&a.value(0))? {
            Some((identity, revision)) => {
                Value::Tuple(vec![Value::int_u64(identity), Value::int_u64(revision)])
            }
            None => Value::None,
        })
    },
)
.borrow_objects();
pub static ITEMS_REVISION: Op = Op::function(
    "_obj_mapping_items_revision",
    "sympy_bela._runtime.obj_mapping_items_revision",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(match c.host.mapping_items_revision(&a.value(0))? {
            Some((identity, revision)) => {
                Value::Tuple(vec![Value::int_u64(identity), Value::int_u64(revision)])
            }
            None => Value::None,
        })
    },
)
.borrow_objects();
crate::register_ops! { REVISION, ITEMS_REVISION }
