//! Native higher-order array mapping. Callback order follows SymPy 1.14.
use super::{Array, Storage, expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr, Result};
use std::collections::BTreeMap;

pub use crate::matrix_data::image::Image;

/// `order` is the source sparse insertion order. Dense inputs ignore it.
/// Sparse mapping probes f(0), then calls f(v) once to filter and again to
/// produce each retained entry. The second call is observable for stateful f.
pub fn applyfunc(
    c: &Context,
    a: &Array,
    order: &[usize],
    mut f: impl FnMut(Option<usize>, &Expr) -> Result<Expr>,
) -> Result<Array> {
    applyfunc_typed(c, a, order, |index, e| {
        f(index, e).map(|e| Image::symbolic(c, e))
    })
}
pub fn applyfunc_typed(
    c: &Context,
    a: &Array,
    order: &[usize],
    mut f: impl FnMut(Option<usize>, &Expr) -> Result<Image>,
) -> Result<Array> {
    applyfunc_values(
        c,
        a,
        order,
        &mut f,
        |image| Ok(image.equal_zero),
        |image| Ok(image.expression),
    )
}

/// Map host values without coercing the probe or discarded filter results.
/// Equality and coercion are separate scalar protocols: the reference compares
/// a sparse callback result with zero *before* sympifying retained cells.
/// `E` preserves the adapter's original error/exception payload unchanged.
pub fn applyfunc_values<T, E>(
    c: &Context,
    a: &Array,
    order: &[usize],
    mut f: impl FnMut(Option<usize>, &Expr) -> std::result::Result<T, E>,
    mut equal_zero: impl FnMut(&T) -> std::result::Result<bool, E>,
    mut coerce: impl FnMut(T) -> std::result::Result<Expr, E>,
) -> std::result::Result<Array, E>
where
    E: From<crate::Error>,
{
    applyfunc_values_with_flat(c, a, order, &mut f, &mut equal_zero, &mut coerce, || Ok(()))
}

/// The flat-sequence constructor may reject a shape before consuming its lazy
/// mapping iterator. Keep that observable preflight before any flat callbacks.
pub fn applyfunc_values_with_flat<T, E>(
    c: &Context,
    a: &Array,
    order: &[usize],
    mut f: impl FnMut(Option<usize>, &Expr) -> std::result::Result<T, E>,
    mut equal_zero: impl FnMut(&T) -> std::result::Result<bool, E>,
    mut coerce: impl FnMut(T) -> std::result::Result<Expr, E>,
    mut prepare_flat: impl FnMut() -> std::result::Result<(), E>,
) -> std::result::Result<Array, E>
where
    E: From<crate::Error>,
{
    let storage = if let Some(values) = sparse_map_values(c, a, order, &mut f, &mut equal_zero)? {
        Storage::Sparse(
            values
                .into_iter()
                .map(|(i, value)| Ok((i, coerce(value)?)))
                .collect::<std::result::Result<BTreeMap<_, _>, E>>()?,
        )
    } else {
        prepare_flat()?;
        Storage::Dense(
            expr::dense(c, a)?
                .iter()
                .enumerate()
                .map(|(i, e)| coerce(f(Some(i), e)?))
                .collect::<std::result::Result<_, E>>()?,
        )
    };
    Ok(Array {
        shape: a.shape.clone(),
        storage,
    })
}

/// The sparse dictionary comprehension completes before its constructor
/// sympifies any retained values. `None` selects lazy flat-sequence mapping;
/// in that case only the initial sparse zero probe (if any) has been called.
pub fn sparse_map_values<T, E>(
    c: &Context,
    a: &Array,
    order: &[usize],
    mut f: impl FnMut(Option<usize>, &Expr) -> std::result::Result<T, E>,
    mut equal_zero: impl FnMut(&T) -> std::result::Result<bool, E>,
) -> std::result::Result<Option<Vec<(usize, T)>>, E> {
    let Storage::Sparse(values) = &a.storage else {
        return Ok(None);
    };
    if !equal_zero(&f(None, &c.zero())?)? {
        return Ok(None);
    }
    let mut out = Vec::new();
    for &i in order {
        if let Some(e) = values.get(&i)
            && !equal_zero(&f(Some(i), e)?)?
        {
            out.push((i, f(Some(i), e)?));
        }
    }
    Ok(Some(out))
}

#[cfg(test)]
#[path = "apply/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "apply/typed_result_tests.rs"]
mod typed_result_tests;
