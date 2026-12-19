//! Publication of polynomial-matrix results through the ordinary object model.
//! Mathematical storage is transient; the public row/slot objects remain authoritative.
use crate::object::{attr, iter};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polys::matrices::DMat;

fn domain(c: &Ctx<'_>, dom: &Dom, like: &Value) -> Value {
    if let Ok(hint) = attr::get(c, like, "domain")
        && let Ok(actual) = super::slim_po4_matrix_input::domain(c, &hint)
        && actual == *dom
    {
        return hint;
    }
    Value::Domain(dom.clone())
}

/// Language publication is storage/slot marshalling only. Numerical work and
/// the C object model remain in this owner; existing Python codecs retain the
/// exact registered-class and domain-hint contracts without per-field adoption.
pub static DENSE_VIEW: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.dense_view",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub static DOMAIN_VIEW: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.domain_matrix_view",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
fn publish(
    c: &Ctx<'_>,
    spec: &'static crate::payload::CapabilitySpec,
    matrix: &DMat,
    like: &Value,
) -> Result<Option<Value>> {
    match c.host.capability(
        c.core,
        like,
        crate::payload::CapabilityRequest {
            spec,
            arguments: &[Value::MatrixRep(std::sync::Arc::new(
                bela_polys::matrices::Rep::Dense(matrix.clone()),
            ))],
        },
    )? {
        crate::payload::Attempt::Handled(value) => Ok(Some(value)),
        _ => Ok(None),
    }
}
pub fn dense(c: &Ctx<'_>, matrix: &DMat, like: &Value) -> Result<Value> {
    if let Some(view) = publish(c, &DENSE_VIEW, matrix, like)? {
        return Ok(view);
    }
    let rows = Value::List(
        matrix
            .a
            .iter()
            .map(|row| {
                Value::List(
                    row.iter()
                        .map(|value| Value::element(&matrix.dom, value.clone()))
                        .collect(),
                )
            })
            .collect(),
    );
    // Publish coefficients before reading the source's domain hint, as the
    // former PyList row codec did. Native-only calls retain native lists.
    let list_class = super::slim_po4_source_types::view_class(c, "list")?;
    let rows = super::slim_po4_source_types::construct(c, &list_class, vec![rows], vec![])?;
    let domain = domain(c, &matrix.dom, like);
    let cls = super::slim_po4_source_types::view_class(c, "DDM")?;
    let object = if c.host.exports_containers() {
        attr::call(c, &cls, "__new__", vec![cls.clone()])?
    } else {
        let spec = &crate::ops::polys::ddm_object10::CLASS;
        Value::Shared(crate::object::instance::new(spec, spec.identity()).object())
    };
    if !super::slim_po4_source_types::builtin(c, &object, "list")? {
        return Err(super::slim_po4_source_types::cast_error(c, &object, "list"));
    }
    let append = if c.host.exports_containers() {
        Some(attr::get(c, &list_class, "append")?)
    } else {
        None
    };
    let iterator = iter::of(c, &rows)?;
    while let Some(row) = c.host.next_object(&iterator)? {
        if let Some(append) = &append {
            super::slim_po4_source_types::construct(c, append, vec![object.clone(), row], vec![])?;
        } else {
            attr::call(c, &object, "append", vec![row])?;
        }
    }
    slots(c, &object, matrix.rows, matrix.cols, domain)?;
    Ok(object)
}

fn slots(c: &Ctx<'_>, object: &Value, rows: usize, cols: usize, domain: Value) -> Result<()> {
    attr::set(
        c,
        object,
        "shape",
        Value::Tuple(vec![
            Value::int_u64(rows as u64),
            Value::int_u64(cols as u64),
        ]),
    )?;
    attr::set(c, object, "rows", Value::int_u64(rows as u64))?;
    attr::set(c, object, "cols", Value::int_u64(cols as u64))?;
    attr::set(c, object, "domain", domain)
}

pub fn domain_matrix(c: &Ctx<'_>, matrix: &DMat, like: &Value) -> Result<Value> {
    if let Some(view) = publish(c, &DOMAIN_VIEW, matrix, like)? {
        return Ok(view);
    }
    let rep = dense(c, matrix, like)?;
    let cls = super::slim_po4_source_types::view_class(c, "DomainMatrix")?;
    let object = if c.host.exports_containers() {
        let object_class = super::slim_po4_source_types::view_class(c, "object")?;
        let new = attr::get(c, &object_class, "__new__")?;
        super::slim_po4_source_types::construct(c, &new, vec![cls], vec![])?
    } else {
        let spec = &crate::ops::polys_dm_apply75::CLASS;
        Value::Shared(crate::object::instance::new(spec, spec.identity()).object())
    };
    attr::set(c, &object, "rep", rep.clone())?;
    attr::set(c, &object, "shape", attr::get(c, &rep, "shape")?)?;
    attr::set(c, &object, "domain", attr::get(c, &rep, "domain")?)?;
    Ok(object)
}
