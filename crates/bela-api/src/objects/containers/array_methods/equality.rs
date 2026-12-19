use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn equality(
    c: &Context,
    a: &Array,
    valueless: bool,
    raw: Option<&crate::objects::values::ArrayState>,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    let display = if name == "__eq__" {
        "NDimArray.__eq__"
    } else {
        "NDimArray.__ne__"
    };
    let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
    let other = match &bound[0] {
        Value::Array(b) => {
            let b = b.parts()?;
            Some((b.array.clone(), b.valueless, Some(b)))
        }
        Value::Expr(e) if native::is_array(e) => Some((native::read(e)?, false, None)),
        _ => None,
    };
    let equal = if let Some((b, empty, b_raw)) = other {
        if a.shape != b.shape {
            false
        } else {
            if (valueless || empty)
                && !(matches!(a.storage, Storage::Sparse(_))
                    && matches!(b.storage, Storage::Sparse(_)))
            {
                return Err(value("Index not valid with an empty array"));
            }
            typed_equal(c, a, raw, &b, b_raw.as_ref())?
        }
    } else {
        false
    };
    Ok(Value::Bool(if name == "__eq__" { equal } else { !equal }))
}

fn typed_equal(
    c: &Context,
    a: &Array,
    a_raw: Option<&crate::objects::values::ArrayState>,
    b: &Array,
    b_raw: Option<&crate::objects::values::ArrayState>,
) -> Result<bool> {
    if a_raw.is_none_or(|s| s.raw.is_none() && s.raw_sparse.is_empty())
        && b_raw.is_none_or(|s| s.raw.is_none() && s.raw_sparse.is_empty())
    {
        return Ok(ar::equal(c, a, b));
    }
    let cell = |array: &Array, raw: Option<&crate::objects::values::ArrayState>, index: usize| {
        if let Some(value) = raw.and_then(|s| {
            s.raw
                .as_ref()
                .and_then(|v| v.get(index))
                .or_else(|| s.raw_sparse.get(&index))
        }) {
            return value.clone();
        }
        let e = match &array.storage {
            Storage::Dense(v) => v.get(index),
            Storage::Sparse(v) => v.get(&index),
        };
        Value::expression(e.cloned().unwrap_or_else(|| c.zero()))
    };
    if let (Storage::Sparse(left), Storage::Sparse(right)) = (&a.storage, &b.storage) {
        if left.len() != right.len() || !left.keys().eq(right.keys()) {
            return Ok(false);
        }
        for &index in left.keys() {
            if !crate::objects::mapping::equal(c, &cell(a, a_raw, index), &cell(b, b_raw, index))? {
                return Ok(false);
            }
        }
    } else {
        for index in 0..ar::size(&a.shape).map_err(value)? {
            if !crate::objects::mapping::equal(c, &cell(a, a_raw, index), &cell(b, b_raw, index))? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
