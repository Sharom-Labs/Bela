//! Base covariant differentiation over actual charts, fields and arrays.
use super::{
    diffgeom21_commutator as commutator, diffgeom21_lie_derivative as lie,
    diffgeom21_model as model, diffgeom21_orders as orders,
};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::Error;
use bela_diffgeom::Role;

pub static BASECOVARDERIVATIVEOP_DUNDER_NEW: Op = Op::method(
    "BaseCovarDerivativeOp.__new__",
    "sympy.diffgeom.diffgeom.BaseCovarDerivativeOp.__new__",
    "BaseCovarDerivativeOp",
    &[
        pos("cls", Ty::Any),
        pos("coord_sys", Ty::Any),
        pos("index", Ty::Any),
        pos("christoffel", Ty::Any),
    ],
    Ty::Any,
    basecovarderivativeop_dunder_new,
)
.staticmethod()
.borrow_objects();
pub static BASECOVARDERIVATIVEOP_DUNDER_CALL: Op = Op::method(
    "BaseCovarDerivativeOp.__call__",
    "sympy.diffgeom.diffgeom.BaseCovarDerivativeOp.__call__",
    "BaseCovarDerivativeOp",
    &[pos("self", Ty::Any), pos("field", Ty::Any)],
    Ty::Any,
    basecovarderivativeop_dunder_call,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: rectangular nested storage capture, not a tagged record.
fn nested(c: &Ctx<'_>, value: &Value, cells: &mut Vec<Value>) -> Result<Vec<usize>> {
    let sequence = matches!(value, Value::List(_) | Value::Tuple(_) | Value::Dict(_))
        || crate::object::list::of(value).is_some()
        || crate::object::dict::of(value).is_some()
        || matches!(value,Value::Expr(e) if matches!(e.node(),bela_core::Node::Compound(bela_core::Compound::Tuple, _)));
    if !sequence {
        cells.push(value.clone());
        return Ok(vec![]);
    }
    let values = iter::items(c, value)?;
    let mut shape = vec![values.len()];
    let mut trailing = None;
    for value in values {
        let current = nested(c, &value, cells)?;
        if trailing
            .as_ref()
            .is_some_and(|previous| previous != &current)
        {
            return Err(
                Error::InvalidArgument("could not determine shape unambiguously".into()).into(),
            );
        }
        trailing = Some(current);
    }
    shape.extend(trailing.unwrap_or_default());
    Ok(shape)
}
/// PRIVATE_FUNCTIONS: genuine immutable dense conversion, retaining raw cells.
pub fn immutable_array(c: &Ctx<'_>, input: Value) -> Result<Value> {
    base::call_global(
        c,
        model::MODULE,
        "ImmutableDenseNDimArray",
        vec![input],
        vec![],
        |c, args| {
            let mut cells = Vec::new();
            if args[0].is_none() {
                return Err(Error::InvalidArgument(
                    "arrays without shape need one scalar value".into(),
                )
                .into());
            }
            let shape = if crate::owner::boolean_host(c.host, "matrix.is-base", &args[0]) {
                let matrix = model::matrix_input(c, &args[0])?;
                cells.extend(matrix.data.into_iter().map(Value::Expr));
                vec![matrix.rows, matrix.cols]
            } else if let Ok(crate::payload::Attempt::Handled(Value::Tuple(mut fields))) =
                crate::payload::request(c,"tensor.array.snapshot_cells",&args[0],&[])
            {
                let Value::List(values)=fields.pop().expect("array cells field") else { unreachable!("array cells codec") };
                let Value::Tuple(shape)=fields.pop().expect("array shape field") else { unreachable!("array shape codec") };
                cells.extend(values);
                shape.iter().map(|n| usize::try_from(c.index_big(n,"array dimension")?)
                    .map_err(|_| Error::Overflow("array dimension is too large".into()).into()))
                    .collect::<Result<Vec<_>>>()?
            } else {
                nested(c, &args[0], &mut cells)?
            };
            let shape=Value::Tuple(shape.into_iter().map(|n|Value::int_u64(n as u64)).collect());
            match crate::payload::request(c,"tensor.array.immutable_dense_cells",&Value::List(cells),&[shape])? {
                crate::payload::Attempt::Handled(value) => Ok(value),
                crate::payload::Attempt::Declined => Err(Error::Type("array cells codec declined".into()).into()),
            }
        },
    )
}
/// PRIVATE_FUNCTIONS: ordered substitution uses the actual source method.
pub fn subs(c: &Ctx<'_>, value: Value, from: &[Value], to: &[Value]) -> Result<Value> {
    let pairs = Value::List(
        from.iter()
            .cloned()
            .zip(to.iter().cloned())
            .map(|(a, b)| Value::Tuple(vec![a, b]))
            .collect(),
    );
    if c.host.exports_containers() {
        attr::call(c, &value, "subs", vec![pairs])
    } else {
        c.host
            .call_operation(c, &super::basic::SUBS, vec![value, pairs])
    }
}
fn basecovarderivativeop_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let index = model::sympified_argument(c, &a.value(2))?;
    let christoffel = immutable_array(c, a.value(3))?;
    let system = a.value(1);
    let owner = model::make(
        c,
        Role::BaseCovarDerivativeOp,
        a.value(0),
        vec![system.clone(), index.clone(), christoffel.clone()],
    )?;
    attr::set(c, &owner, "_coord_sys", system)?;
    attr::set(c, &owner, "_index", index)?;
    attr::set(c, &owner, "_christoffel", christoffel)?;
    Ok(owner)
}
fn basecovarderivativeop_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let field = a.value(1);
    let order = orders::call(c, false, vec![field.clone()])?;
    if c.truthy(&c.host.rich_compare("!=", &order, &Value::int(0))?)? {
        return Err(Error::NotImplemented(String::new()).into());
    }
    let system = attr::get(c, &owner, "_coord_sys")?;
    let field = base::call_helper(
        c,
        model::MODULE,
        "vectors_in_basis",
        vec![field, system],
        |c, args| {
            c.host
                .call_operation(c, &super::diffgeom21_vectors::VECTORS_IN_BASIS, args)
        },
    )?;
    let system = attr::get(c, &owner, "_coord_sys")?;
    let index = attr::get(c, &owner, "_index")?;
    let vector = attr::call(c, &system, "base_vector", vec![index])?;
    let system = attr::get(c, &owner, "_coord_sys")?;
    let index = attr::get(c, &owner, "_index")?;
    let scalar = attr::call(c, &system, "coord_function", vec![index])?;
    let vectors = commutator::atoms(c, &field, Role::BaseVectorField, "BaseVectorField")?;
    let mut functions = Vec::new();
    for i in 0..vectors.len() {
        let function = base::call_global(
            c,
            model::MODULE,
            "Function",
            vec![Value::str(&format!("_#_{i}"))],
            vec![],
            |c, args| {
                let name = c.host.to_str(&args[0])?;
                Ok(Value::Function(bela_core::raw::FunctionRef::Head(
                    bela_core::function::FunctionHead::undefined(&name, &[])?,
                )))
            },
        )?;
        functions.push(commutator::call(c, &function, vec![scalar.clone()])?);
    }
    let substituted = subs(c, field, &vectors, &functions)?;
    let differentiated = commutator::call(c, &vector, vec![substituted])?;
    let differentiated = subs(c, differentiated, &functions, &vectors)?;
    let mut derivatives = Vec::new();
    for v in &vectors {
        let add = lie::capture(c, "Add")?;
        let chart = attr::get(c, v, "_coord_sys")?;
        let dim = c.host.index_integer(&attr::get(c, &chart, "dim")?)?;
        let mut k = bela_core::Integer::from(0);
        let mut terms = Vec::new();
        while k < dim {
            c.host.check_runtime_signals()?;
            let christoffel = attr::get(c, &owner, "_christoffel")?;
            let index = attr::get(c, &vector, "_index")?;
            let v_index = attr::get(c, v, "_index")?;
            let coefficient = slot::get_item(
                c,
                &christoffel,
                &Value::Tuple(vec![Value::Int(k.clone()), index, v_index]),
            )?;
            let chart = attr::get(c, v, "_coord_sys")?;
            let base = attr::call(c, &chart, "base_vector", vec![Value::Int(k.clone())])?;
            terms.push(model::binary(c, Arith::Mul, &coefficient, &base)?);
            k = k.add(&bela_core::Integer::from(1));
        }
        derivatives.push(lie::nary(c, add, false, terms)?);
    }
    let mut to_substitute = Vec::new();
    for function in &functions {
        to_substitute.push(commutator::call(c, &vector, vec![function.clone()])?);
    }
    let result = subs(c, differentiated, &to_substitute, &derivatives)?;
    let result = subs(c, result, &functions, &vectors)?;
    if c.host.exports_containers() {
        attr::call(c, &result, "doit", vec![])
    } else {
        Ok(Value::Expr(c.core.doit(&model::node(c, &result)?)?))
    }
}
crate::register_ops! { BASECOVARDERIVATIVEOP_DUNDER_NEW, BASECOVARDERIVATIVEOP_DUNDER_CALL }
