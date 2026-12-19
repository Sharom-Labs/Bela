//! Domain subscription delegates to the live polynomial-ring constructor.
//! Scaffolded with just new-op --class sympy.polys.domains.domain.Domain.
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static DOMAIN_DUNDER_GETITEM: Op = Op::method(
    "Domain.__getitem__",
    "sympy.polys.domains.domain.Domain.__getitem__",
    "Domain",
    &[pos("self", Ty::Any), pos("symbols", Ty::Any)],
    Ty::Any,
    subscription,
)
.borrow_objects();
pub fn subscription(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let symbols = a.value(1);
    if attr::has(c, &symbols, "__iter__")? {
        attr::call_lazy(c, &a.value(0), "poly_ring", || iter::items(c, &symbols))
    } else {
        attr::call(c, &a.value(0), "poly_ring", vec![symbols])
    }
}
crate::register_ops! { DOMAIN_DUNDER_GETITEM, }
