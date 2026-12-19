//! Source metric composition, genuine matrices/arrays and shared Rust calculus.
use super::{diffgeom21_model as model, diffgeom21_orders as orders, recursive_call};
use crate::object::{attr, base, iter, set, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

pub static TWOFORM_TO_MATRIX: Op = Op::function(
    "twoform_to_matrix",
    "sympy.diffgeom.diffgeom.twoform_to_matrix",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    twoform_to_matrix,
)
.borrow_objects();
pub static METRIC_TO_CHRISTOFFEL_1ST: Op = Op::function(
    "metric_to_Christoffel_1st",
    "sympy.diffgeom.diffgeom.metric_to_Christoffel_1st",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    metric_to_christoffel_1st,
)
.borrow_objects();
pub static METRIC_TO_CHRISTOFFEL_2ND: Op = Op::function(
    "metric_to_Christoffel_2nd",
    "sympy.diffgeom.diffgeom.metric_to_Christoffel_2nd",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    metric_to_christoffel_2nd,
)
.borrow_objects();
pub static METRIC_TO_RIEMANN_COMPONENTS: Op = Op::function(
    "metric_to_Riemann_components",
    "sympy.diffgeom.diffgeom.metric_to_Riemann_components",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    metric_to_riemann_components,
)
.borrow_objects();
pub static METRIC_TO_RICCI_COMPONENTS: Op = Op::function(
    "metric_to_Ricci_components",
    "sympy.diffgeom.diffgeom.metric_to_Ricci_components",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    metric_to_ricci_components,
)
.borrow_objects();

/// PRIVATE_FUNCTIONS: call a live module helper or its shared-table default.
fn invoke(c: &Ctx<'_>, op: &'static Op, expr: Value) -> Result<Value> {
    base::call_helper(c, model::MODULE, op.name, vec![expr], |c, args| {
        c.host.call_operation(c, op, args)
    })
}
/// PRIVATE_FUNCTIONS: retain the actual coordinate set returned by a callback.
fn coordinates(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    base::call_helper(c, model::MODULE, "_find_coords", vec![expr], |c, args| {
        c.host
            .call_operation(c, &super::diffgeom21_find_coords::FIND_COORDS, args)
    })
}
/// PRIVATE_FUNCTIONS: source pop mutates a retained coordinate set.
fn coordinate(c: &Ctx<'_>, expr: Value) -> Result<Value> {
    pop(c, &coordinates(c, expr)?)
}
/// PRIVATE_FUNCTIONS: promote a fresh value set for local mutating use.
fn pop(c: &Ctx<'_>, coordinates: &Value) -> Result<Value> {
    if let Value::Set(values) = coordinates {
        let temporary = set::new(c, set::Flavor::Set)?;
        for value in values {
            set::add(c, &temporary, value.clone())?;
        }
        set::pop(c, &temporary)
    } else {
        attr::call(c, coordinates, "pop", vec![])
    }
}
/// PRIVATE_FUNCTIONS: native operations retain their caller's engine context.
fn rcall(c: &Ctx<'_>, value: Value, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, &value, "rcall", args)
    } else {
        c.host.call_operation(
            c,
            &recursive_call::BASIC_RCALL,
            std::iter::once(value).chain(args).collect(),
        )
    }
}
/// PRIVATE_FUNCTIONS: genuine Matrix construction through the live binding.
fn matrix(c: &Ctx<'_>, rows: Vec<Value>) -> Result<Value> {
    base::call_global(
        c,
        model::MODULE,
        "Matrix",
        vec![Value::List(rows)],
        vec![],
        |c, args| {
            Ok(matrix_owner::values::from_arc(Arc::new((
                model::matrix_input(c, &args[0])?,
                matrix_owner::MatrixClass::MutableDense,
            ))))
        },
    )
}
/// PRIVATE_FUNCTIONS: source array nesting, with no fabricated expression tags.
fn nested(shape: &[usize], cells: &[Value], position: &mut usize) -> Value {
    if shape.is_empty() {
        let value = cells[*position].clone();
        *position += 1;
        return value;
    }
    Value::List(
        (0..shape[0])
            .map(|_| nested(&shape[1..], cells, position))
            .collect(),
    )
}
/// PRIVATE_FUNCTIONS: immutable dense array with real shape, class and cells.
fn array(c: &Ctx<'_>, mut shape: Vec<usize>, cells: Vec<Value>) -> Result<Value> {
    if let Some(empty) = shape.iter().position(|n| *n == 0) {
        shape.truncate(empty + 1);
    }
    let contents = nested(&shape, &cells, &mut 0);
    base::call_global(
        c,
        model::MODULE,
        "ImmutableDenseNDimArray",
        vec![contents],
        vec![],
        |c, _| {
            let nodes = cells
                .iter()
                .map(|v| model::node(c, v))
                .collect::<Result<Vec<_>>>()?;
            Ok(bela_native_tensor_support::value(Arc::new(
                crate::arrays::ArrayValue::from_cells(
                    shape,
                    nodes,
                    None,
                    bela_tensor::array::snapshot::Class::ImmutableDense,
                    false,
                )?,
            )))
        },
    )
}
/// PRIVATE_FUNCTIONS: actual matrix/array item protocol, including overrides.
fn item(c: &Ctx<'_>, value: &Value, indices: &[usize]) -> Result<Value> {
    slot::get_item(
        c,
        value,
        &Value::Tuple(indices.iter().map(|i| Value::int_u64(*i as u64)).collect()),
    )
}
/// PRIVATE_FUNCTIONS: source arithmetic preserves caller-supplied scalar slots.
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
/// PRIVATE_FUNCTIONS: the source Add binding, not a replacement sum callback.
fn add(c: &Ctx<'_>, function: Option<Value>, terms: Vec<Value>) -> Result<Value> {
    super::diffgeom21_lie_derivative::nary(c, function, false, terms)
}
/// PRIVATE_FUNCTIONS: source list indexing must not panic on caller shapes.
fn get<T>(values: &[T], index: usize) -> Result<&T> {
    values
        .get(index)
        .ok_or_else(|| Error::Index("list index out of range".into()).into())
}
/// PRIVATE_FUNCTIONS: range(dim) validation occurs at its source evaluation point.
fn dimension(c: &Ctx<'_>, system: &Value) -> Result<usize> {
    let dimension = c.host.index_integer(&attr::get(c, system, "dim")?)?;
    if dimension.is_negative() {
        return Ok(0);
    }
    dimension
        .to_i64()
        .and_then(|x| usize::try_from(x).ok())
        .ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
        })
}

