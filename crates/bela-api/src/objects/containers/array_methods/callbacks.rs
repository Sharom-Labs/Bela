use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(super) fn apply_callback(
    c: &Context,
    a: &Array,
    raw: Option<&[Value]>,
    sparse_raw: Option<&std::collections::BTreeMap<usize, Value>>,
    mutable: bool,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<crate::objects::values::ArrayState> {
    let bound = bind_method(c, "NDimArray.applyfunc", &[p("f", D::Required)], args, kw)?;
    let order = match &a.storage {
        Storage::Sparse(values) => values.keys().copied().collect::<Vec<_>>(),
        _ => vec![],
    };
    let mut result_raw = if mutable && matches!(a.storage, Storage::Dense(_)) {
        Some(vec![Value::None; ar::size(&a.shape).map_err(value)?])
    } else {
        None
    };
    let mut result_sparse = std::collections::BTreeMap::new();
    let mut array = ar::apply::applyfunc_typed(c, a, &order, |index, e| {
        let argument = index
            .and_then(|i| {
                raw.and_then(|values| values.get(i))
                    .or_else(|| sparse_raw.and_then(|values| values.get(&i)))
            })
            .cloned()
            .unwrap_or_else(|| {
                if index.is_some_and(
                    |i| matches!(&a.storage,Storage::Sparse(values) if !values.contains_key(&i)),
                ) {
                    Value::Int(0)
                } else {
                    Value::expression(e.clone())
                }
            });
        let result = crate::objects::invoke(c, &bound[0], &[argument], &[])?;
        let e = crate::objects::to_expr(c, &result)?.ok_or_else(|| {
            Error::Sympify("callback result cannot be converted to an expression".into())
        })?;
        let image = match &result {
            Value::Bool(b) => ar::apply::Image::boolean(e, *b),
            Value::Float(n) => ar::apply::Image::float(e, *n),
            Value::Complex(n) => ar::apply::Image::complex(e, *n),
            _ => ar::apply::Image::symbolic(c, e),
        };
        if let Some(index) = index {
            if let Some(values) = &mut result_raw {
                values[index] = result;
            } else if mutable {
                result_sparse.insert(index, result);
            }
        }
        Ok(image)
    })?;
    if !mutable && array.shape.contains(&0) && matches!(array.storage, Storage::Dense(_)) {
        return Err(Error::Type("object of type 'map' has no len()".into()));
    }
    if matches!(a.storage, Storage::Sparse(_))
        && let Storage::Dense(values) = array.storage
    {
        result_sparse.clear(); // list construction sympifies, unlike the dict path
        array.storage = Storage::Sparse(
            values
                .into_iter()
                .enumerate()
                .filter(|(_, e)| !e.is_zero())
                .collect(),
        );
    }
    if let Storage::Sparse(values) = &array.storage {
        result_sparse.retain(|i, _| values.contains_key(i));
    }
    Ok(crate::objects::values::ArrayState {
        array,
        valueless: false,
        raw_sparse: result_sparse,
        raw: result_raw,
        shape_value: None,
    })
}
