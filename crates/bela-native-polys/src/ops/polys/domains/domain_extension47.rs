//! Source finite-extension conversion delegation over general attributes.
//! Scaffolded with `just new-op --class sympy.polys.domains.domain.Domain`.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static DOMAIN_FROM_MONOGENICFINITEEXTENSION: Op = Op::method(
    "Domain.from_MonogenicFiniteExtension",
    "sympy.polys.domains.domain.Domain.from_MonogenicFiniteExtension",
    "Domain",
    &[pos("K1", Ty::Any), pos("a", Ty::Any), pos("K0", Ty::Any)],
    Ty::Any,
    convert,
)
.borrow_objects();
pub fn convert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = attr::get(c, &a.value(0), "convert_from")?;
    let representation = attr::get(c, &a.value(1), "rep")?;
    let ring = attr::get(c, &a.value(2), "ring")?;
    base::construct(c, &method, vec![representation, ring], vec![])
}
crate::register_ops! { DOMAIN_FROM_MONOGENICFINITEEXTENSION, }

// A mathematical leaf's ordinary metadata uses the same source carrier on
// both adapters: FiniteExtension.ring is an old polynomial ring, not PolyRing.
pub static EXTENSION_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "MonogenicFiniteExtension",
    attrs: &[("ring", |_, value| {
        let __n16_source_29 = value;
        let Some(bela_polys::domain::Dom::FinExt(extension)) =
            crate::models::transport::domain(&__n16_source_29)
        else {
            return Err(bela_core::Error::Type("expected a finite extension".into()).into());
        };
        bela_polys::agca::old_poly_ring(
            extension.dom.clone(),
            vec![extension.symbol.clone()],
            bela_polys::agca::ring::default_order(),
        )
        .map(Value::Domain)
        .map_err(super::dense::perr)
    })],
};
crate::register_value_attrs! { EXTENSION_FIELDS, }
