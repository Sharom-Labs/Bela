//! Public flat, nested-dictionary and sparse entry-list views.
use super::call_method;
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
fn cells(c: &Ctx<'_>, s: &Value) -> Result<Vec<Value>> {
    if let Some((_, _, xs)) = c.host.matrix_cells(s)? {
        return Ok(xs);
    }
    Ok(c.host
        .matrix(s)?
        .data
        .into_iter()
        .map(Value::Expr)
        .collect())
}
fn flat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.value(0);
    if !c.host.matrix_native_getitem(&s) {
        let (rows, _) = c.host.matrix_dimensions(&s)?;
        let mut xs = Vec::new();
        for i in 0..rows {
            let (_, cols) = c.host.matrix_dimensions(&s)?;
            for j in 0..cols {
                xs.push(c.host.call_method(
                    &s,
                    "__getitem__",
                    vec![Value::Tuple(vec![
                        Value::int(i as i64),
                        Value::int(j as i64),
                    ])],
                    vec![],
                )?)
            }
        }
        return Ok(Value::List(xs));
    }
    Ok(Value::List(cells(c, &s)?))
}
fn rep_flat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::List(cells(c, &a.value(0))?))
}
fn todod(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rows = call_method(c, &super::TOLIST, a.value(0), vec![], vec![])?;
    let mut out = Vec::new();
    for (i, row) in crate::context::readers::list(c, &rows)?
        .into_iter()
        .enumerate()
    {
        let mut r = Vec::new();
        for (j, x) in crate::context::readers::list(c, &row)?
            .into_iter()
            .enumerate()
        {
            if c.truthy(&x)? {
                r.push((Value::int(j as i64), x))
            }
        }
        if !r.is_empty() {
            out.push((Value::int(i as i64), Value::Dict(r)))
        }
    }
    Ok(Value::Dict(out))
}
fn dictionary(c: &Ctx<'_>, s: Value) -> Result<Vec<(Value, Value)>> {
    let d = call_method(c, &super::TODOK, s, vec![], vec![])?;
    match c.items(&d)? {
        Some(crate::Items::Mapping(d)) => Ok(d),
        _ => Err(bela_core::Error::Type("expected a dictionary of matrix entries".into()).into()),
    }
}
fn sparse(c: &Ctx<'_>, a: &Args, column: bool) -> Result<Value> {
    let s = a.value(0);
    if !c.host.overrides(&s, "todok") && !!c.host.matrix_native_getitem(&s) {
        let mut entries = match c.host.matrix_items(&s)? {
            Some(xs) => xs,
            None => c
                .host
                .matrix(&s)?
                .stored_items()
                .map(|(ij, e)| (ij, e.clone()))
                .collect(),
        };
        entries.sort_by_key(|((i, j), _)| if column { (*j, *i) } else { (*i, *j) });
        return Ok(Value::List(
            entries
                .into_iter()
                .map(|((i, j), e)| {
                    Value::Tuple(vec![
                        Value::int(i as i64),
                        Value::int(j as i64),
                        Value::Expr(e),
                    ])
                })
                .collect(),
        ));
    }

    let mut keys = dictionary(c, s.clone())?
        .into_iter()
        .map(|(k, _)| {
            let mut projection = crate::context::readers::list(c, &k)?;
            if column {
                projection.reverse()
            }
            Ok((k, Value::List(projection)))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut error = None;
    keys.sort_by(|a, b| {
        if error.is_some() {
            return std::cmp::Ordering::Equal;
        }
        if let (Value::List(xs), Value::List(ys)) = (&a.1, &b.1) {
            let xi = xs
                .iter()
                .map(|v| if let Value::Int(n) = v { Some(n) } else { None })
                .collect::<Option<Vec<_>>>();
            let yi = ys
                .iter()
                .map(|v| if let Value::Int(n) = v { Some(n) } else { None })
                .collect::<Option<Vec<_>>>();
            if let (Some(x), Some(y)) = (xi, yi) {
                return x.cmp(&y);
            }
        }
        match c.host.compare("<", &a.1, &b.1) {
            Ok(true) => std::cmp::Ordering::Less,
            Ok(false) => match c.host.compare("<", &b.1, &a.1) {
                Ok(true) => std::cmp::Ordering::Greater,
                Ok(false) => std::cmp::Ordering::Equal,
                Err(e) => {
                    error = Some(e);
                    std::cmp::Ordering::Equal
                }
            },
            Err(e) => {
                error = Some(e);
                std::cmp::Ordering::Equal
            }
        }
    });
    if let Some(e) = error {
        return Err(e);
    }
    let custom = !c.host.matrix_native_getitem(&s);
    let m = if custom {
        None
    } else {
        Some(c.host.matrix(&s)?)
    };
    let mut out = Vec::new();
    for (key, _) in keys {
        let value = if let Some(m) = &m {
            let pair = crate::context::readers::list(c, &key)?;
            if pair.len() != 2 {
                return Err(bela_core::Error::Index("Invalid index".into()).into());
            }
            let i = index(c, &pair[0], m.rows)?;
            let j = index(c, &pair[1], m.cols)?;
            Value::Expr(m.get(i, j).clone())
        } else {
            c.host
                .call_method(&s, "__getitem__", vec![key.clone()], vec![])?
        };
        let mut row = crate::context::readers::list(c, &key)?;
        row.push(value);
        out.push(Value::Tuple(row));
    }
    Ok(Value::List(out))
}
macro_rules! method {
    ($id:ident,$cls:literal,$module:literal,$name:literal,$self:literal,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!($cls, ".", $name),
            concat!("sympy.matrices.", $module, ".", $cls, ".", $name),
            $cls,
            &[pos($self, Ty::Matrix)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
method!(FLAT, "MatrixBase", "matrixbase", "flat", "self", flat);
method!(REP_FLAT, "RepMatrix", "repmatrix", "flat", "self", rep_flat);
method!(TODOD, "MatrixBase", "matrixbase", "todod", "M", todod);
method!(
    SHAPING_TODOD,
    "MatrixShaping",
    "common",
    "todod",
    "M",
    todod
);
method!(
    SPARSE_ROW_LIST,
    "SparseRepMatrix",
    "sparse",
    "row_list",
    "self",
    |c, a| sparse(c, a, false)
);
method!(
    SPARSE_COL_LIST,
    "SparseRepMatrix",
    "sparse",
    "col_list",
    "self",
    |c, a| sparse(c, a, true)
);
method!(
    SPARSE_NNZ,
    "SparseRepMatrix",
    "sparse",
    "nnz",
    "self",
    |c, a| Ok(Value::int(dictionary(c, a.value(0))?.len() as i64))
);

fn index(c: &Ctx<'_>, v: &Value, n: usize) -> Result<usize> {
    if let Value::Int(i) = v {
        if let Some(i) = i.to_i64() {
            let i = if i < 0 {
                i.checked_add(n as i64)
            } else {
                Some(i)
            };
            if let Some(i) = i.filter(|i| *i >= 0 && (*i as usize) < n) {
                return Ok(i as usize);
            }
        }
    }
    super::index_keys::index(c, v, n)
}

fn select(c: &Ctx<'_>, a: &Args, row: bool) -> Result<Value> {
    let receiver = a.value(0);
    let mut key = a.value(1);
    if matches!(receiver, Value::Foreign(_)) && !c.host.matrix_native_getitem(&receiver) {
        let all = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::None,
            stop: Value::None,
            step: Value::None,
            original: None,
        }));
        let keys = if row { vec![key, all] } else { vec![all, key] };
        return c.host.call_method_preserving(
            &receiver,
            "__getitem__",
            vec![Value::Tuple(keys)],
            vec![],
        );
    }
    // Decode only selector storage; the default matrix selection stays here,
    // rather than delegating back to the adapter's legacy getitem kernel.
    if matches!(key, Value::Foreign(_)) {
        if c.host.type_name(&key) == "int" {
            key = Value::Int(c.host.index_integer(&key)?);
        } else if c
            .host
            .instance_of(&key, &Value::Class("builtins.slice".into()))?
        {
            key = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: c.host.get_attr(&key, "start")?,
                stop: c.host.get_attr(&key, "stop")?,
                step: c.host.get_attr(&key, "step")?,
                original: Some(key.clone()),
            }));
        } else if c.host.type_name(&key) == "bool" {
            key = Value::Bool(c.truthy(&key)?);
        } else if !c.host.is_sequence(&key)?
            && c.host.instance_of(&key, &Value::Class("Expr".into()))?
            && !c.truthy(&c.host.get_attr(&key, "is_number")?)?
        {
            return Err(bela_core::Error::Type(
                "'<' not supported between instances of 'slice' and 'int'".into(),
            )
            .into());
        }
    } else if let Value::Expr(e) = &key
        && !matches!(
            e.node(),
            bela_core::Node::Compound(bela_core::Compound::Tuple, _)
        )
        && !bela_core::assume::is_number(e)
    {
        return Err(bela_core::Error::Type(
            "'<' not supported between instances of 'slice' and 'int'".into(),
        )
        .into());
    }
    let matrix = c.host.matrix(&receiver)?;
    let n = if row { matrix.rows } else { matrix.cols };
    let indices = if let Value::Slice(s) = key {
        use num_traits::ToPrimitive;
        let (mut i, stop, step) = s.indices(c, &n.into())?;
        let mut indices = Vec::new();
        while if step > 0.into() { i < stop } else { i > stop } {
            indices.push(i.to_usize().expect("bounded slice"));
            i += &step;
        }
        indices
    } else if let Some(items) = match &key {
        Value::List(xs) | Value::Tuple(xs) => Some(xs.clone()),
        Value::Bool(_) => Some(vec![key.clone()]),
        _ => c.host.iter_items(&key, true)?,
    } {
        if !items.is_empty() && items.iter().all(|x| matches!(x, Value::Bool(_))) {
            items
                .iter()
                .enumerate()
                .filter(|(_, x)| matches!(x, Value::Bool(true)))
                .map(|(i, _)| super::index_keys::index(c, &Value::int(i as i64), n))
                .collect::<Result<Vec<_>>>()?
        } else {
            items
                .iter()
                .map(|x| super::index_keys::index(c, x, n))
                .collect::<Result<Vec<_>>>()?
        }
    } else {
        vec![super::index_keys::index(c, &key, n)?]
    };
    let (rows, cols) = if row {
        (indices, (0..matrix.cols).collect::<Vec<_>>())
    } else {
        ((0..matrix.rows).collect::<Vec<_>>(), indices)
    };
    let mut data = Vec::new();
    for i in &rows {
        for j in &cols {
            data.push(matrix.get(*i, *j).clone());
        }
    }
    if matches!(receiver, Value::Foreign(_)) {
        return c.host.call_method_preserving(
            &receiver,
            "_fromflat",
            vec![
                Value::int(rows.len() as i64),
                Value::int(cols.len() as i64),
                Value::List(data.into_iter().map(Value::Expr).collect()),
            ],
            vec![],
        );
    }
    Ok(super::same(bela_core::matrix_data::Matrix::new(
        rows.len(),
        cols.len(),
        data,
    )))
}
macro_rules! selector {
    ($id:ident, $class:literal, $module:literal, $name:literal, $arg:literal, $row:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.matrices.", $module, ".", $class, ".", $name),
            $class,
            &[pos("self", Ty::Matrix), pos($arg, Ty::Any)],
            Ty::Any,
            |c, a| select(c, a, $row),
        )
        .borrow_objects();
    };
}
selector!(ROW, "MatrixBase", "matrixbase", "row", "i", true);
selector!(COL, "MatrixBase", "matrixbase", "col", "j", false);
selector!(SHAPING_ROW, "MatrixShaping", "common", "row", "i", true);
selector!(SHAPING_COL, "MatrixShaping", "common", "col", "j", false);
