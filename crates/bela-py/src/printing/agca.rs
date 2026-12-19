//! Descriptor and picture-conversion adapters for the shared AGCA printers.
use super::native::shared_method;
use super::pretty::objects::Method as PrettyMethod;
use pyo3::prelude::*;
use bela_native::{Ctx, Value};
use bela_printing::pretty::Pict;
type Method = fn(&Bound<'_, PyAny>, &Bound<'_, PyAny>) -> PyResult<String>;
macro_rules! text_adapter {
    ($mode:literal, $name:literal) => {
        |p, e| shared_method("slim_pr3_agca_method", $mode, $name, p, e)
    };
}

fn picture_codec(_: &Ctx<'_>, p: &Value, x: &Value) -> bela_native::Result<Pict> {
    crate::host_attach(|py| {
        let result = (|| {
            let p = crate::native::convert::to_py(py, p.clone(), None)?;
            let x = crate::native::convert::to_py(py, x.clone(), None)?;
            super::pretty::objects::print(&p, &x)
        })();
        result.map_err(|e| bela_native::NativeError::Core(crate::foreign_errors::foreign(e)))
    })
}
fn pretty(name: &str, p: &Bound<'_, PyAny>, m: &Bound<'_, PyAny>) -> PyResult<Pict> {
    let host = crate::native::PyHost::new(p.py());
    let c = Ctx::new(crate::ctx(), &host);
    let codec = Value::Foreign(std::sync::Arc::new(
        bela_native::ops::slim_pr3_agca::PictureCodec(picture_codec),
    ));
    bela_native::ops::slim_pr3_agca::pretty(
        &c,
        name,
        &crate::native::convert::retained_value(p),
        &crate::native::convert::retained_value(m),
        &codec,
    )
    .map_err(|e| crate::native::error(p.py(), e))
}
macro_rules! pretty_adapter {
    ($name:literal) => {
        |p, m, _| pretty($name, p, m)
    };
}
pub(crate) fn pretty_method(name: &str) -> Option<PrettyMethod> {
    Some(match name {
        "FreeModuleElement" => pretty_adapter!("FreeModuleElement"),
        "SubModule" => pretty_adapter!("SubModule"),
        "FreeModule" => pretty_adapter!("FreeModule"),
        "ModuleImplementedIdeal" => pretty_adapter!("ModuleImplementedIdeal"),
        "QuotientRing" => pretty_adapter!("QuotientRing"),
        "QuotientRingElement" => pretty_adapter!("QuotientRingElement"),
        "QuotientModuleElement" => pretty_adapter!("QuotientModuleElement"),
        "QuotientModule" => pretty_adapter!("QuotientModule"),
        "MatrixHomomorphism" => pretty_adapter!("MatrixHomomorphism"),
        _ => return None,
    })
}
pub(crate) fn latex_method(name: &str) -> Option<Method> {
    Some(match name {
        "PolynomialRingBase" => text_adapter!("latex", "PolynomialRingBase"),
        "FreeModule" => text_adapter!("latex", "FreeModule"),
        "FreeModuleElement" => text_adapter!("latex", "FreeModuleElement"),
        "SubModule" => text_adapter!("latex", "SubModule"),
        "SubQuotientModule" => text_adapter!("latex", "SubQuotientModule"),
        "ModuleImplementedIdeal" => text_adapter!("latex", "ModuleImplementedIdeal"),
        "QuotientRing" => text_adapter!("latex", "QuotientRing"),
        "QuotientRingElement" => text_adapter!("latex", "QuotientRingElement"),
        "QuotientModuleElement" => text_adapter!("latex", "QuotientModuleElement"),
        "QuotientModule" => text_adapter!("latex", "QuotientModule"),
        "MatrixHomomorphism" => text_adapter!("latex", "MatrixHomomorphism"),
        _ => return None,
    })
}
pub(crate) fn repr_method(name: &str) -> Option<Method> {
    Some(match name {
        "PolynomialRingBase" => text_adapter!("repr", "PolynomialRingBase"),
        "MonogenicFiniteExtension" => text_adapter!("repr", "MonogenicFiniteExtension"),
        "ExtensionElement" => text_adapter!("repr", "ExtensionElement"),
        _ => return None,
    })
}
