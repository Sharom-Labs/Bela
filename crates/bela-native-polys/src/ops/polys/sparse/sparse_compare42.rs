//! General source comparisons for sparse polynomial owners.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
pub use super::sparse_element_general14::{
    POLYELEMENT_CMP, POLYELEMENT_DUNDER_GE, POLYELEMENT_DUNDER_GT, POLYELEMENT_DUNDER_LE,
    POLYELEMENT_DUNDER_LT,
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
crate::register_ops! {
    POLYELEMENT_CMP, POLYELEMENT_DUNDER_LT, POLYELEMENT_DUNDER_LE,
    POLYELEMENT_DUNDER_GT, POLYELEMENT_DUNDER_GE,
}

pub fn relation(
    c: &crate::Ctx<'_>,
    a: &crate::Args,
    module: &'static str,
    name: &'static str,
    op: &'static crate::Op,
) -> crate::Result<crate::Value> {
    use crate::{
        Value,
        object::{attr, base, callable},
    };
    let this = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let method = attr::get(c, &this, "_cmp")?;
    let native = callable::function(callable::Function {
        op,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name,
        qualname: name,
        module: "operator",
    });
    let function = base::global_value(c, module, name, native)?;
    base::construct(c, &method, vec![a.value(1), function], vec![])
}
