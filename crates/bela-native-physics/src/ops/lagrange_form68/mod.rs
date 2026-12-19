//! Lagrange equations through live source protocols and existing matrix kernels.
use crate::object::{attr, base, generator, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use std::sync::Arc;
use bela_core::Error;
use bela_core::matrix_data::Matrix;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::mechanics::lagrange;
use bela_physics::mechanics::linearize;
const HOME: &str = "sympy.physics.mechanics.lagrange";
const FUN: &str = "sympy.physics.mechanics.functions";
fn global(c: &Ctx<'_>, home: &str, name: &str, fallback: Value) -> Result<Value> {
    base::global_value(c, home, name, fallback)
}
/// LOAD_GLOBAL checks the module dictionary before the live builtins namespace.
fn builtin(c: &Ctx<'_>, name: &str, fallback: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(fallback);
    }
    let namespace = c.host.module_value(HOME, "__dict__", Value::None)?;
    let key = Value::str(name);
    if c.host.mapping_contains(&namespace, &key)? {
        return slot::get_item(c, &namespace, &key);
    }
    c.host.module_value("builtins", name, fallback)
}
/// Preserve the source fixed-count unpack, including the one extra probe.
fn pair(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let iterator = c.host.unpack_iterator(value)?;
    let mut values = vec![];
    for got in 0..2 {
        let next = crate::with_iter_host(c.host, || c.host.next_item(&iterator))?;
        let Some(value) = next else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {got})"
            ))
            .into());
        };
        values.push(value);
    }
    if crate::with_iter_host(c.host, || c.host.next_item(&iterator))?.is_some() {
        let name = c.host.type_name(value);
        let message = if name == "list" || name == "tuple" {
            format!(
                "too many values to unpack (expected 2, got {})",
                slot::len(c, value)?
            )
        } else {
            "too many values to unpack (expected 2)".into()
        };
        return Err(Error::InvalidArgument(message).into());
    }
    Ok((values.remove(0), values.remove(0)))
}
fn parser(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let loads = a.value(0);
    let frame = a.value(1);
    let mut velocities = vec![];
    let mut forces = vec![];
    if !c.truthy(&loads)? {
        return Ok(Value::Tuple(vec![
            Value::Tuple(vec![]),
            Value::Tuple(vec![]),
        ]));
    }
    let it = iter::of(c, &loads)?;
    while let Some(item) = crate::with_iter_host(c.host, || c.host.next_item(&it))? {
        let (object, force) = pair(c, &item)?;
        let class = global(
            c,
            FUN,
            "ReferenceFrame",
            Value::Class("sympy.physics.vector.frame.ReferenceFrame".into()),
        )?;
        let velocity = if c.host.instance_of(&object, &class)? {
            attr::call(c, &object, "ang_vel_in", vec![frame.clone()])?
        } else {
            let class = global(
                c,
                FUN,
                "Point",
                Value::Class("sympy.physics.vector.point.Point".into()),
            )?;
            if !c.host.instance_of(&object, &class)? {
                return Err(Error::Type(
                    "First entry in each forcelist pair must be a point or frame.".into(),
                )
                .into());
            }
            attr::call(c, &object, "vel", vec![frame.clone()])?
        };
        velocities.push(velocity);
        forces.push(force);
    }
    if velocities.is_empty() {
        return Err(Error::Index("list index out of range".into()).into());
    }
    Ok(Value::Tuple(vec![
        Value::Tuple(velocities),
        Value::Tuple(forces),
    ]))
}
/// Canonical C matrix snapshots use the existing primitive representation.
fn matrix(value: Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((value, crate::MatrixClass::MutableDense)))
}
fn time(c: &Ctx<'_>) -> Result<Value> {
    let f = global(
        c,
        HOME,
        "dynamicsymbols",
        Value::Builtin("_lagrange_time68"),
    )?;
    if matches!(f, Value::Builtin("_lagrange_time68")) {
        crate::ops::physics_vector::time_symbol(c)
    } else {
        attr::get(c, &f, "_t")
    }
}
fn matrix_len(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    if !c.host.exports_containers() {
        return Ok(c.host.matrix(v)?.data.len());
    }
    slot::len(c, v)
}
fn truth_matrix(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(!c.host.matrix(v)?.data.is_empty());
    }
    c.truthy(v)
}
fn transpose(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(matrix(c.host.matrix(v)?.transpose()));
    }
    attr::get(c, v, "T")
}
fn jacobian(c: &Ctx<'_>, v: &Value, vars: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(matrix(
            c.core
                .matrix_jacobian(&c.host.matrix(v)?, &c.host.matrix(&vars)?)?,
        ));
    }
    attr::call(c, v, "jacobian", vec![vars])
}
/// Capture the matrix method before reading a live generalized-coordinate field.
fn jacobian_field(c: &Ctx<'_>, v: &Value, this: &Value, field: &str) -> Result<Value> {
    let method = if c.host.exports_containers() {
        Some(attr::get(c, v, "jacobian")?)
    } else {
        None
    };
    let vars = attr::get(c, this, field)?;
    if let Some(method) = method {
        return base::construct(c, &method, vec![vars], vec![]);
    }
    jacobian(c, v, vars)
}
fn diff(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let method = if c.host.exports_containers() {
        Some(attr::get(c, v, "diff")?)
    } else {
        None
    };
    let t = time(c)?;
    if let Some(method) = method {
        return base::construct(c, &method, vec![t], vec![]);
    }
    Ok(matrix(lagrange::matrix_diff(
        c.core,
        &c.host.matrix(v)?,
        &c.sympify_expr(&t)?,
    )?))
}
fn negate(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(matrix(c.core.matrix_neg(&c.host.matrix(v)?)));
    }
    raw_ops::negate(c, v)
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let (left, right) = (c.host.matrix(a)?, c.host.matrix(b)?);
        return Ok(matrix(match op {
            Arith::Mul => linearize::mul(c.core, &left, &right)?,
            Arith::Sub => linearize::sub(c.core, &left, &right)?,
            _ => unreachable!("Lagrange matrix operation"),
        }));
    }
    raw_ops::binary(c, op, a, b)
}
fn zeros(c: &Ctx<'_>, n: usize) -> Result<Value> {
    let f = global(c, HOME, "zeros", Value::Builtin("_lagrange_zeros68"))?;
    if matches!(f, Value::Builtin("_lagrange_zeros68")) {
        return Ok(matrix(Matrix::zeros(c.core, n, 1)));
    }
    base::construct(c, &f, vec![Value::int(n as i64), Value::int(1)], vec![])
}
fn subs(c: &Ctx<'_>, v: &Value, zero: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        let Value::Dict(pairs) = zero else {
            unreachable!("native qdd-zero mapping")
        };
        let keys = pairs
            .iter()
            .map(|(k, _)| c.sympify_expr(k))
            .collect::<Result<Vec<_>>>()?;
        return Ok(matrix(lagrange::matrix_subs_zero(
            c.core,
            &c.host.matrix(v)?,
            &keys,
        )?));
    }
    attr::call(c, v, "subs", vec![zero.clone()])
}
fn form(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let qds = attr::get(c, &this, "_qdots")?;
    let zero = if c.host.exports_containers() {
        let dict = builtin(c, "dict", Value::Class("dict".into()))?;
        let fromkeys = attr::get(c, &dict, "fromkeys")?;
        let qdds = attr::get(c, &this, "_qdoubledots")?;
        base::construct(c, &fromkeys, vec![qdds, Value::int(0)], vec![])?
    } else {
        let qdds = c.host.matrix(&attr::get(c, &this, "_qdoubledots")?)?;
        Value::Dict(
            qdds.data
                .iter()
                .cloned()
                .map(|e| (Value::Expr(e), Value::int(0)))
                .collect(),
        )
    };
    let n = matrix_len(c, &attr::get(c, &this, "q")?)?;
    let l = attr::get(c, &this, "_L")?;
    let term1 = jacobian(c, &l, qds.clone())?;
    attr::set(c, &this, "_term1", term1)?;
    let term1 = attr::get(c, &this, "_term1")?;
    let term1 = diff(c, &term1)?;
    let term1 = transpose(c, &term1)?;
    attr::set(c, &this, "_term1", term1)?;
    let l = attr::get(c, &this, "_L")?;
    let term2 = transpose(c, &jacobian_field(c, &l, &this, "q")?)?;
    attr::set(c, &this, "_term2", term2)?;
    if truth_matrix(c, &attr::get(c, &this, "coneqs")?)? {
        let coneqs = attr::get(c, &this, "coneqs")?;
        let count = matrix_len(c, &coneqs)?;
        let ctor = global(c, HOME, "Matrix", Value::Builtin("_lagrange_matrix68"))?;
        let symbols = global(c, HOME, "dynamicsymbols", Value::Builtin("dynamicsymbols"))?;
        let lams = base::construct(
            c,
            &symbols,
            vec![Value::str(&format!("lam1:{}", count + 1))],
            vec![],
        )?;
        let lams = if matches!(ctor, Value::Builtin("_lagrange_matrix68")) {
            let values = crate::context::readers::list(c, &lams)?;
            let entries = values
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            matrix(Matrix::new(entries.len(), 1, entries))
        } else {
            base::construct(c, &ctor, vec![lams], vec![])?
        };
        attr::set(c, &this, "lam_vec", lams)?;
        let coeffs = negate(c, &jacobian(c, &coneqs, qds.clone())?)?;
        attr::set(c, &this, "lam_coeffs", coeffs)?;
        let coeffs = transpose(c, &attr::get(c, &this, "lam_coeffs")?)?;
        let term3 = binary(c, Arith::Mul, &coeffs, &attr::get(c, &this, "lam_vec")?)?;
        attr::set(c, &this, "_term3", term3)?;
        let dcon = diff(c, &coneqs)?;
        attr::set(
            c,
            &this,
            "_m_cd",
            jacobian_field(c, &dcon, &this, "_qdoubledots")?,
        )?;
        attr::set(c, &this, "_f_cd", negate(c, &subs(c, &dcon, &zero)?)?)?;
    } else {
        attr::set(c, &this, "_term3", zeros(c, n)?)?;
    }
    let loads = attr::get(c, &this, "forcelist")?;
    if c.truthy(&loads)? {
        let frame = attr::get(c, &this, "inertial")?;
        attr::set(c, &this, "_term4", zeros(c, n)?)?;
        let it = iter::of(c, &qds)?;
        // Source generators close over the loop's qd cell, not a snapshot.
        let qd_cell = Value::Shared(crate::object::list::new(vec![Value::None]).object());
        let mut i = 0;
        while let Some(qd) = crate::with_iter_host(c.host, || c.host.next_item(&it))? {
            slot::set_item(c, &qd_cell, Value::int(0), qd)?;
            let zip = builtin(c, "zip", Value::Class("zip".into()))?;
            let parser = global(c, HOME, "_f_list_parser", Value::Builtin("_f_list_parser"))?;
            let loads = attr::get(c, &this, "forcelist")?;
            let parsed = base::construct(c, &parser, vec![loads, frame.clone()], vec![])?;
            let args = crate::context::readers::list(c, &parsed)?;
            let zipped = base::construct(c, &zip, args, vec![])?;
            let sum = builtin(c, "sum", Value::Builtin("sum"))?;
            let zipped = iter::of(c, &zipped)?;
            let generator =
                generator::generator(vec![zipped, qd_cell.clone(), frame.clone()], |c, locals| {
                    let item = crate::with_iter_host(c.host, || c.host.next_item(&locals[0]))?;
                    let Some(item) = item else { return Ok(None) };
                    let (v, f) = pair(c, &item)?;
                    let derivative = attr::call(
                        c,
                        &v,
                        "diff",
                        vec![
                            slot::get_item(c, &locals[1], &Value::int(0))?,
                            locals[2].clone(),
                        ],
                    )?;
                    Ok(Some(attr::call(c, &derivative, "dot", vec![f])?))
                });
            let value = base::construct(c, &sum, vec![generator], vec![])?;
            let term4 = attr::get(c, &this, "_term4")?;
            slot::set_item(c, &term4, Value::int(i), value)?;
            i += 1;
        }
    } else {
        attr::set(c, &this, "_term4", zeros(c, n)?)?;
    }
    let term1 = attr::get(c, &this, "_term1")?;
    let term2 = attr::get(c, &this, "_term2")?;
    let without = binary(c, Arith::Sub, &term1, &term2)?;
    let without = binary(c, Arith::Sub, &without, &attr::get(c, &this, "_term4")?)?;
    attr::set(
        c,
        &this,
        "_m_d",
        jacobian_field(c, &without, &this, "_qdoubledots")?,
    )?;
    attr::set(c, &this, "_f_d", negate(c, &subs(c, &without, &zero)?)?)?;
    let eom = binary(c, Arith::Sub, &without, &attr::get(c, &this, "_term3")?)?;
    attr::set(c, &this, "eom", eom)?;
    attr::get(c, &this, "eom")
}
pub static F_LIST_PARSER: Op = Op::function(
    "_f_list_parser",
    "sympy.physics.mechanics.functions._f_list_parser",
    &[pos("fl", Ty::Any), pos("ref_frame", Ty::Any)],
    Ty::Any,
    parser,
)
.borrow_objects();
pub static FORM: Op = Op::method(
    "LagrangesMethod.form_lagranges_equations",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.form_lagranges_equations",
    "LagrangesMethod",
    &[pos("self", Ty::Any)],
    Ty::Any,
    form,
)
.borrow_objects();
crate::register_ops! {F_LIST_PARSER,FORM}
