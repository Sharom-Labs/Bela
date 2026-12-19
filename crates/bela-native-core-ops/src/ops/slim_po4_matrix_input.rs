//! Read the live polynomial-matrix containers, retaining the old private
//! helpers' structural inputs and builtin-container iteration semantics.
use super::slim_po4_source_types::{builtin, cast_error};
use crate::object::attr;
use crate::{Ctx, Result, Value};
use num_traits::ToPrimitive;
use std::collections::BTreeMap;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMat, Rep, SMat};
use bela_polytools::prelude::DomainsContext;

pub fn domain(c: &Ctx<'_>, value: &Value) -> Result<Dom> {
    if let Some(domain) = bela_native_polys::models::transport::domain(&(value)) {
        return Ok(domain.clone());
    }
    c.host
        .domain_object(value)?
        .ok_or_else(|| cast_error(c, value, "Domain"))
}
pub fn dimension(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    let n = c.host.index_integer(value)?;
    n.to_big().to_usize().ok_or_else(|| {
        Error::Overflow(
            if n < 0.into() {
                "can't convert negative int to unsigned"
            } else {
                "int too big to convert"
            }
            .into(),
        )
        .into()
    })
}
fn builtin_method(
    c: &Ctx<'_>,
    kind: &'static str,
    method: &str,
    args: Vec<Value>,
) -> Result<Value> {
    if !c.host.exports_containers() {
        return match method {
            "__iter__" => crate::object::iter::of(c, &args[0]),
            "__len__" => Ok(Value::int_u64(crate::object::slot::len(c, &args[0])? as u64)),
            "__getitem__" => crate::object::slot::get_item(c, &args[0], &args[1]),
            _ => attr::call(c, &args[0], method, args[1..].to_vec()),
        };
    }
    let class = super::slim_po4_source_types::view_class(c, kind)?;
    let function = attr::get(c, &class, method)?;
    super::slim_po4_source_types::construct(c, &function, args, vec![])
}
pub fn tuple_pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    if !builtin(c, value, "tuple")? {
        return Err(cast_error(c, value, "tuple"));
    }
    if let Some(items) = c.host.exact_unpack_items(value)? {
        if items.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "expected tuple of length 2, but got tuple of length {}",
                items.len()
            ))
            .into());
        }
        return Ok([items[0].clone(), items[1].clone()]);
    }
    let n = builtin_method(c, "tuple", "__len__", vec![value.clone()])?;
    let n = c.host.index_integer(&n)?;
    if n != 2.into() {
        return Err(Error::InvalidArgument(format!(
            "expected tuple of length 2, but got tuple of length {n}"
        ))
        .into());
    }
    Ok([
        builtin_method(
            c,
            "tuple",
            "__getitem__",
            vec![value.clone(), Value::int(0)],
        )?,
        builtin_method(
            c,
            "tuple",
            "__getitem__",
            vec![value.clone(), Value::int(1)],
        )?,
    ])
}
pub fn native_shape(c: &Ctx<'_>, value: &Value) -> Result<(usize, usize)> {
    let [rows, cols] = tuple_pair(c, value)?;
    Ok((dimension(c, &rows)?, dimension(c, &cols)?))
}
/// Read-only runtime projections avoid adopting a temporary matrix/row view
/// for every field and coefficient. They contain no coercion or mathematics.
pub static FIELD: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.matrix_field",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub static DENSE_INPUT: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.dense_input",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub static SPARSE_INPUT: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.sparse_input",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub static DENSE_STORAGE: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.dense_storage",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
fn field(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    match c.host.capability(
        c.core,
        value,
        crate::payload::CapabilityRequest {
            spec: &FIELD,
            arguments: &[Value::str(name)],
        },
    )? {
        crate::payload::Attempt::Handled(value) => Ok(value),
        _ => attr::get(c, value, name),
    }
}
fn metadata(c: &Ctx<'_>, value: &Value) -> Result<(Dom, usize, usize)> {
    let domain = domain(c, &field(c, value, "domain")?)?;
    let (rows, cols) = super::slim_po4_source_types::shape(c, &field(c, value, "shape")?)?;
    Ok((domain, rows, cols))
}
fn list_iterator(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !builtin(c, value, "list")? {
        return Err(cast_error(c, value, "list"));
    }
    builtin_method(c, "list", "__iter__", vec![value.clone()])
}
fn coefficient(c: &Ctx<'_>, value: &Value, domain: &Dom) -> Result<Coef> {
    if matches!((domain, value), (Dom::EXRAW(_), Value::Expr(_))) {
        return Ok(crate::elements::from_value(c, value, domain)?.expect("EXRAW expression"));
    }
    // Runtime Basic wrappers stay borrowed above this boundary. EXRAW stores
    // their existing expression, just as the original binding's decoder did.
    if matches!(domain, Dom::EXRAW(_))
        && let Some(expression) = c.host.basic_expr(value)?
    {
        return Ok(Coef::Ex(c.core.expr_ex_elem(expression)));
    }
    crate::elements::from_value(c, value, domain)?.ok_or_else(|| {
        crate::elements::coercion_failed(format!(
            "{} is not an element of {}",
            c.host.to_str(value).unwrap_or_else(|_| "?".into()),
            domain.name()
        ))
    })
}
fn dense_rows(c: &Ctx<'_>, value: &Value, domain: &Dom) -> Result<Vec<Vec<Coef>>> {
    if let crate::payload::Attempt::Handled(Value::List(rows)) = c.host.capability(
        c.core,
        value,
        crate::payload::CapabilityRequest {
            spec: &DENSE_STORAGE,
            arguments: &[Value::Domain(domain.clone())],
        },
    )? {
        return rows
            .iter()
            .map(|row| {
                let Value::List(entries) = row else {
                    unreachable!("dense storage codec")
                };
                entries
                    .iter()
                    .map(|entry| coefficient(c, entry, domain))
                    .collect()
            })
            .collect();
    }
    let mut rows = Vec::new();
    let outer = list_iterator(c, value)?;
    while let Some(row) = c.host.next_object(&outer)? {
        let inner = list_iterator(c, &row)?;
        let mut entries = Vec::new();
        while let Some(entry) = c.host.next_object(&inner)? {
            entries.push(coefficient(c, &entry, domain)?);
        }
        rows.push(entries);
    }
    Ok(rows)
}
fn effective(c: &Ctx<'_>, domain: &Dom, elements: &[Value]) -> Result<Dom> {
    let mut domain = domain.clone();
    for value in elements {
        if coefficient(c, value, &domain).is_err()
            && let Some((parent, _)) = crate::elements::element_of(c, value).ok().flatten()
        {
            domain = domain
                .unify(&parent, None)
                .map_err(crate::ops::polys::domains::perr)?;
        }
    }
    Ok(domain)
}
pub fn dense(c: &Ctx<'_>, value: &Value) -> Result<DMat> {
    if !c.host.exports_containers()
        && let Some(rep) = crate::ops::polys::matrix_model_snapshot10::snapshot(c, value)?
        && let Rep::Dense(matrix) = &*rep
    {
        return Ok(matrix.clone());
    }
    if let Some(rep) = bela_native_polys::models::transport::matrix_rep(&(value)) {
        if let Rep::Dense(matrix) = &**rep {
            return Ok(matrix.clone());
        }
    }
    let projection = c.host.capability(
        c.core,
        value,
        crate::payload::CapabilityRequest {
            spec: &DENSE_INPUT,
            arguments: &[],
        },
    )?;
    let projection = match projection {
        crate::payload::Attempt::Handled(Value::Payload(__n16_payload_0))
            if bela_native_polys::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let rep = bela_native_polys::models::transport::into_matrix_rep(Value::Payload(
                __n16_payload_0,
            ))
            .expect("checked descriptor");
            {
                let Rep::Dense(matrix) =
                    std::sync::Arc::try_unwrap(rep).unwrap_or_else(|rep| (*rep).clone())
                else {
                    unreachable!("dense input storage")
                };
                return Ok(matrix);
            }
        }
        other => other,
    };
    let (domain, rows, cols, storage) =
        if let crate::payload::Attempt::Handled(Value::Tuple(fields)) = projection {
            let (Some(domain), Value::Int(rows), Value::Int(cols)) = (
                bela_native_polys::models::transport::domain(&fields[0]),
                &fields[1],
                &fields[2],
            ) else {
                unreachable!("dense input metadata codec")
            };
            (
                domain.clone(),
                rows.to_big().to_usize().expect("row count"),
                cols.to_big().to_usize().expect("column count"),
                fields[3].clone(),
            )
        } else {
            let (domain, rows, cols) = metadata(c, value)?;
            (domain, rows, cols, Value::None)
        };
    // Closed primitive storage has no callbacks; dynamic coefficients retain
    // the original live iterator and domain-unification order below.
    let entries = if let Value::List(rows) = storage {
        rows.iter()
            .map(|row| {
                let Value::List(entries) = row else {
                    unreachable!("dense storage codec")
                };
                entries
                    .iter()
                    .map(|entry| coefficient(c, entry, &domain))
                    .collect()
            })
            .collect()
    } else {
        dense_rows(c, value, &domain)
    };
    match entries {
        Ok(entries) => Ok(DMat::new(entries, rows, cols, domain)),
        Err(original) => {
            let mut elements = Vec::new();
            let outer = list_iterator(c, value)?;
            while let Some(row) = c.host.next_object(&outer)? {
                let inner = list_iterator(c, &row)?;
                while let Some(entry) = c.host.next_object(&inner)? {
                    elements.push(entry);
                }
            }
            let unified = effective(c, &domain, &elements)?;
            if unified == domain {
                return Err(original);
            }
            Ok(DMat::new(
                dense_rows(c, value, &unified)?,
                rows,
                cols,
                unified,
            ))
        }
    }
}
fn dict_pairs(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !builtin(c, value, "dict")? {
        return Err(cast_error(c, value, "dict"));
    }
    let base = if !c.host.exports_containers() {
        crate::object::instance::base(value)?
    } else {
        None
    };
    c.host
        .builtin_dict_iterator(base.as_ref().unwrap_or(value))?
        .ok_or_else(|| Error::Type("expected dictionary iterator".into()).into())
}
pub fn sparse_rows(
    c: &Ctx<'_>,
    value: &Value,
    domain: &Dom,
) -> Result<BTreeMap<usize, BTreeMap<usize, Coef>>> {
    let mut rows = BTreeMap::new();
    let outer = dict_pairs(c, value)?;
    while let Some(pair) = c.host.next_object(&outer)? {
        let [index, row] = tuple_pair(c, &pair)?;
        let index = super::slim_po4_source_types::unsigned(c, &index, "")?;
        let inner = dict_pairs(c, &row)?;
        let mut entries = BTreeMap::new();
        while let Some(pair) = c.host.next_object(&inner)? {
            let [index, entry] = tuple_pair(c, &pair)?;
            entries.insert(
                super::slim_po4_source_types::unsigned(c, &index, "")?,
                coefficient(c, &entry, domain)?,
            );
        }
        rows.insert(index, entries);
    }
    Ok(rows)
}
pub fn representation(c: &Ctx<'_>, value: &Value) -> Result<Rep> {
    if !c.host.exports_containers()
        && let Some(rep) = crate::ops::polys::matrix_model_snapshot10::snapshot(c, value)?
    {
        return Ok((*rep).clone());
    }
    if let Some(rep) = bela_native_polys::models::transport::matrix_rep(&(value)) {
        return Ok((**rep).clone());
    }
    if builtin(c, value, "list")? {
        return dense(c, value).map(Rep::Dense);
    }
    sparse(c, value).map(Rep::Sparse)
}
fn closed_index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    if let Value::Int(n) = value
        && let Some(n) = n.to_big().to_usize()
    {
        return Ok(n);
    }
    super::slim_po4_source_types::unsigned(c, value, "")
}
fn closed_sparse(
    c: &Ctx<'_>,
    rows: &[(Value, Value)],
    domain: &Dom,
) -> Result<BTreeMap<usize, BTreeMap<usize, Coef>>> {
    let mut output = BTreeMap::new();
    for (index, row) in rows {
        let index = closed_index(c, index)?;
        let Value::Dict(row) = row else {
            unreachable!("sparse storage codec")
        };
        let mut entries = BTreeMap::new();
        for (j, value) in row {
            entries.insert(closed_index(c, j)?, coefficient(c, value, domain)?);
        }
        output.insert(index, entries);
    }
    Ok(output)
}
pub fn sparse(c: &Ctx<'_>, value: &Value) -> Result<SMat> {
    let projection = c.host.capability(
        c.core,
        value,
        crate::payload::CapabilityRequest {
            spec: &SPARSE_INPUT,
            arguments: &[],
        },
    )?;
    let projection = match projection {
        crate::payload::Attempt::Handled(Value::Payload(__n16_payload_0))
            if bela_native_polys::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let rep = bela_native_polys::models::transport::into_matrix_rep(Value::Payload(
                __n16_payload_0,
            ))
            .expect("checked descriptor");
            {
                let Rep::Sparse(matrix) =
                    std::sync::Arc::try_unwrap(rep).unwrap_or_else(|rep| (*rep).clone())
                else {
                    unreachable!("sparse input storage")
                };
                return Ok(matrix);
            }
        }
        other => other,
    };
    let (domain, rows, cols, storage) =
        if let crate::payload::Attempt::Handled(Value::Tuple(fields)) = projection {
            let (Some(domain), Value::Int(rows), Value::Int(cols)) = (
                bela_native_polys::models::transport::domain(&fields[0]),
                &fields[1],
                &fields[2],
            ) else {
                unreachable!("sparse input metadata codec")
            };
            (
                domain.clone(),
                rows.to_big().to_usize().expect("row count"),
                cols.to_big().to_usize().expect("column count"),
                fields[3].clone(),
            )
        } else {
            let (domain, rows, cols) = metadata(c, value)?;
            (domain, rows, cols, Value::None)
        };
    let entries = if let Value::Dict(entries) = storage {
        closed_sparse(c, &entries, &domain)
    } else {
        // read_sdm casts the outer dict before its retry/error handling.
        if !builtin(c, value, "dict")? {
            return Err(cast_error(c, value, "dict"));
        }
        sparse_rows(c, value, &domain)
    };
    match entries {
        Ok(entries) => Ok(SMat::new(entries, rows, cols, domain)),
        Err(original) => {
            let mut elements = Vec::new();
            let outer = dict_pairs(c, value)?;
            while let Some(pair) = c.host.next_object(&outer)? {
                let [_, row] = tuple_pair(c, &pair)?;
                let inner = dict_pairs(c, &row)?;
                while let Some(pair) = c.host.next_object(&inner)? {
                    elements.push(tuple_pair(c, &pair)?[1].clone());
                }
            }
            let unified = effective(c, &domain, &elements)?;
            if unified == domain {
                return Err(original);
            }
            Ok(SMat::new(
                sparse_rows(c, value, &unified)?,
                rows,
                cols,
                unified,
            ))
        }
    }
}
pub fn domain_matrix(c: &Ctx<'_>, value: &Value) -> Result<Rep> {
    if let Some(rep) = bela_native_polys::models::transport::domain_matrix(&(value)) {
        return Ok((**rep).clone());
    }
    representation(c, &attr::get(c, value, "rep")?)
}
