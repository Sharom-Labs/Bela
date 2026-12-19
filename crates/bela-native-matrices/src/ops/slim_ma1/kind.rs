//! Matrix element-kind selection over existing portable CO1 kind objects.
use crate::object::{attr, set};
use crate::op::pos;
use crate::{Ctx, Op, Result, Ty, Value};
use bela_core::kind::Kind;

fn singleton(c: &Ctx<'_>, name: &str, kind: Kind) -> Result<Value> {
    c.host
        .module_value("sympy.kind", name, crate::ops::slim_co1_kind::value(kind)?)
}
fn element_kind(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let items = super::protocol::items(c, value)?;
    let mut rational = true;
    for value in &items {
        let exact = c
            .host
            .operand_expression(c.core, value)?
            .is_some_and(|e| e.as_number().is_some_and(bela_core::Number::is_exact));
        if !exact {
            rational = false;
            break;
        }
    }
    if rational {
        return singleton(c, "NumberKind", Kind::Number);
    }
    let kinds = set::new(c, set::Flavor::Set)?;
    for value in &items {
        if !c.host.eq(value, &Value::int(0))? {
            set::add(c, &kinds, attr::get(c, value, "kind")?)?;
        }
    }
    if set::len(c, &kinds)? == 1 {
        return set::pop(c, &kinds);
    }
    singleton(c, "UndefinedKind", Kind::Undefined)
}
pub static ELEMENT_KIND: Op = Op::function(
    "_slim_ma1_element_kind",
    "sympy_bela._runtime._mat_element_kind",
    &[pos("items", Ty::Any)],
    Ty::Any,
    |c, a| element_kind(c, &a.value(0)),
)
.borrow_objects();
crate::register_ops! { ELEMENT_KIND }
