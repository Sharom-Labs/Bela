//! Neutral fallible stable sorting; not a utilities operation.
use crate::Result;

pub fn sorted_by<T>(items: Vec<T>, mut lt: impl FnMut(&T, &T) -> Result<bool>) -> Result<Vec<T>> {
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    for x in items {
        // After the items that are not greater than `x`.
        let (mut lo, mut hi) = (0, out.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if lt(&x, &out[mid])? {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        out.insert(lo, x);
    }
    Ok(out)
}

// Bounded Python assignment unpacking, including the one excess read.
pub fn unpack(
    c: &crate::Ctx<'_>,
    value: &crate::Value,
    expected: usize,
) -> Result<Vec<crate::Value>> {
    use bela_core::Error;
    let next = |it: &crate::Value| match it {
        crate::Value::Iter(f) => (f.lock().expect("iterator lock"))(),
        _ => c.host.next_object(it),
    };
    if let Some(values) = c.host.exact_unpack_items(value)? {
        if values.len() != expected {
            return Err(Error::Unpack {
                expected,
                got: values.len(),
            }
            .into());
        }
        return Ok(values);
    }
    let it = c.host.unpack_iterator(value)?;
    let mut values = Vec::new();
    for _ in 0..expected {
        let Some(v) = next(&it)? else {
            return Err(Error::Unpack {
                expected,
                got: values.len(),
            }
            .into());
        };
        values.push(v);
    }
    if next(&it)?.is_some() {
        return Err(Error::InvalidArgument(format!(
            "too many values to unpack (expected {expected})"
        ))
        .into());
    }
    Ok(values)
}
