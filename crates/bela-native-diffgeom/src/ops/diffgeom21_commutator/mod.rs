//! Source commutator construction and application over retained vectors.
use super::{diffgeom21_model as model, diffgeom21_orders as orders};
use crate::object::{attr, base, class, dict, instance, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::Error;
use bela_diffgeom::Role;

pub static COMMUTATOR_DUNDER_NEW: Op = Op::method(
    "Commutator.__new__",
    "sympy.diffgeom.diffgeom.Commutator.__new__",
    "Commutator",
    &[pos("cls", Ty::Any), pos("v1", Ty::Any), pos("v2", Ty::Any)],
    Ty::Any,
    commutator_dunder_new,
)
.staticmethod()
.borrow_objects();
pub static COMMUTATOR_DUNDER_CALL: Op = Op::method(
    "Commutator.__call__",
    "sympy.diffgeom.diffgeom.Commutator.__call__",
    "Commutator",
    &[pos("self", Ty::Any), pos("scalar_field", Ty::Any)],
    Ty::Any,
    commutator_dunder_call,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: runtime atoms keep caller objects; native atoms use Rust.
pub fn atoms(c: &Ctx<'_>, value: &Value, role: Role, name: &str) -> Result<Vec<Value>> {
    if c.host.exports_containers()
        || (crate::object::instance::basic(value).is_none() && c.host.basic_expr(value)?.is_none())
    {
        let class = model::resolve(c, name)?;
        return iter::items(c, &attr::call(c, value, "atoms", vec![class])?);
    }
    let node = model::node(c, value)?;
    Ok(
        bela_core::traverse::post_order(std::slice::from_ref(&node))
            .into_iter()
            .filter(|node| model::role(node) == Some(role))
            .map(Value::Expr)
            .collect(),
    )
}
/// PRIVATE_FUNCTIONS: invoke an actual field, never its rcall override.
pub fn call(c: &Ctx<'_>, field: &Value, arguments: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_object(field, arguments);
    }
    if let Some(result) = crate::object::callable::call(c, field, &arguments, &[]) {
        return result;
    }
    if let Some(spec) = crate::context::native_node_class(field)
        && let Some(op) = crate::object::class::find_method(spec, "__call__")
    {
        return c.host.call_operation(
            c,
            op,
            std::iter::once(field.clone()).chain(arguments).collect(),
        );
    }
    c.host.call_object(field, arguments)
}
/// PRIVATE_FUNCTIONS: source vector predicate preserves short-circuit order.
pub fn vector(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let order = orders::call(c, true, vec![value.clone()])?;
    Ok(
        !c.truthy(&c.host.rich_compare("!=", &order, &Value::int(1))?)?
            && !c.truthy(&orders::call(c, false, vec![value.clone()])?)?,
    )
}
/// PRIVATE_FUNCTIONS: native Expr owners inherit the shared Expr operation
/// even without an explicit Expr shape. Real instance/class members and hosted
/// views retain ordinary descriptor lookup, including caller exceptions.
fn expr_method(
    c: &Ctx<'_>,
    value: &Value,
    name: &str,
    op: &'static Op,
    arguments: Vec<Value>,
) -> Result<Value> {
    let expression = instance::basic(value)
        .map(|(_, node)| Value::Expr(node))
        .unwrap_or_else(|| value.clone());
    if !c.host.exports_containers()
        && c.host
            .instance_of(&expression, &Value::Class("Expr".into()))?
    {
        let overridden = if let Some(state) = instance::of(value) {
            match instance::split(&state)? {
                instance::Split::Hosted(_) => true,
                instance::Split::Native(_, spec, fields) => {
                    class::first_entry(spec, name).is_some()
                        || (instance::has_dict(spec)
                            && dict::contains(c, &fields, &Value::str(name))?)
                }
            }
        } else {
            false
        };
        if !overridden {
            return attr::invoke(c, op, value.clone(), arguments);
        }
    }
    attr::call(c, value, name, arguments)
}

fn commutator_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v1 = a.value(1);
    let v2 = a.value(2);
    for v in [&v1, &v2] {
        if c.truthy(&orders::call(c, false, vec![v.clone()])?)?
            || c.truthy(&c.host.rich_compare(
                "!=",
                &orders::call(c, true, vec![v.clone()])?,
                &Value::int(1),
            )?)?
        {
            return Err(Error::InvalidArgument(
                "Only commutators of vector fields are supported.".into(),
            )
            .into());
        }
    }
    if c.truthy(&c.host.rich_compare("==", &v1, &v2)?)? {
        return Ok(Value::Expr(c.core.integer(0)));
    }
    let mut coordinate_sets = Vec::new();
    for v in [&v1, &v2] {
        let coords = base::call_helper(
            c,
            model::MODULE,
            "_find_coords",
            vec![v.clone()],
            |c, args| {
                c.host
                    .call_operation(c, &super::diffgeom21_find_coords::FIND_COORDS, args)
            },
        )?;
        coordinate_sets.push(coords);
    }
    let systems = set::new(c, set::Flavor::Set)?;
    for coords in coordinate_sets {
        for system in iter::items(c, &coords)? {
            set::add(c, &systems, system)?;
        }
    }
    if set::len(c, &systems)? == 1 {
        let class = model::resolve(c, "BaseVectorField")?;
        if c.host.instance_of(&v1, &class)? && c.host.instance_of(&v2, &class)? {
            return Ok(Value::Expr(c.core.integer(0)));
        }
        let bases1 = atoms(c, &v1, Role::BaseVectorField, "BaseVectorField")?;
        let bases2 = atoms(c, &v2, Role::BaseVectorField, "BaseVectorField")?;
        let mut coefficients1 = Vec::new();
        let mut coefficients2 = Vec::new();
        for base in &bases1 {
            let expanded = expr_method(c, &v1, "expand", &super::expand::EXPR_EXPAND, vec![])?;
            coefficients1.push(expr_method(
                c,
                &expanded,
                "coeff",
                &super::expr_coeff::EXPR_COEFF,
                vec![base.clone()],
            )?);
        }
        for base in &bases2 {
            let expanded = expr_method(c, &v2, "expand", &super::expand::EXPR_EXPAND, vec![])?;
            coefficients2.push(expr_method(
                c,
                &expanded,
                "coeff",
                &super::expr_coeff::EXPR_COEFF,
                vec![base.clone()],
            )?);
        }
        let mut result = Value::int(0);
        for (c1, b1) in coefficients1.iter().zip(&bases1) {
            for (c2, b2) in coefficients2.iter().zip(&bases2) {
                let d2 = call(c, b1, vec![c2.clone()])?;
                let left = model::binary(c, Arith::Mul, c1, &d2)?;
                let left = model::binary(c, Arith::Mul, &left, b2)?;
                let d1 = call(c, b2, vec![c1.clone()])?;
                let right = model::binary(c, Arith::Mul, c2, &d1)?;
                let right = model::binary(c, Arith::Mul, &right, b1)?;
                let difference = model::binary(c, Arith::Sub, &left, &right)?;
                result = model::binary(c, Arith::Add, &result, &difference)?;
            }
        }
        return Ok(result);
    }
    let owner = model::make(
        c,
        Role::Commutator,
        a.value(0),
        vec![v1.clone(), v2.clone()],
    )?;
    attr::set(c, &owner, "_v1", v1)?;
    attr::set(c, &owner, "_v2", v2)?;
    Ok(owner)
}
fn commutator_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v1 = attr::get(c, &a.value(0), "v1")?;
    let v2 = attr::get(c, &a.value(0), "v2")?;
    let v2f = call(c, &v2, vec![a.value(1)])?;
    let left = call(c, &v1, vec![v2f])?;
    let v1f = call(c, &v1, vec![a.value(1)])?;
    let right = call(c, &v2, vec![v1f])?;
    model::binary(c, Arith::Sub, &left, &right)
}
crate::register_ops! { COMMUTATOR_DUNDER_NEW, COMMUTATOR_DUNDER_CALL }