fn twoform_to_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let order = orders::call(c, false, vec![expr.clone()])?;
    if c.truthy(&c.host.rich_compare("!=", &order, &Value::int(2))?)?
        || c.truthy(&orders::call(c, true, vec![expr.clone()])?)?
    {
        return Err(
            Error::InvalidArgument("The input expression is not a two-form.".into()).into(),
        );
    }
    let systems = coordinates(c, expr.clone())?;
    if slot::len(c, &systems)? != 1 {
        return Err(Error::InvalidArgument("The input expression concerns more than one coordinate systems, hence there is no unambiguous way to choose a coordinate system for the matrix.".into()).into());
    }
    let system = pop(c, &systems)?;
    let vectors = attr::call(c, &system, "base_vectors", vec![])?;
    let expr = if c.host.exports_containers() {
        attr::call(c, &expr, "expand", vec![])?
    } else {
        Value::Expr(c.core.expand(&model::node(c, &expr)?)?)
    };
    let mut rows = Vec::new();
    for v2 in iter::items(c, &vectors)? {
        let mut row = Vec::new();
        for v1 in iter::items(c, &vectors)? {
            row.push(rcall(c, expr.clone(), vec![v1, v2.clone()])?);
        }
        rows.push(Value::List(row));
    }
    matrix(c, rows)
}
fn metric_to_christoffel_1st(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let matrix = invoke(c, &TWOFORM_TO_MATRIX, expr.clone())?;
    let symmetric = if c.host.exports_containers() {
        attr::call(c, &matrix, "is_symmetric", vec![])?
    } else {
        c.host.call_operation(
            c,
            crate::find("MatrixBase.is_symmetric").expect("registered N17 operation"),
            vec![matrix.clone()],
        )?
    };
    if !c.truthy(&symmetric)? {
        return Err(Error::InvalidArgument(
            "The two-form representing the metric is not symmetric.".into(),
        )
        .into());
    }
    let system = coordinate(c, expr)?;
    let vectors = attr::call(c, &system, "base_vectors", vec![])?;
    let mut derivatives = Vec::new();
    for vector in iter::items(c, &vectors)? {
        if c.host.exports_containers() {
            derivatives.push(attr::call(c, &matrix, "applyfunc", vec![vector])?);
        } else {
            let snapshot = model::matrix_input(c, &matrix)?;
            let mut rows = Vec::new();
            for row in snapshot.data.chunks(snapshot.cols.max(1)) {
                let mut values = Vec::new();
                for value in row {
                    values.push(rcall(c, vector.clone(), vec![Value::Expr(value.clone())])?);
                }
                rows.push(Value::List(values));
            }
            derivatives.push(self::matrix(c, rows)?);
        }
    }
    let n = dimension(c, &system)?;
    let mut cells = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let x = item(c, get(&derivatives, k)?, &[i, j])?;
                let y = item(c, get(&derivatives, j)?, &[i, k])?;
                let z = item(c, get(&derivatives, i)?, &[j, k])?;
                let sum = binary(c, Arith::Add, &x, &y)?;
                let numerator = binary(c, Arith::Sub, &sum, &z)?;
                cells.push(c.host.div(c.core, &numerator, &Value::int(2))?);
            }
        }
    }
    array(c, vec![n, n, n], cells)
}
/// PRIVATE_FUNCTIONS: MatrixBase.subs applies Basic.subs to each stored entry.
/// Runtime matrices still receive their actual bound subs call.
fn matrix_subs(c: &Ctx<'_>, value: Value, pairs: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, &value, "subs", vec![pairs]);
    }
    let snapshot = model::matrix_input(c, &value)?;
    let mut rows = Vec::new();
    for row in snapshot.data.chunks(snapshot.cols.max(1)) {
        let mut values = Vec::new();
        for entry in row {
            values.push(c.host.call_operation(
                c,
                &super::basic::SUBS,
                vec![Value::Expr(entry.clone()), pairs.clone()],
            )?);
        }
        rows.push(Value::List(values));
    }
    matrix(c, rows)
}
fn metric_to_christoffel_2nd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let first = invoke(c, &METRIC_TO_CHRISTOFFEL_1ST, expr.clone())?;
    let system = coordinate(c, expr.clone())?;
    let n = dimension(c, &system)?;
    let matrix = invoke(c, &TWOFORM_TO_MATRIX, expr)?;
    let fields = set::new(c, set::Flavor::Set)?;
    for value in iter::items(c, &matrix)? {
        let atoms = if c.host.exports_containers() {
            let class = model::resolve(c, "BaseScalarField")?;
            attr::call(c, &value, "atoms", vec![class])?
        } else {
            let values = super::diffgeom21_commutator::atoms(
                c,
                &value,
                bela_diffgeom::Role::BaseScalarField,
                "BaseScalarField",
            )?;
            Value::Shared(set::from_items(c, set::Flavor::Set, values)?.object())
        };
        for value in iter::items(c, &atoms)? {
            set::add(c, &fields, value)?;
        }
    }
    let fields = iter::items(c, &Value::Shared(fields.object()))?;
    let dummies = iter::items(c, &attr::get(c, &system, "symbols")?)?;
    let pairs = Value::List(
        fields
            .iter()
            .cloned()
            .zip(dummies.iter().cloned())
            .map(|(a, b)| Value::Tuple(vec![a, b]))
            .collect(),
    );
    let replaced = matrix_subs(c, matrix, pairs)?;
    let inverse = if c.host.exports_containers() {
        attr::call(c, &replaced, "inv", vec![])?
    } else {
        c.host.call_operation(
            c,
            crate::find("MatrixBase.inv").expect("registered N17 operation"),
            vec![replaced],
        )?
    };
    let reverse = Value::List(
        dummies
            .into_iter()
            .zip(fields)
            .map(|(a, b)| Value::Tuple(vec![a, b]))
            .collect(),
    );
    let inverse = matrix_subs(c, inverse, reverse)?;
    let mut cells = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let adder = super::diffgeom21_lie_derivative::capture(c, "Add")?;
                let mut terms = Vec::new();
                for l in 0..n {
                    terms.push(binary(
                        c,
                        Arith::Mul,
                        &item(c, &inverse, &[i, l])?,
                        &item(c, &first, &[l, j, k])?,
                    )?);
                }
                cells.push(add(c, adder, terms)?);
            }
        }
    }
    array(c, vec![n, n, n], cells)
}
fn metric_to_riemann_components(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let second = invoke(c, &METRIC_TO_CHRISTOFFEL_2ND, expr.clone())?;
    let system = coordinate(c, expr)?;
    let n = dimension(c, &system)?;
    let mut derivatives = Vec::new();
    for i in 0..n {
        c.host.check_runtime_signals()?;
        for j in 0..n {
            for k in 0..n {
                let vectors = attr::call(c, &system, "base_vectors", vec![])?;
                let mut differentiated = Vec::new();
                for vector in iter::items(c, &vectors)? {
                    let value = item(c, &second, &[i, j, k])?;
                    differentiated.push(super::diffgeom21_commutator::call(
                        c,
                        &vector,
                        vec![value],
                    )?);
                }
                derivatives.push(differentiated);
            }
        }
    }
    // Source finishes every derivative difference before any product term.
    let mut differences = Vec::new();
    for rho in 0..n {
        for sig in 0..n {
            for mu in 0..n {
                for nu in 0..n {
                    let a = get(get(&derivatives, (rho * n + sig) * n + nu)?, mu)?;
                    let b = get(get(&derivatives, (rho * n + sig) * n + mu)?, nu)?;
                    differences.push(binary(c, Arith::Sub, a, b)?);
                }
            }
        }
    }
    let mut products = Vec::new();
    for rho in 0..n {
        c.host.check_runtime_signals()?;
        for sig in 0..n {
            for mu in 0..n {
                for nu in 0..n {
                    let adder = super::diffgeom21_lie_derivative::capture(c, "Add")?;
                    let mut terms = Vec::new();
                    for l in 0..n {
                        let p = binary(
                            c,
                            Arith::Mul,
                            &item(c, &second, &[rho, l, mu])?,
                            &item(c, &second, &[l, sig, nu])?,
                        )?;
                        let q = binary(
                            c,
                            Arith::Mul,
                            &item(c, &second, &[rho, l, nu])?,
                            &item(c, &second, &[l, sig, mu])?,
                        )?;
                        terms.push(binary(c, Arith::Sub, &p, &q)?);
                    }
                    products.push(add(c, adder, terms)?);
                }
            }
        }
    }
    let mut cells = Vec::new();
    for (a, b) in differences.iter().zip(&products) {
        cells.push(binary(c, Arith::Add, a, b)?);
    }
    array(c, vec![n, n, n, n], cells)
}
fn metric_to_ricci_components(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let riemann = invoke(c, &METRIC_TO_RIEMANN_COMPONENTS, expr.clone())?;
    let system = coordinate(c, expr)?;
    let n = dimension(c, &system)?;
    let mut cells = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let adder = super::diffgeom21_lie_derivative::capture(c, "Add")?;
            let mut terms = Vec::new();
            for k in 0..n {
                terms.push(item(c, &riemann, &[k, i, k, j])?);
            }
            cells.push(add(c, adder, terms)?);
        }
    }
    array(c, vec![n, n], cells)
}
crate::register_ops! {
    TWOFORM_TO_MATRIX, METRIC_TO_CHRISTOFFEL_1ST, METRIC_TO_CHRISTOFFEL_2ND,
    METRIC_TO_RIEMANN_COMPONENTS, METRIC_TO_RICCI_COMPONENTS,
}
