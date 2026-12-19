//! Mathematical snapshots of the existing general DDM/SDM (and DFM) views.
//! The view remains the sole class/container owner; a Rep is only the
//! transient input of the already-ported matrix kernels.
use crate::object::{attr, class, dict, instance, iter, slot};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_polys::matrices::{DMat, Rep, SMat};

// A dict subclass owns its builtin part, not a second dictionary in its
// instance payload. Literal wire dictionaries remain ordinary data snapshots.
fn mapping(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Value, Value)>> {
    let value = instance::base(value)?.unwrap_or_else(|| value.clone());
    if let Value::Dict(items) = value {
        return Ok(items);
    }
    let state =
        dict::of(&value).ok_or_else(|| bela_core::Error::Type("expected dict row".into()))?;
    dict::items(c, &state)
}

pub fn metadata(c: &Ctx<'_>, value: &Value) -> Result<Option<(usize, usize, bool)>> {
    let Some(state) = instance::of(value) else {
        return Ok(None);
    };
    let spec = instance::spec(&state)?;
    // `DFM` keeps its rows like a `DDM`.
    let dense = if class::mro(spec).any(|s| {
        s.key == "sympy.polys.matrices.ddm.DDM" || s.key == "sympy.polys.matrices._dfm.DFM"
    }) {
        true
    } else if class::mro(spec).any(|s| s.key == "sympy.polys.matrices.sdm.SDM") {
        false
    } else {
        return Ok(None);
    };
    let shape = iter::items(c, &attr::get(c, value, "shape")?)?;
    let [rows, cols] = shape.as_slice() else {
        return Err(bela_core::Error::InvalidArgument("expected shape pair".into()).into());
    };
    let dimension = |v| -> Result<usize> {
        usize::try_from(c.index(v, "dimension")?)
            .map_err(|_| bela_core::Error::InvalidArgument("negative dimension".into()).into())
    };
    Ok(Some((dimension(rows)?, dimension(cols)?, dense)))
}

pub fn entry(c: &Ctx<'_>, value: &Value, i: usize, j: usize) -> Result<Option<Value>> {
    let Some((_, _, dense)) = metadata(c, value)? else {
        return Ok(None);
    };
    let row_key = Value::int_u64(i as u64);
    let col_key = Value::int_u64(j as u64);
    if dense {
        return slot::get_item(c, &slot::get_item(c, value, &row_key)?, &col_key).map(Some);
    }
    let domain = attr::get(c, value, "domain")?;
    let outer = instance::base(value)?.unwrap_or_else(|| value.clone());
    if !slot::contains(c, &outer, &row_key)? {
        return attr::get(c, &domain, "zero").map(Some);
    }
    let row = slot::get_item(c, &outer, &row_key)?;
    if slot::contains(c, &row, &col_key)? {
        slot::get_item(c, &row, &col_key).map(Some)
    } else {
        attr::get(c, &domain, "zero").map(Some)
    }
}

pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<Rep>>> {
    let Some((rows, cols, dense)) = metadata(c, value)? else {
        return Ok(None);
    };
    let domain = super::domains::dom(c, &attr::get(c, value, "domain")?)?;
    let rep = if dense {
        let a = iter::items(c, value)?
            .iter()
            .map(|row| {
                iter::items(c, row)?
                    .iter()
                    .map(|entry| super::dense::coef_in(c, entry, &domain))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        Rep::Dense(DMat::new(a, rows, cols, domain))
    } else {
        let mut a = std::collections::BTreeMap::new();
        for (i, row) in mapping(c, value)? {
            let i = usize::try_from(c.index(&i, "row index")?)
                .map_err(|_| bela_core::Error::InvalidArgument("negative row index".into()))?;
            let mut out = std::collections::BTreeMap::new();
            for (j, entry) in mapping(c, &row)? {
                let j = usize::try_from(c.index(&j, "column index")?).map_err(|_| {
                    bela_core::Error::InvalidArgument("negative column index".into())
                })?;
                out.insert(j, super::dense::coef_in(c, &entry, &domain)?);
            }
            a.insert(i, out);
        }
        Rep::Sparse(SMat::new(a, rows, cols, domain))
    };
    Ok(Some(Arc::new(rep)))
}
