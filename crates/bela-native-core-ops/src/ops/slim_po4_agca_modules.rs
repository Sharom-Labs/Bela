//! Numerical AGCA module helpers shared by both frontend adapters.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, ModuleElementKind, ModuleElementValue, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    agca::{Module, Vector, module::SubKind},
    domain::Dom,
};
fn module(c: &Ctx<'_>, value: &Value) -> Result<Arc<Module>> {
    crate::ops::polys::agca::module_of(c, value)?
        .ok_or_else(|| Error::Type("expected a module".into()).into())
}
fn vector(domain: &Dom, vector: Vector, tuple: bool) -> Value {
    let values = vector
        .into_iter()
        .map(|v| Value::element(domain, v))
        .collect();
    if tuple {
        Value::Tuple(values)
    } else {
        Value::List(values)
    }
}
fn element(source: &Value, module: &Arc<Module>, data: Vector) -> Value {
    Value::AgcaElement(Arc::new(ModuleElementValue {
        module: module.clone(),
        source: source.clone(),
        data,
        kind: if module.is_quotient_like() {
            ModuleElementKind::Quotient
        } else {
            ModuleElementKind::Free
        },
    }))
}
fn syzygies(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let module = module(c, &a.value(0))?;
    let result = module
        .syzygies()
        .map_err(crate::ops::polys::domains::perr)?;
    Ok(Value::List(
        result
            .into_iter()
            .map(|v| vector(&module.ring, v, true))
            .collect(),
    ))
}
fn groebner(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let extended = super::slim_po4_source_types::boolean(c, &a.value(1), "extended")?;
    let source = a.value(0);
    let module = module(c, &source)?;
    if !matches!(
        module.sub().map(|s| &s.kind),
        Some(SubKind::PolyRing { .. })
    ) {
        return Err(Error::Type("not a SubModulePolyRing".into()).into());
    }
    if !extended {
        let result = module
            .groebner_vec()
            .map_err(crate::ops::polys::domains::perr)?;
        return Ok(Value::List(
            result
                .into_iter()
                .map(|v| element(&source, &module, v))
                .collect(),
        ));
    }
    let (basis, relations) = module
        .groebner_vec_extended()
        .map_err(crate::ops::polys::domains::perr)?;
    // Publish the basis before relation coefficients, as the source codecs did.
    let basis = super::slim_po4_source_types::publish(
        c,
        Value::List(
            basis
                .into_iter()
                .map(|v| element(&source, &module, v))
                .collect(),
        ),
    )?;
    let relations = Value::List(
        relations
            .into_iter()
            .map(|v| vector(&module.ring, v, false))
            .collect(),
    );
    Ok(Value::Tuple(vec![basis, relations]))
}
pub static SYZYGIES: Op = Op::method(
    "Module._syzygies",
    "sympy.polys.agca.modules.SubModulePolyRing._syzygies",
    "Module",
    &[pos("self", Ty::Any)],
    Ty::Any,
    syzygies,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::SYZYGIES);
pub static GROEBNER: Op = Op::method(
    "Module._groebner_vec",
    "sympy.polys.agca.modules.SubModulePolyRing._groebner_vec",
    "Module",
    &[
        pos("self", Ty::Any),
        opt("extended", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    groebner,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::GROEBNER);
crate::register_ops!(SYZYGIES, GROEBNER);
