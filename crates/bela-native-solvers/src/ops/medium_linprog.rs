//! SymPy 1.14's matrix-form linear program, including source bounds handling.
use crate::object::{attr, base, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

/// A builtin integer, distinct from a symbolic Integer.
pub fn integer(n: i64) -> Value {
    Value::Int(n.into())
}
/// Identity against the interpreter's None singleton, without equality hooks.
pub fn none(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(c.host.same_object(v, &Value::None))
}
pub const MODULE: &str = "sympy.solvers.simplex";
pub static LINPROG: Op = Op::function(
    "linprog",
    "sympy.solvers.simplex.linprog",
    &[
        pos("c", Ty::Any),
        opt("A", Ty::Any, Lit::None),
        opt("b", Ty::Any, Lit::None),
        opt("A_eq", Ty::Any, Lit::None),
        opt("b_eq", Ty::Any, Lit::None),
        opt("bounds", Ty::Any, Lit::None),
    ],
    Ty::Any,
    linprog,
)
.borrow_objects();
pub static SIMPLEX: Op = Op::function(
    "_simplex",
    "sympy.solvers.simplex._simplex",
    &[
        pos("A", Ty::Any),
        pos("B", Ty::Any),
        pos("C", Ty::Any),
        opt("D", Ty::Any, Lit::None),
        opt("dual", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    simplex,
)
.borrow_objects();
pub static HANDLE_BOUNDS: Op = Op::function(
    "_handle_bounds",
    "sympy.solvers.simplex._handle_bounds",
    &[pos("bounds", Ty::Any)],
    Ty::Any,
    handle_bounds,
)
.borrow_objects();
crate::register_ops! { LINPROG, SIMPLEX, HANDLE_BOUNDS, }

/// Source globals remain replaceable; the default executes in this context.
pub fn global(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let f = base::global_value(c, MODULE, name, Value::None)?;
        if !none(c, &f)? {
            return base::construct(c, &f, args, vec![]);
        }
    }
    if name == "Matrix" {
        return native_matrix(c, &args[0]);
    }
    if name == "zeros" {
        let op = crate::ops::find("MatrixBase.zeros").expect("matrix zeros");
        let args = std::iter::once(Value::Class("MutableDenseMatrix".into()))
            .chain(args)
            .collect();
        return op.run(
            c,
            &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
        );
    }
    let op = crate::ops::find(name).expect("registered linear program dependency");
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
    )
}
/// Construct the canonical mutable matrix from native matrix/sequence values.
/// Blocks are expanded with their actual shapes before scalar coefficients are
/// handed to the simplex backend; a flat sequence is a column.
pub fn native_matrix(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    use bela_core::matrix_data::Matrix;
    fn stored(c: &Ctx<'_>, v: &Value) -> Result<Option<Matrix>> {
        let matrix = matrix_owner::get(&(v)).is_some()
            || matches!(v, Value::Expr(e) if bela_core::kind::kind(e) == bela_core::kind::Kind::Matrix)
            || matches!(v, Value::Shared(o) if bela_native_matrix_support::storage::matrix(o)?.is_some());
        if matrix {
            let explicit = if matches!(v, Value::Expr(e) if !bela_matrices::expressions::is_explicit(e))
            {
                method(c, v, "as_explicit", vec![])?
            } else {
                v.clone()
            };
            return Ok(Some(c.host.matrix(&explicit)?));
        }
        Ok(None)
    }
    let result = if let Some(m) = stored(c, value)? {
        m
    } else {
        if matches!(
            value,
            Value::None
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Str(_)
                | Value::Bytes(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::Iter(_)
        ) || matches!(value, Value::Expr(e) if bela_core::order::class_name(e) != "Tuple")
        {
            return Err(Error::Type(
                "\nData type not understood; expecting list of lists or lists of values.".into(),
            )
            .into());
        }
        let items = iter::items(c, value)?;
        let nested = items
            .iter()
            .any(|v| matches!(v, Value::List(_) | Value::Tuple(_)));
        let mut result = Matrix::new(0, 0, vec![]);
        for value in items {
            let values = if nested {
                if !matches!(value, Value::List(_) | Value::Tuple(_)) {
                    return Err(Error::InvalidArgument("expecting list of lists".into()).into());
                }
                iter::items(c, &value)?
            } else {
                vec![value]
            };
            let mut row = Matrix::new(0, 0, vec![]);
            for cell in values {
                let block = match stored(c, &cell)? {
                    Some(m) => m,
                    None => Matrix::new(1, 1, vec![c.sympify_expr(&cell)?]),
                };
                row = row
                    .row_join(&block)
                    .map_err(|_| Error::InvalidArgument("mismatched dimensions".into()))?;
            }
            result = result
                .col_join(&row)
                .map_err(|_| Error::InvalidArgument("mismatched dimensions".into()))?;
        }
        result
    };
    Ok(matrix_owner::values::from_arc(std::sync::Arc::new((
        result,
        crate::MatrixClass::MutableDense,
    ))))
}
/// Matrix construction is retained, not a flattening of user matrix inputs.
pub fn matrix(c: &Ctx<'_>, value: Value) -> Result<Value> {
    global(c, "Matrix", vec![value])
}
/// Matrix dimensions are source attributes, including user descriptors.
pub fn dim(c: &Ctx<'_>, value: &Value, name: &str) -> Result<i64> {
    c.index(&c.host.get_attr(value, name)?, name)
}
/// The ordinary retained matrix method dispatch.
pub fn method(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && (matches!(value, Value::Expr(_)) || matrix_owner::get(&(value)).is_some())
    {
        let name = format!("MatrixBase.{name}");
        if let Some(op) = crate::ops::find(&name) {
            return crate::method_dispatch::invoke(c, op, value.clone(), args);
        }
    }
    crate::method_dispatch::call(c, value, name, args)
}
/// The source T property; canonical native matrices use its table kernel.
pub fn transpose(c: &Ctx<'_>, matrix: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.get_attr(matrix, "T")
    } else {
        method(c, matrix, "transpose", vec![])
    }
}
/// Source zeros constructor (negative dimensions must not be saturated).
pub fn zeros(c: &Ctx<'_>, rows: i64, cols: i64) -> Result<Value> {
    global(c, "zeros", vec![integer(rows), integer(cols)])
}
/// Exact builtin types: tuple/dict subclasses do not enter these branches.
pub fn exact(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    Ok(c.host
        .same_object(&c.host.class_of(value)?, &Value::Class(name.into())))
}
/// Python unpacking checks one extra item rather than draining an iterator.
pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let mut out = unpack(c, value, 2)?;
    Ok((out.remove(0), out.remove(0)))
}
/// Fixed-length source assignment, including one-extra-item overflow detection.
pub fn unpack(c: &Ctx<'_>, value: &Value, count: usize) -> Result<Vec<Value>> {
    let it = iter::of(c, value)?;
    let mut out = vec![];
    for _ in 0..=count {
        if let Some(v) = c.host.next_object(&it)? {
            out.push(v);
        } else {
            break;
        }
    }
    if out.len() > count {
        return Err(Error::InvalidArgument(format!(
            "too many values to unpack (expected {count})"
        ))
        .into());
    }
    if out.len() < count {
        return Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected {count}, got {})",
            out.len()
        ))
        .into());
    }
    Ok(out)
}
/// Negate runtime objects through their actual slot, canonical matrices natively.
pub fn negative(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(v) = c.host.unary_operator("-", value)? {
        return Ok(v);
    }
    let is_matrix = match value {
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => true,
        Value::Expr(e) => bela_core::kind::kind(e) == bela_core::kind::Kind::Matrix,
        Value::Shared(v) => bela_native_matrix_support::storage::matrix(v)?.is_some(),
        _ => false,
    };
    if is_matrix {
        let m = c.host.matrix(value)?;
        let mut rows = vec![];
        for i in 0..m.rows {
            let mut row = vec![];
            for j in 0..m.cols {
                row.push(Value::Expr(c.core.neg(m.get(i, j))?));
            }
            rows.push(Value::List(row));
        }
        return matrix(c, Value::List(rows));
    }
    if let Some(v) = slot::unary(c, "-", value)? {
        return Ok(v);
    }
    Ok(Value::Expr(c.core.neg(&c.sympify_expr(value)?)?))
}
/// Binary subtraction preserves runtime operand slots before engine arithmetic.
pub fn subtract(c: &Ctx<'_>, lhs: &Value, rhs: &Value) -> Result<Value> {
    if let Some(v) = c.host.binary_operator("-", lhs, rhs)? {
        return Ok(v);
    }
    Ok(Value::Expr(
        c.core.sub(&c.sympify_expr(lhs)?, &c.sympify_expr(rhs)?)?,
    ))
}
/// Each element must be an exact two-tuple; all stops at the first failure.
pub fn bound_pairs(c: &Ctx<'_>, values: &Value) -> Result<bool> {
    let it = iter::of(c, values)?;
    while let Some(v) = c.host.next_object(&it)? {
        if !exact(c, &v, "tuple")? || c.host.len_object(&v)? != 2 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// POD map arguments are C value snapshots; SDK and runtime dictionaries use
/// their retained live methods (and therefore mutate the caller's real store).
pub fn dictionary_values(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Value::Dict(items) = value {
        return Ok(Value::List(items.iter().map(|(_, v)| v.clone()).collect()));
    }
    attr::call(c, value, "values", vec![])
}
/// LIFO removal, preserving live SDK/runtime dictionary aliases.
pub fn dictionary_pop(c: &Ctx<'_>, value: &mut Value) -> Result<(Value, Value)> {
    if let Value::Dict(items) = value {
        return items
            .pop()
            .ok_or_else(|| Error::Key("'popitem(): dictionary is empty'".into()).into());
    }
    pair(c, &attr::call(c, value, "popitem", vec![])?)
}
pub fn linprog(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut objective = matrix(c, a.value(0))?;
    if dim(c, &objective, "rows")? != 1 && dim(c, &objective, "cols")? == 1 {
        objective = transpose(c, &objective)?;
    }
    if dim(c, &objective, "rows")? != 1 {
        return Err(Error::InvalidArgument("C must be a single row.".into()).into());
    }
    let cols = dim(c, &objective, "cols")?;
    let (mut lhs, mut rhs) = if !c.truthy(&a.value(1))? {
        if c.truthy(&a.value(2))? {
            return Err(Error::InvalidArgument("A and b must both be given".into()).into());
        }
        // Retain the already adopted master fix (#29369): no rows
        // means an empty RHS, not one zero per objective coefficient.
        (zeros(c, 0, cols)?, zeros(c, 0, 1)?)
    } else {
        (matrix(c, a.value(1))?, matrix(c, a.value(2))?)
    };
    if dim(c, &lhs, "cols")? != cols {
        return Err(
            Error::InvalidArgument("number of columns in A and C must match".into()).into(),
        );
    }
    if none(c, &a.value(3))? {
        if !none(c, &a.value(4))? {
            return Err(Error::InvalidArgument("A_eq and b_eq must both be given".into()).into());
        }
    } else {
        let eq = matrix(c, a.value(3))?;
        let eq_rhs = matrix(c, a.value(4))?;
        lhs = method(c, &lhs, "col_join", vec![eq.clone()])?;
        lhs = method(c, &lhs, "col_join", vec![negative(c, &eq)?])?;
        rhs = method(c, &rhs, "col_join", vec![eq_rhs.clone()])?;
        rhs = method(c, &rhs, "col_join", vec![negative(c, &eq_rhs)?])?;
    }
    let mut bounds = a.value(5);
    let default = none(c, &bounds)?
        || (!c.host.exports_containers()
            && exact(c, &bounds, "dict")?
            && c.host.len_object(&bounds)? == 0)
        || c.truthy(&c.host.rich_compare("==", &bounds, &Value::Dict(vec![]))?)?
        || c.truthy(&c.host.rich_compare(
            "==",
            &bounds,
            &Value::Tuple(vec![integer(0), Value::None]),
        )?)?;
    if !default {
        if exact(c, &bounds, "tuple")? && c.host.len_object(&bounds)? == 2 {
            bounds = Value::List(vec![bounds; cols as usize]);
        } else if c.host.len_object(&bounds)? == dim(c, &lhs, "cols")? as usize
            && bound_pairs(c, &bounds)?
        {
            // Retain the original iterable, as the source does.
        } else if exact(c, &bounds, "dict")? && bound_pairs(c, &dictionary_values(c, &bounds)?)? {
            let mut db = bounds;
            let mut items = vec![Value::Tuple(vec![integer(0), Value::None]); cols as usize];
            while c.truthy(&db)? {
                let (i, v) = dictionary_pop(c, &mut db)?;
                let i = c.index(&i, "index")?;
                let idx = if i < 0 { cols + i } else { i };
                if idx < 0 || idx >= cols {
                    return Err(Error::Index("list assignment index out of range".into()).into());
                }
                items[idx as usize] = v;
            }
            bounds = Value::List(items);
        } else {
            return Err(Error::InvalidArgument(format!(
                "unexpected bounds {}",
                c.host.to_str(&bounds)?
            ))
            .into());
        }
        let it = iter::of(c, &bounds)?;
        let mut parsed = vec![];
        let scalar = |v: &Value| {
            if none(c, v)? {
                Ok(None)
            } else {
                c.sympify_expr(v).map(Some)
            }
        };
        while let Some(bound) = c.host.next_object(&it)? {
            let (lo, hi) = pair(c, &bound)?;
            parsed.push((scalar(&lo)?, scalar(&hi)?));
        }
        let lhs = c.host.matrix(&lhs)?;
        let rhs = c.host.matrix(&rhs)?;
        let objective = c.host.matrix(&objective)?;
        if rhs.cols != 1 || lhs.rows != rhs.rows {
            return Err(Error::InvalidArgument(
                "constraint matrix and RHS shapes do not match".into(),
            )
            .into());
        }
        let rows = (0..lhs.rows)
            .map(|i| (0..lhs.cols).map(|j| lhs.get(i, j).clone()).collect())
            .collect();
        let (value, point) = c.detached(|| {
            c.core
                .linprog(&objective.data, &rows, &rhs.data, None, Some(&parsed))
        })?;
        return Ok(Value::Tuple(vec![
            Value::Expr(value),
            Value::List(point.into_iter().map(Value::Expr).collect()),
        ]));
    }
    let result = global(c, "_simplex", vec![lhs, rhs, objective])?;
    let result = unpack(c, &result, 3)?;
    Ok(Value::Tuple(vec![result[0].clone(), result[1].clone()]))
}

/// Source _make_list, with rows padded only after all auxiliary columns exist.
pub fn row(length: usize, pairs: &[(usize, i64)]) -> Result<Value> {
    let mut out = vec![integer(0); length];
    for &(i, v) in pairs {
        *out.get_mut(i)
            .ok_or_else(|| Error::Index("list assignment index out of range".into()))? = integer(v);
    }
    Ok(Value::List(out))
}
pub fn handle_bounds(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let bounds = a.value(0);
    let mut length = c.host.len_object(&bounds)?;
    let mut unbound = vec![];
    let mut rows = vec![];
    let mut rhs = vec![];
    let it = iter::of(c, &bounds)?;
    let mut x = 0;
    while let Some(bound) = c.host.next_object(&it)? {
        let (lo, hi) = pair(c, &bound)?;
        if none(c, &lo)? && none(c, &hi)? {
            unbound.push(x);
        } else if none(c, &lo)? {
            length += 1;
            rows.push(row(length, &[(x, 1), (length - 1, 1)])?);
            rows.push(row(length, &[(x, -1), (length - 1, -1)])?);
            rhs.push(Value::List(vec![hi.clone()]));
            rhs.push(Value::List(vec![negative(c, &hi)?]));
        } else if none(c, &hi)? {
            if c.truthy(&lo)? {
                length += 1;
                rows.push(row(length, &[(x, 1), (length - 1, -1)])?);
                rows.push(row(length, &[(x, -1), (length - 1, 1)])?);
                rhs.push(Value::List(vec![lo.clone()]));
                rhs.push(Value::List(vec![negative(c, &lo)?]));
            }
        } else {
            length += 1;
            rows.push(row(length, &[(x, 1), (length - 1, -1)])?);
            rows.push(row(length, &[(x, -1), (length - 1, 1)])?);
            rows.push(row(length, &[(length - 1, 1)])?);
            rhs.push(Value::List(vec![lo.clone()]));
            rhs.push(Value::List(vec![negative(c, &lo)?]));
            rhs.push(Value::List(vec![subtract(c, &hi, &lo)?]));
        }
        x += 1;
    }
    for x in unbound {
        length += 2;
        rows.push(row(length, &[(x, 1), (length - 1, 1), (length - 2, -1)])?);
        rows.push(row(length, &[(x, -1), (length - 1, -1), (length - 2, 1)])?);
        rhs.extend([Value::List(vec![integer(0)]), Value::List(vec![integer(0)])]);
    }
    for r in &mut rows {
        if let Value::List(r) = r {
            r.resize(length, integer(0));
        }
    }
    Ok(Value::Tuple(vec![
        matrix(c, Value::List(rows))?,
        matrix(c, Value::List(rhs))?,
    ]))
}

pub fn simplex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let lhs = matrix(c, a.value(0))?;
    let rhs = matrix(c, a.value(1))?;
    let objective = matrix(c, a.value(2))?;
    let d = if c.truthy(&a.value(3))? {
        a.value(3)
    } else {
        Value::List(vec![integer(0)])
    };
    let d = matrix(c, d)?;
    let dual = c.truthy(&a.value(4))?;
    if dual {
        let result = global(
            c,
            "_simplex",
            vec![
                negative(c, &transpose(c, &lhs)?)?,
                transpose(c, &objective)?,
                transpose(c, &rhs)?,
                negative(c, &d)?,
            ],
        )?;
        let result = unpack(c, &result, 3)?;
        return Ok(Value::Tuple(vec![
            negative(c, &result[0])?,
            result[1].clone(),
            result[2].clone(),
        ]));
    }
    {
        if c.truthy(&lhs)? && c.truthy(&rhs)? {
            matrix(
                c,
                Value::List(vec![
                    Value::List(vec![lhs.clone(), rhs.clone()]),
                    Value::List(vec![objective.clone(), d.clone()]),
                ]),
            )?;
        } else if c.truthy(&lhs)? || c.truthy(&rhs)? {
            return Err(Error::InvalidArgument("must give A and B".into()).into());
        } else {
            matrix(
                c,
                Value::List(vec![Value::List(vec![objective.clone(), d.clone()])]),
            )?;
        }
    }
    let am = c.host.matrix(&lhs)?;
    let bm = c.host.matrix(&rhs)?;
    let cm = c.host.matrix(&objective)?;
    let dm = c.host.matrix(&d)?;
    let rows = (0..am.rows)
        .map(|i| (0..am.cols).map(|j| am.get(i, j).clone()).collect())
        .collect();
    let (o, p, q) = c.detached(|| {
        c.core.simplex(
            &rows,
            &bm.data,
            &cm.data,
            dm.data
                .first()
                .ok_or_else(|| Error::Index("Index out of range: a[0]".into()))?,
            dual,
        )
    })?;
    Ok(Value::Tuple(vec![
        Value::Expr(o),
        Value::List(p.into_iter().map(Value::Expr).collect()),
        Value::List(q.into_iter().map(Value::Expr).collect()),
    ]))
}
