//! Host polynomial domains, elements, rings and algebraic objects.

use super::{PyHost, py_err};
use crate::native as adapter;
use crate::native::convert::foreign;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use bela_native::{NativeError, Value};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(super) fn poly_domain(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
    let Some(o) = foreign(host.py, v) else {
        return Ok(None);
    };
    // A domain object of the native class: read directly.
    if let Ok(d) = o.cast::<crate::polys::domains::Domain>() {
        return Ok(Some(d.get().dom.clone()));
    }
    let o = if crate::polys::polyoptions::is_domain(&o).map_err(py_err)? {
        o
    } else if o
        .hasattr(pyo3::intern!(host.py, "to_domain"))
        .map_err(py_err)?
    {
        o.call_method0(pyo3::intern!(host.py, "to_domain"))
            .map_err(py_err)?
    } else {
        return Ok(None);
    };
    crate::polys::conv::dom_of(&o).map(Some).map_err(py_err)
}

pub(super) fn domain_element(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<(bela_polys::domain::Dom, bela_polys::domain::Coef)>, NativeError> {
    use crate::polys::domains::convert as dc;
    if let Some(element) = bela_native::ops::polys::element_state::read(v)? {
        return Ok(Some(element));
    }
    let Some(o) = foreign(host.py, v) else {
        return Ok(None);
    };
    if let Some(d) = dc::element_parent(&o) {
        return dc::from_py(&o, &d).map(|c| Some((d, c))).map_err(py_err);
    }
    // An mpmath `mpf`/`mpc`: an element of `RR`/`CC`.
    for d in [
        bela_polys::domain::Dom::RR(53),
        bela_polys::domain::Dom::CC(53),
    ] {
        if dc::of_type(&o, &d) {
            return dc::from_py(&o, &d).map(|c| Some((d, c))).map_err(py_err);
        }
    }
    Ok(None)
}

pub(super) fn domain_element_in(
    host: &PyHost<'_>,
    v: &Value,
    k: &bela_polys::domain::Dom,
) -> Result<Option<bela_polys::domain::Coef>, NativeError> {
    let Some(o) = foreign(host.py, v) else {
        return Ok(None);
    };
    if !crate::polys::domains::convert::of_type(&o, k) {
        return Ok(None);
    }
    crate::polys::domains::convert::from_py(&o, k)
        .map(Some)
        .map_err(py_err)
}

pub(super) fn poly_ring(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<(std::sync::Arc<bela_polys::rings::PolyRing>, bool)>, NativeError> {
    if let Value::Shared(object) = v {
        return bela_native::ops::polys::parents::core(object);
    }
    let Some(o) = foreign(host.py, v) else {
        return Ok(None);
    };
    if let Ok(r) = o.cast::<crate::polys::rings::PyPolyRing>() {
        return Ok(Some((r.get().ring.clone(), false)));
    }
    if let Ok(f) = o.cast::<crate::polys::fields::PyFracField>() {
        return Ok(Some((f.get().ring.clone(), true)));
    }
    Ok(None)
}

pub(super) fn domain_object(
    host: &PyHost<'_>,
    value: &Value,
) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
    Ok(foreign(host.py, value).and_then(|o| crate::polys::domains::dom_of(&o).ok()))
}

pub(super) fn agca_element(
    host: &PyHost<'_>,
    value: &Value,
) -> Result<Option<std::sync::Arc<bela_native::ModuleElementValue>>, NativeError> {
    let Some(object) = foreign(host.py, value) else {
        return Ok(None);
    };
    crate::polys::agca::vectors::snapshot(&object).map_err(super::py_err)
}

pub(super) fn agca_module(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<std::sync::Arc<bela_polys::agca::Module>>, NativeError> {
    Ok(foreign(host.py, v).and_then(|o| {
        o.cast::<crate::polys::agca::modules::PyModuleBase>()
            .ok()
            .map(|m| m.get().m.clone())
    }))
}

pub(super) fn native_attributes(host: &PyHost<'_>, value: &Value, names: &[&str]) -> bool {
    if let Some(module) = bela_native_polys::models::transport::agca_module(&(value)) {
        let class = crate::polys::agca::modules::module_type(host.py, module);
        if !crate::polys::agca::default_getattro(&class, false) {
            return false;
        }
        return names.iter().all(|name| {
            *name == "gens"
                && crate::polys::agca::default_member(host.py, &class, name, "module_gens")
        });
    }
    {
        let Ok(object) = host.obj(value) else {
            return false;
        };
        if object
            .cast_exact::<crate::polys::rings::PyPolyElement>()
            .is_ok()
            || object
                .cast_exact::<crate::polys::fields::PyFracElement>()
                .is_ok()
        {
            let class = object.get_type();
            if !class.getattr("__getattribute__").is_ok_and(|method| {
                method.get_type().as_ptr()
                    == std::ptr::addr_of_mut!(pyo3::ffi::PyWrapperDescr_Type).cast()
            }) {
                return false;
            }
            let native_descriptor = |name: &str| -> bool {
                let Ok(member) = class.getattr(name) else {
                    return false;
                };
                let kind = member.get_type().as_ptr();
                (kind == std::ptr::addr_of_mut!(pyo3::ffi::PyGetSetDescr_Type).cast()
                    || kind == std::ptr::addr_of_mut!(pyo3::ffi::PyMethodDescr_Type).cast()
                    || kind == std::ptr::addr_of_mut!(pyo3::ffi::PyWrapperDescr_Type).cast())
                    && member
                        .getattr("__objclass__")
                        .is_ok_and(|owner| owner.is(&class))
            };
            return names.iter().all(|name| native_descriptor(name));
        }
    }
    false
}

pub(super) fn agca_ideal(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<std::sync::Arc<bela_native::IdealValue>>, NativeError> {
    let object = host.obj(v)?;
    let cls = host
        .py
        .import("sympy_bela.polys.agca.ideals")
        .and_then(|m| m.getattr("ModuleImplementedIdeal"))
        .map_err(py_err)?;
    if !object.is_instance(&cls).map_err(py_err)? {
        return Ok(None);
    }
    crate::polys::agca::ideals::PyIdeal::snapshot(&object)
        .map(Some)
        .map_err(py_err)
}

pub(super) fn dense_fraction(
    host: &PyHost<'_>,
    value: &Value,
) -> Result<
    Option<(
        bela_polys::densebasic::Dmp,
        bela_polys::densebasic::Dmp,
        bela_polys::domain::Dom,
    )>,
    NativeError,
> {
    let Some(o) = foreign(host.py, value) else {
        return Ok(None);
    };
    crate::polys::polyclasses::dmf::parts(&o)
        .map(|v| v.map(|(n, d, _, k)| (n, d, k)))
        .map_err(py_err)
}

pub(super) fn default_fraction_printer(
    host: &PyHost<'_>,
    printer: &Value,
    value: &Value,
) -> Result<bool, NativeError> {
    crate::printing::default_fraction_printer(host.py, &host.obj(printer)?, value).map_err(py_err)
}

pub(super) fn matrix_rep_metadata(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<(usize, usize, bool)>, NativeError> {
    if let Some(m) = bela_native_polys::models::transport::matrix_rep(&(v)) {
        let (r, c) = m.shape();
        return Ok(Some((r, c, m.is_dense())));
    }
    let o = host.obj(v)?;
    let dense = o
        .is_instance(
            crate::polys::matrices::rep::ddm_class(host.py)
                .map_err(py_err)?
                .as_any(),
        )
        .map_err(py_err)?
        || crate::polys::matrices::rep::is_dfm(&o).map_err(py_err)?;
    if !dense
        && !o
            .is_instance(
                crate::polys::matrices::rep::sdm_class(host.py)
                    .map_err(py_err)?
                    .as_any(),
            )
            .map_err(py_err)?
    {
        return Ok(None);
    }
    let (r, c) = crate::polys::matrices::rep::mat_shape(&o).map_err(py_err)?;
    Ok(Some((r, c, dense)))
}

pub(super) fn matrix_rep_entry(
    host: &PyHost<'_>,
    v: &Value,
    i: usize,
    j: usize,
) -> Result<Option<Value>, NativeError> {
    if let Some(_) = bela_native_polys::models::transport::matrix_rep(&(v)) {
        return bela_native::Host::matrix_rep_entry(&bela_native::NativeHost, v, i, j);
    }
    let o = host.obj(v)?;
    let value = if let Ok(d) = o.cast::<PyList>() {
        d.get_item(i).and_then(|r| r.get_item(j)).map_err(py_err)?
    } else {
        let d = o.cast::<PyDict>().map_err(|e| py_err(e.into()))?;
        match d.get_item(i).map_err(py_err)? {
            Some(row) => match row.get_item(j) {
                Ok(value) => value,
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyKeyError>(host.py) => o
                    .getattr("domain")
                    .and_then(|k| k.getattr("zero"))
                    .map_err(py_err)?,
                Err(e) => return Err(py_err(e)),
            },
            None => o
                .getattr("domain")
                .and_then(|k| k.getattr("zero"))
                .map_err(py_err)?,
        }
    };
    Ok(Some(adapter::free_groups::raw(value)))
}

pub(super) fn matrix_rep(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<std::sync::Arc<bela_polys::matrices::Rep>>, NativeError> {
    if let Some(m) = bela_native_polys::models::transport::matrix_rep(&(v)) {
        return Ok(Some(m.clone()));
    }
    let o = host.obj(v)?;
    if !o
        .is_instance(
            crate::polys::matrices::rep::ddm_class(host.py)
                .map_err(py_err)?
                .as_any(),
        )
        .map_err(py_err)?
        && !o
            .is_instance(
                crate::polys::matrices::rep::sdm_class(host.py)
                    .map_err(py_err)?
                    .as_any(),
            )
            .map_err(py_err)?
        && !crate::polys::matrices::rep::is_dfm(&o).map_err(py_err)?
    {
        return Ok(None);
    }
    crate::polys::matrices::rep::read_rep(&o)
        .map(|m| Some(std::sync::Arc::new(m)))
        .map_err(py_err)
}

pub(super) fn domain_matrix(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<bela_polys::matrices::Rep>, NativeError> {
    let Some(o) = foreign(host.py, v) else {
        return Ok(None);
    };
    let cls = crate::polys::matrices::rep::dm_class(host.py).map_err(py_err)?;
    if !o.is_instance(cls.as_any()).map_err(py_err)? {
        return Ok(None);
    }
    crate::polys::matrices::rep::read_dm(&o)
        .map(Some)
        .map_err(py_err)
}

pub(super) fn root_interval(
    host: &PyHost<'_>,
    i: bela_polys_roots::RootInterval,
) -> Result<Value, NativeError> {
    let o = crate::polys::dense::roots::interval_object(host.py, i).map_err(py_err)?;
    Ok(Value::Foreign(std::sync::Arc::new(
        adapter::convert::PyObj(o.unbind()),
    )))
}

pub(super) fn groebner_basis(
    host: &PyHost<'_>,
    v: &Value,
) -> Result<Option<std::sync::Arc<bela_native::GroebnerValue>>, NativeError> {
    let o = match v {
        Value::Expr(e) => {
            use pyo3::IntoPyObjectExt;
            crate::Out(e.clone())
                .into_bound_py_any(host.py)
                .map_err(py_err)?
        }
        v => match foreign(host.py, v) {
            Some(o) => o,
            None => return Ok(None),
        },
    };
    crate::polys::groebner::groebner_of_py(&o).map_err(py_err)
}

pub(super) fn algebraic_field_over(
    host: &PyHost<'_>,
    k: &bela_polys::domain::Dom,
    exts: &[Value],
    alias: &Value,
) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
    let objs = exts
        .iter()
        .map(|e| host.obj(e))
        .collect::<Result<Vec<_>, _>>()?;
    let alias = if alias.is_none() {
        None
    } else {
        Some(host.obj(alias)?)
    };
    crate::polys::algebraic_field(k, &objs, alias.as_ref())
        .map(Some)
        .map_err(py_err)
}

pub(super) fn algebraic_field(
    host: &PyHost<'_>,
    exts: &[Value],
) -> Result<Option<bela_polys::domain::Dom>, NativeError> {
    let objs = exts
        .iter()
        .map(|e| host.obj(e))
        .collect::<Result<Vec<_>, _>>()?;
    crate::polys::algebraic_field(&bela_polys::domain::Dom::QQ, &objs, None)
        .map(Some)
        .map_err(py_err)
}
