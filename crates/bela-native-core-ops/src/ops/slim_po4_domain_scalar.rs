//! DomainScalar construction validates in the shared owner, retaining both views.
use super::slim_po4_source_types;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub fn validate(c: &Ctx<'_>, element: &Value, domain: &Value) -> Result<()> {
    let domain = super::slim_po4_matrix_input::domain(c, domain)
        .map_err(|_| Error::Type("domain should be of type Domain".into()))?;
    if !slim_po4_source_types::of_type(c, element, &domain)? {
        let text = c.host.to_str(element).unwrap_or_else(|_| "?".into());
        return Err(Error::Type(format!(
            "element {} should be in domain {}",
            text,
            domain.name()
        ))
        .into());
    }
    Ok(())
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let element = a.value(0);
    let domain = a.value(1);
    validate(c, &element, &domain)?;
    Ok(crate::ops::polys::domain_scalar::record(element, domain))
}
pub static NEW: Op = Op::function(
    "DomainScalar",
    "sympy.polys.matrices.domainscalar.DomainScalar",
    &[pos("element", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    new,
)
.borrow_objects();
crate::register_ops!(NEW);
