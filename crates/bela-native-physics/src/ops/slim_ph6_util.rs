//! Mechanics source protocols shared by the PH6 state owners.
use crate::object::{attr, base, callable, dict, slot};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_core::matrix_data::Matrix;
use bela_native_matrix_support::{MatrixHost, storage, values};

pub fn invoke(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    let op = crate::ops::find(name).expect("shared mechanics operation");
    op.run(c, &crate::bind::<String>(op, args, vec![])?)
}
pub fn function(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        name,
        Value::Builtin("_ph6_function"),
    )?;
    if matches!(f, Value::Builtin("_ph6_function")) {
        invoke(c, name, args)
    } else {
        base::construct(c, &f, args, vec![])
    }
}
pub fn iterable(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    let f = base::global_value(
        c,
        "sympy.utilities.iterables",
        "iterable",
        Value::Builtin("_ph6_iterable"),
    )?;
    if matches!(f, Value::Builtin("_ph6_iterable")) {
        c.host.iterable(v)
    } else {
        c.truthy(&base::construct(c, &f, vec![v.clone()], vec![])?)
    }
}
pub fn item(c: &Ctx<'_>, v: &Value, i: usize) -> Result<Value> {
    slot::get_item(c, v, &Value::int(i as i64))
}
pub fn time(c: &Ctx<'_>) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.vector.functions",
        "dynamicsymbols",
        Value::Builtin("_ph6_time"),
    )?;
    if matches!(f, Value::Builtin("_ph6_time")) {
        crate::ops::physics_vector::time_symbol(c)
    } else {
        attr::get(c, &f, "_t")
    }
}
pub fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let it = c.host.iterator(v)?;
    let mut values = vec![];
    while let Some(v) = c.host.next_object(&it)? {
        values.push(c.convert(&v)?);
    }
    Ok(values)
}
pub fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let items = c.host.tuple_items(value)?;
    if items.len() != 2 {
        return Err(bela_core::Error::InvalidArgument(format!(
            "expected tuple of length 2, but got tuple of length {}",
            items.len()
        ))
        .into());
    }
    let mut items = items.into_iter();
    Ok((items.next().unwrap(), items.next().unwrap()))
}
fn dimension(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    use num_traits::ToPrimitive;
    let n = c
        .index_big(value, "dimension")
        .map_err(|error| match error {
            crate::NativeError::Core(bela_core::Error::Type(message)) => bela_core::Error::Type(
                message
                    .strip_prefix("argument 'dimension': ")
                    .unwrap_or(&message)
                    .to_owned(),
            )
            .into(),
            error => error,
        })?;
    n.to_usize().ok_or_else(|| {
        bela_core::Error::Overflow(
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
pub fn engine_matrix(c: &Ctx<'_>, v: &Value) -> Result<Matrix> {
    let (rows, cols) = pair(c, &attr::get(c, v, "shape")?)?;
    let rows = dimension(c, &rows)?;
    let cols = dimension(c, &cols)?;
    Ok(Matrix::new(rows, cols, exprs(c, v)?))
}
pub fn py_matrix(c: &Ctx<'_>, m: Matrix) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_matrix"))?;
    let data = Value::List(m.data.into_iter().map(Value::Expr).collect());
    if matches!(factory, Value::Builtin("_ph6_matrix")) {
        crate::ops::slim_ph5_joint::matrix_dimensions(
            c,
            m.rows,
            m.cols,
            crate::context::readers::list(c, &data)?,
        )
    } else {
        attr::call(
            c,
            &factory,
            "_fromflat",
            vec![Value::int(m.rows as i64), Value::int(m.cols as i64), data],
        )
    }
}
pub fn matrix(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_matrix"))?;
    if matches!(factory, Value::Builtin("_ph6_matrix")) {
        if values::get(v).is_some()
            || matches!(v, Value::Expr(_))
            || matches!(v, Value::Shared(o) if storage::matrix(o)?.is_some())
        {
            py_matrix(c, c.host.matrix(v)?)
        } else {
            crate::ops::slim_ph5_joint::matrix_value(c, v.clone())
        }
    } else {
        base::construct(c, &factory, vec![v.clone()], vec![])
    }
}
pub fn empty(c: &Ctx<'_>) -> Result<Value> {
    let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_matrix"))?;
    if matches!(factory, Value::Builtin("_ph6_matrix")) {
        crate::ops::slim_ph5_joint::matrix_dimensions(c, 0, 0, vec![])
    } else {
        base::construct(c, &factory, vec![], vec![])
    }
}
pub fn optional(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if c.truthy(v)? { matrix(c, v) } else { empty(c) }
}
pub fn source_list(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let host = c.host.container_builder()?.list()?;
        for value in values {
            host.append(value)?;
        }
        Ok(Value::Shared(crate::object::list::hosted(host).object()))
    } else {
        Ok(Value::Shared(crate::object::list::new(values).object()))
    }
}
pub fn new_dict(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.dictionary(vec![])
    } else {
        Ok(Value::Shared(dict::new(dict::Flavor::Dict).object()))
    }
}
pub fn solver(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        "_parse_linear_solver",
        Value::Builtin("_ph6_solver"),
    )?;
    if !matches!(f, Value::Builtin("_ph6_solver")) {
        return base::construct(c, &f, vec![v.clone()], vec![]);
    }
    if c.host.is_callable(v) {
        return Ok(v.clone());
    }
    Ok(callable::function(callable::Function {
        op: &SOLVE,
        captures: Value::Tuple(vec![v.clone()]),
        capture_names: &["linear_solver"],
        defaults: vec![],
        name: "<lambda>",
        qualname: "_parse_linear_solver.<locals>.<lambda>",
        module: "sympy.physics.mechanics.functions",
    }))
}
static SOLVE: Op = Op::function(
    "_slim_ph6_solver",
    "sympy_bela._runtime.ph6_solver",
    &[
        pos("captures", Ty::Any),
        pos("A", Ty::Any),
        pos("b", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let method = item(c, &a.value(0), 0)?;
        let factory = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_matrix"))?;
        if matches!(factory, Value::Builtin("_ph6_matrix")) {
            let op = crate::ops::find("MatrixBase.solve").expect("matrix solve");
            op.run(
                c,
                &crate::bind(op, vec![a.value(1), a.value(2)], vec![("method", method)])?,
            )
        } else {
            base::construct(
                c,
                &attr::get(c, &factory, "solve")?,
                vec![a.value(1), a.value(2)],
                vec![("method".into(), method)],
            )
        }
    },
)
.borrow_objects();
crate::register_ops! { SOLVE, }
