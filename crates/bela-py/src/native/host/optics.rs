//! Medium class and property metadata; no default optical mathematics.
use super::{PyHost, py_err};
use crate::native::convert::to_value;
use pyo3::prelude::*;
use std::sync::Arc;
use bela_native::{NativeError, Value, runtime_object::RuntimeObject};

pub(super) fn medium_metadata(
    host: &PyHost<'_>,
    value: &Value,
) -> Result<Option<Arc<RuntimeObject>>, NativeError> {
    if let Value::RuntimeObject(o) = value {
        return Ok(matches!(
            o.class.as_str(),
            "sympy.physics.optics.medium.MediumN" | "sympy.physics.optics.medium.MediumPP"
        )
        .then(|| o.clone()));
    }
    // Plain scalar nodes cannot be Medium instances. Avoid importing the
    // optics class hierarchy for every integer/symbol parameter.
    match value {
        Value::Expr(e)
            if !matches!(
                e.node(),
                bela_core::Node::Compound(_, _) | bela_core::Node::Opaque(_, _)
            ) =>
        {
            return Ok(None);
        }
        Value::Int(_)
        | Value::Float(_)
        | Value::Bool(_)
        | Value::Str(_)
        | Value::None
        | Value::List(_)
        | Value::Tuple(_)
        | Value::Shared(_) => return Ok(None),
        value if bela_native::matrix_owner::get(value).is_some() => return Ok(None),
        _ => (),
    }
    let obj = host.obj(value)?;
    if let Ok(expr) = obj.cast::<crate::PyExpr>()
        && !matches!(
            expr.borrow().inner.node(),
            bela_core::Node::Compound(_, _) | bela_core::Node::Opaque(_, _)
        )
    {
        return Ok(None);
    }
    if obj.is_instance_of::<pyo3::types::PyInt>() || obj.is_instance_of::<pyo3::types::PyFloat>() {
        return Ok(None);
    }
    static MODULE: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();
    let module = MODULE
        .get_or_try_init(host.py, || {
            host.py
                .import("sympy_bela.physics.optics.medium")
                .map(Bound::unbind)
        })
        .map_err(py_err)?
        .bind(host.py);
    let base = module.getattr("Medium").map_err(py_err)?;
    if !obj.is_instance(&base).map_err(py_err)? {
        return Ok(None);
    }
    let pp = module.getattr("MediumPP").map_err(py_err)?;
    let is_pp = obj.is_instance(&pp).map_err(py_err)?;
    let concrete = module
        .getattr(if is_pp { "MediumPP" } else { "MediumN" })
        .map_err(py_err)?;
    let cls = obj.get_type();
    let mut fields = vec![(
        "c".into(),
        to_value(&module.getattr("c").map_err(py_err)?).map_err(py_err)?,
    )];
    let changed = |name: &str, default: &Bound<'_, PyAny>| -> Result<bool, NativeError> {
        Ok(!cls
            .getattr(name)
            .map_err(py_err)?
            .is(default.getattr(name).map_err(py_err)?))
    };
    if changed("refractive_index", &base)? {
        fields.push((
            "refractive_index".into(),
            to_value(&obj.getattr("refractive_index").map_err(py_err)?).map_err(py_err)?,
        ));
    } else if changed("speed", &base)? {
        fields.push((
            "speed".into(),
            to_value(&obj.getattr("speed").map_err(py_err)?).map_err(py_err)?,
        ));
    } else if is_pp && !changed("n", &concrete)? {
        // These default properties select stored fields; replacements are
        // genuine user descriptors. Neither computes a default refractive index.
        for name in ["permittivity", "permeability"] {
            fields.push((
                name.into(),
                to_value(&obj.getattr(name).map_err(py_err)?).map_err(py_err)?,
            ));
        }
    } else {
        // MediumN.n selects args[1]. MediumPP.n has mathematics, so do not
        // read it above. The concrete class is retained for metadata identity.
        fields.push((
            "n".into(),
            to_value(&obj.getattr("n").map_err(py_err)?).map_err(py_err)?,
        ));
    }
    Ok(Some(Arc::new(RuntimeObject {
        class: format!(
            "sympy.physics.optics.medium.{}",
            if is_pp { "MediumPP" } else { "MediumN" }
        ),
        fields,
        text: None,
        original: Some(crate::native::free_groups::raw(obj)),
    })))
}
