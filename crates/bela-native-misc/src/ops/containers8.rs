//! Value-API access to retained generic container protocols (not counted ops).
use crate::{
    Op, Ty, Value,
    container_protocol::{self, Projection},
    op::{Lit, opt, pos},
};
use bela_core::Error;
pub static OWN: Op = Op::function(
    "_container_own",
    "sympy_bela._runtime.container_own",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |c, a| c.host.own_container(&a.value(0)),
)
.borrow_objects();
pub static GET: Op = Op::function(
    "_container_get",
    "sympy_bela._runtime.container_get",
    &[pos("value", Ty::Any), pos("index", Ty::Any)],
    Ty::Any,
    |c, a| c.host.item_object(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_container_set",
    "sympy_bela._runtime.container_set",
    &[
        pos("value", Ty::Any),
        pos("index", Ty::Any),
        pos("item", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let mut value = a.value(0);
        c.host
            .set_item_object(c, &mut value, &a.value(1), a.value(2))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static ITER: Op = Op::function(
    "_container_iter",
    "sympy_bela._runtime.container_iter",
    &[
        pos("value", Ty::Any),
        opt("projection", Ty::Str, Lit::Str("keys")),
    ],
    Ty::Any,
    |c, a| {
        let value = c.host.own_container(&a.value(0))?;
        let value = c
            .host
            .shared_object(&value)?
            .map(Value::Shared)
            .unwrap_or(value);
        match c.host.to_str(&a.value(1))?.as_str() {
            "keys" => c.host.iterator(&value),
            "values" => container_protocol::mapping_iter(&value, Projection::Values),
            "items" => container_protocol::mapping_iter(&value, Projection::Items),
            _ => Err(Error::InvalidArgument("unknown container projection".into()).into()),
        }
    },
)
.borrow_objects();
pub static ZIP_ADD: Op = Op::function(
    "_container_zip_add",
    "sympy_bela._runtime.container_zip_add",
    &[pos("left", Ty::Any), pos("right", Ty::Any)],
    Ty::Any,
    |c, a| {
        container_protocol::zip_map(c, &a.value(0), &a.value(1), |left, right| {
            crate::raw_ops::binary(c, crate::Arith::Add, &left, &right)
        })
    },
);
