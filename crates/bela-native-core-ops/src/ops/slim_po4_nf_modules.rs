//! Transient numerical module decoding and publication through public fields.
//! No engine module is retained behind an ordinary module object.
use crate::object::attr;
use crate::{Ctx, NativeError, Result, Value};
use num_rational::BigRational;
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::numberfields::{NFError, modules::Module};

pub fn error(c: &Ctx<'_>, error: NFError) -> NativeError {
    let (module, class, message) = match error {
        NFError::Closure(m) => ("sympy.polys.numberfields.exceptions", "ClosureFailure", m),
        NFError::Structure(m) => ("sympy.polys.numberfields.exceptions", "StructureError", m),
        NFError::MissingUnity(m) => (
            "sympy.polys.numberfields.exceptions",
            "MissingUnityError",
            m,
        ),
        NFError::Unification(m) => ("sympy.polys.polyerrors", "UnificationFailed", m),
        NFError::Value(m) => return Error::InvalidArgument(m).into(),
        NFError::NotImplemented(m) => ("builtins", "NotImplementedError", m),
        NFError::Rank(m) => ("sympy.polys.matrices.exceptions", "DMRankError", m),
        NFError::Matrix(e) => return crate::ops::polys::domainmatrix::dm_err(e),
        NFError::Poly(e) => return crate::ops::polys::domains::perr(e),
    };
    NativeError::raised(c, module, class, vec![Value::str(&message)])
}
pub fn read(c: &Ctx<'_>, value: &Value) -> Result<Arc<Module>> {
    let class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.modules",
        "PowerBasis",
        Value::ClassIdentity(crate::ops::polys::nf_power_basis9::CLASS.identity()),
    )?;
    if c.host.instance_of(value, &class)? {
        return Ok(Module::power_basis(
            super::slim_po4_algnum::poly_coeffs(c, &attr::get(c, value, "T")?)?
                .into_iter()
                .map(|q| q.to_integer())
                .collect(),
        ));
    }
    let parent = read(c, &attr::get(c, value, "parent")?)?;
    let matrix =
        super::slim_po4_matrix_input::domain_matrix(c, &attr::get(c, value, "matrix")?)?.to_dense();
    let denom = super::slim_po4_source_types::integer(c, &attr::get(c, value, "denom")?, "")?;
    Ok(Module::submodule(&parent, matrix, denom, None))
}
pub fn wrap_sub(c: &Ctx<'_>, module: Arc<Module>, parent: &Value) -> Result<Value> {
    let matrix = super::slim_po4_source_types::publish(
        c,
        Value::DomainMatrix(Arc::new(bela_polys::matrices::Rep::Dense(
            module.matrix().clone(),
        ))),
    )?;
    let mut keywords = vec![(
        "denom".to_string(),
        Value::Int(module.denom().clone().into()),
    )];
    let table = module.mult_tab.lock().unwrap().clone();
    if let Some(table) = table {
        let entries = table
            .into_iter()
            .enumerate()
            .map(|(u, row)| {
                (
                    Value::int_u64(u as u64),
                    Value::Dict(
                        row.into_iter()
                            .enumerate()
                            .map(|(offset, col)| {
                                (
                                    Value::int_u64((u + offset) as u64),
                                    Value::List(
                                        col.into_iter().map(|n| Value::Int(n.into())).collect(),
                                    ),
                                )
                            })
                            .collect(),
                    ),
                )
            })
            .collect();
        keywords.push(("mult_tab".into(), Value::Dict(entries)));
    }
    let class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.modules",
        "Submodule",
        Value::ClassIdentity(crate::ops::polys::nf_submodule9::CLASS.identity()),
    )?;
    super::slim_po4_source_types::construct(c, &class, vec![parent.clone(), matrix], keywords)
}
pub fn wrap_power(c: &Ctx<'_>, polynomial: &Value, field: Option<&Value>) -> Result<Value> {
    let class = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.modules",
        "PowerBasis",
        Value::ClassIdentity(crate::ops::polys::nf_power_basis9::CLASS.identity()),
    )?;
    let value =
        super::slim_po4_source_types::construct(c, &class, vec![polynomial.clone()], vec![])?;
    if let Some(field) = field {
        c.host.set_attr(&value, "K", field.clone())?;
    }
    Ok(value)
}
pub fn object_of(c: &Ctx<'_>, object: &Value, module: &Arc<Module>) -> Result<Value> {
    let mut current = object.clone();
    loop {
        if let Ok(value) = read(c, &current)
            && (Arc::ptr_eq(&value, module) || Module::same(&value, module))
        {
            return Ok(current);
        }
        let parent = attr::get(c, &current, "parent")?;
        if !crate::ops::polys::nf_algint_support9::none(c, &parent) {
            current = parent;
        } else {
            return Err(NativeError::raised(
                c,
                "builtins",
                "RuntimeError",
                vec![Value::str("module not among the ancestors")],
            ));
        }
    }
}
pub fn wrap_module(c: &Ctx<'_>, module: Arc<Module>, known: &[Value]) -> Result<Value> {
    for object in known {
        if let Ok(value) = object_of(c, object, &module) {
            return Ok(value);
        }
    }
    if let Some(parent) = module.parent() {
        let parent = wrap_module(c, parent.clone(), known)?;
        wrap_sub(c, module, &parent)
    } else {
        Err(NativeError::raised(
            c,
            "builtins",
            "RuntimeError",
            vec![Value::str("an unknown power basis")],
        ))
    }
}
pub fn read_element(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<bela_polys::numberfields::modules::ModElt> {
    let module = read(c, &attr::get(c, value, "module")?)?;
    let col =
        super::slim_po4_matrix_input::domain_matrix(c, &attr::get(c, value, "col")?)?.to_dense();
    let col = bela_polys::numberfields::modules::col_ints(&col);
    let denom = super::slim_po4_source_types::integer(c, &attr::get(c, value, "denom")?, "")?;
    Ok(bela_polys::numberfields::modules::ModElt { module, col, denom })
}
pub fn wrap_element(
    c: &Ctx<'_>,
    element: bela_polys::numberfields::modules::ModElt,
    hint: &Value,
) -> Result<Value> {
    let module = object_of(c, hint, &element.module)?;
    let col = bela_polys::numberfields::modules::to_col(&element.col);
    let col = super::slim_po4_source_types::publish(
        c,
        Value::DomainMatrix(Arc::new(bela_polys::matrices::Rep::Dense(col))),
    )?;
    if !c.host.exports_containers() {
        // A retained runtime parent can have a caller-owned constructor token.
        // Publish the result as the existing native element view instead of
        // accidentally calling that token and leaking a foreign result into C.
        let spec = if matches!(
            element.module.kind,
            bela_polys::numberfields::modules::Kind::Power { .. }
        ) {
            &crate::ops::polys::nf_power_element9::CLASS
        } else {
            &crate::ops::polys::nf_module_element9::CLASS
        };
        let object = Value::Shared(crate::object::instance::new(spec, spec.identity()).object());
        crate::ops::polys::nf_module9::table_call(
            c,
            &crate::ops::polys::nf_module_element9::MODULEELEMENT_INIT,
            vec![object.clone(), module, col],
            vec![("denom".into(), Value::Int(element.denom.into()))],
        )?;
        return Ok(object);
    }
    let function = super::slim_po4_source_types::global_value(
        c,
        "sympy.polys.numberfields.modules",
        "make_mod_elt",
        Value::Builtin("make_mod_elt"),
    )?;
    super::slim_po4_source_types::construct(
        c,
        &function,
        vec![module, col],
        vec![("denom".into(), Value::Int(element.denom.into()))],
    )
}
pub fn rationals(c: &Ctx<'_>, value: &Value) -> Result<Vec<BigRational>> {
    super::slim_po4_algnum::poly_coeffs(c, value)
}
