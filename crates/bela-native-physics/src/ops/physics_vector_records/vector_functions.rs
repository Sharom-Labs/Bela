//! Frame expression and time differentiation over canonical owners.
use super::{
    check_frame, dyadic_state, frame_queries,
    kinematics::{SourceKin, item},
    vector_native,
};
use crate::object::{attr, base, iter, list};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use num_traits::ToPrimitive;
use bela_core::Error;
use bela_physics::vector::kinematics;

fn vector_class(c: &Ctx<'_>) -> Result<Value> {
    match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => Ok(class),
        None => Ok(Value::ClassIdentity(
            crate::ops::physics_vector_owner108::CLASS.identity(),
        )),
    }
}
fn eq_zero(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", value, &Value::int(0))?)
}
pub fn express(
    c: &Ctx<'_>,
    expr: &Value,
    frame: &Value,
    second: &Value,
    variables: bool,
) -> Result<Value> {
    check_frame(c, frame)?;
    if eq_zero(c, expr)? {
        return Ok(expr.clone());
    }
    let class = vector_class(c)?;
    if c.host.instance_of(expr, &class)? {
        if variables {
            return kinematics::express_vector_variables(&mut SourceKin { c }, expr, frame);
        }
        if let Some(result) = vector_native::express(c, expr, frame)? {
            return Ok(result);
        }
        let mut out = base::construct(
            c,
            &class,
            vec![Value::Shared(list::new(Vec::new()).object())],
            vec![],
        )?;
        let cursor = iter::of(c, &attr::get(c, expr, "args")?)?;
        while let Some(pair) = c.host.next_object(&cursor)? {
            let same = c.truthy(&c.host.rich_compare("==", &item(c, &pair, 1)?, frame)?)?;
            let input = if !same {
                let dcm = attr::call(c, frame, "dcm", vec![item(c, &pair, 1)?])?;
                let mut temp = raw_ops::binary(c, Arith::Mul, &dcm, &item(c, &pair, 0)?)?;
                if c.truthy(&attr::get(c, &class, "simp")?)? {
                    temp = frame_queries::fu_matrix(c, &temp)?;
                }
                Value::Shared(list::new(vec![Value::Tuple(vec![temp, frame.clone()])]).object())
            } else {
                Value::Shared(list::new(vec![pair]).object())
            };
            let term = base::construct(c, &class, vec![input], vec![])?;
            out = raw_ops::binary(c, Arith::Add, &out, &term)?;
        }
        Ok(out)
    } else if c.host.instance_of(expr, &dyadic_state::class(c)?)? {
        let second = if second.is_none() || c.host.same_object(second, &Value::None) {
            frame
        } else {
            second
        };
        check_frame(c, second)?;
        let mut out = dyadic_state::make(c, Value::int(0))?;
        let cursor = iter::of(c, &attr::get(c, expr, "args")?)?;
        while let Some(term) = c.host.next_object(&cursor)? {
            let coefficient = express(c, &item(c, &term, 0)?, frame, &Value::None, variables)?;
            let a = express(c, &item(c, &term, 1)?, frame, &Value::None, variables)?;
            let b = express(c, &item(c, &term, 2)?, second, &Value::None, variables)?;
            let outer = attr::call(c, &a, "outer", vec![b])?;
            let value = raw_ops::binary(c, Arith::Mul, &coefficient, &outer)?;
            out = raw_ops::binary(c, Arith::Add, &out, &value)?;
        }
        Ok(out)
    } else if variables {
        let expr = c.sympify_expr(expr)?;
        Ok(Value::Expr(kinematics::express_scalar(
            &mut SourceKin { c },
            &expr,
            frame,
        )?))
    } else {
        Ok(expr.clone())
    }
}
fn time_symbol(c: &Ctx<'_>) -> Result<Value> {
    let dynamicsymbols = base::global_value(
        c,
        "sympy.physics.vector.functions",
        "dynamicsymbols",
        Value::Builtin("dynamicsymbols"),
    )?;
    if matches!(dynamicsymbols, Value::Builtin("dynamicsymbols")) {
        super::super::physics_vector::time_symbol(c)
    } else {
        attr::get(c, &dynamicsymbols, "_t")
    }
}
pub fn time(c: &Ctx<'_>, expr: &Value, frame: &Value, order: &Value) -> Result<Value> {
    check_frame(c, frame)?;
    if eq_zero(c, order)? {
        return Ok(expr.clone());
    }
    let remainder = raw_ops::remainder(c, order, &Value::int(1))?;
    if !eq_zero(c, &remainder)? || c.truthy(&c.host.rich_compare("<", order, &Value::int(0))?)? {
        return Err(Error::InvalidArgument("Unsupported value of order entered".into()).into());
    }
    if c.host.instance_of(expr, &vector_class(c)?)? {
        let integer = attr::call(c, order, "__int__", vec![])?;
        let integer = c.host.index_integer(&integer)?;
        if integer < bela_core::Integer::from(0) {
            return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
        }
        let n = integer
            .to_big()
            .to_u64()
            .ok_or_else(|| Error::Overflow("int too big to convert".into()))?;
        kinematics::dt(&mut SourceKin { c }, expr, frame, n)
    } else if c.host.instance_of(expr, &dyadic_state::class(c)?)? {
        let t = time_symbol(c)?;
        let mut out = dyadic_state::make(c, Value::int(0))?;
        let cursor = iter::of(c, &attr::get(c, expr, "args")?)?;
        while let Some(term) = c.host.next_object(&cursor)? {
            let coefficient = item(c, &term, 0)?;
            let a = item(c, &term, 1)?;
            let b = item(c, &term, 2)?;
            let derivative = attr::call(c, &coefficient, "diff", vec![t.clone()])?;
            let outer = attr::call(c, &a, "outer", vec![b.clone()])?;
            let value = raw_ops::binary(c, Arith::Mul, &derivative, &outer)?;
            out = raw_ops::binary(c, Arith::Add, &out, &value)?;
            let a_dt = time(c, &a, frame, &Value::int(1))?;
            let outer = attr::call(c, &a_dt, "outer", vec![b.clone()])?;
            let value = raw_ops::binary(c, Arith::Mul, &coefficient, &outer)?;
            out = raw_ops::binary(c, Arith::Add, &out, &value)?;
            let b_dt = time(c, &b, frame, &Value::int(1))?;
            let outer = attr::call(c, &a, "outer", vec![b_dt])?;
            let value = raw_ops::binary(c, Arith::Mul, &coefficient, &outer)?;
            out = raw_ops::binary(c, Arith::Add, &out, &value)?;
        }
        let next = raw_ops::binary(c, Arith::Sub, order, &Value::int(1))?;
        time(c, &out, frame, &next)
    } else if eq_zero(c, expr)? {
        let t = time_symbol(c)?;
        let diff = base::global_value(c, "sympy", "diff", Value::Builtin("diff"))?;
        base::construct(c, &diff, vec![expr.clone(), t, order.clone()], vec![])
    } else {
        let expr = c.sympify_expr(expr)?;
        let order = c.sympify_expr(order)?;
        Ok(Value::Expr(kinematics::dt_scalar(
            &mut SourceKin { c },
            &expr,
            frame,
            &order,
        )?))
    }
}
pub static EXPRESS: Op = Op::function(
    "_slim_ph4_express",
    "sympy_bela._sympy_bela._slim_ph4_express",
    &[
        pos("expr", Ty::Any),
        pos("frame", Ty::Any),
        pos("second", Ty::Any),
        pos("variables", Ty::Any),
    ],
    Ty::Any,
    |c, a| express(c, &a.value(0), &a.value(1), &a.value(2), a.truthy(c, 3)?),
)
.borrow_objects();
pub static TIME: Op = Op::function(
    "_slim_ph4_time",
    "sympy_bela._sympy_bela._slim_ph4_time",
    &[
        pos("expr", Ty::Any),
        pos("frame", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    |c, a| time(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();

pub fn diff(c: &Ctx<'_>, this: &Value, var: &Value, frame: &Value, in_dcm: bool) -> Result<Value> {
    check_frame(c, frame)?;
    let var = c.sympify_expr(var)?;
    kinematics::diff(&mut SourceKin { c }, this, &var, frame, in_dcm)
}
pub static DIFF: Op = Op::function(
    "_slim_ph4_diff",
    "sympy_bela._sympy_bela._slim_ph4_diff",
    &[
        pos("self", Ty::Any),
        pos("var", Ty::Any),
        pos("frame", Ty::Any),
        pos("in_dcm", Ty::Any),
    ],
    Ty::Any,
    |c, a| diff(c, &a.value(0), &a.value(1), &a.value(2), a.truthy(c, 3)?),
)
.borrow_objects();

pub fn product(c: &Ctx<'_>, left: &Value, right: &Value, op: &str) -> Result<Value> {
    let vectors = c.host.module_value(
        "sympy.physics.vector",
        "Vector",
        Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    )?;
    let mut valid = c.host.instance_of(left, &vectors)?;
    if op != "outer" {
        let fallback = if c.host.exports_containers() {
            Value::NotImplemented
        } else {
            Value::ClassIdentity(super::dyadic_state::CLASS.identity())
        };
        let dyadics = c
            .host
            .module_value("sympy.physics.vector", "Dyadic", fallback)?;
        if !matches!(dyadics, Value::NotImplemented) {
            valid |= c.host.instance_of(left, &dyadics)?;
        }
    }
    if !valid {
        return Err(bela_core::Error::Type(
            match op {
                "dot" => "Dot product is between two vectors",
                "cross" => "Cross product is between two vectors",
                _ => "Outer product is between two Vectors",
            }
            .into(),
        )
        .into());
    }
    attr::call(c, left, op, vec![right.clone()])
}
static PRODUCT: Op = Op::function(
    "_slim_ph4_product",
    "sympy_bela._sympy_bela._slim_ph4_product",
    &[
        pos("left", Ty::Any),
        pos("right", Ty::Any),
        pos("op", Ty::Str),
    ],
    Ty::Any,
    |c, a| product(c, &a.value(0), &a.value(1), &c.string(&a.value(2), "op")?),
)
.borrow_objects();

crate::register_ops! { EXPRESS, TIME, DIFF, PRODUCT, VECTOR_EXPRESS, VECTOR_DT, VECTOR_DIFF, DYADIC_EXPRESS, DYADIC_DT, }

pub static VECTOR_EXPRESS: Op = Op::method(
    "PhysicsVector.express",
    "sympy.physics.vector.vector.Vector.express",
    "PhysicsVector",
    &[
        pos("self", Ty::Any),
        pos("otherframe", Ty::Any),
        opt("variables", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| express(c, &a.value(0), &a.value(1), &Value::None, a.truthy(c, 2)?),
)
.source_frame();
pub static VECTOR_DT: Op = Op::method(
    "PhysicsVector.dt",
    "sympy.physics.vector.vector.Vector.dt",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| time(c, &a.value(0), &a.value(1), &Value::int(1)),
)
.source_frame();
pub static VECTOR_DIFF: Op = Op::method(
    "PhysicsVector.diff",
    "sympy.physics.vector.vector.Vector.diff",
    "PhysicsVector",
    &[
        pos("self", Ty::Any),
        pos("var", Ty::Any),
        pos("frame", Ty::Any),
        opt("var_in_dcm", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| diff(c, &a.value(0), &a.value(1), &a.value(2), a.truthy(c, 3)?),
)
.source_frame();
pub static DYADIC_EXPRESS: Op = Op::method(
    "PhysicsDyadic.express",
    "sympy.physics.vector.dyadic.Dyadic.express",
    "PhysicsDyadic",
    &[
        pos("self", Ty::Any),
        pos("frame1", Ty::Any),
        opt("frame2", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| express(c, &a.value(0), &a.value(1), &a.value(2), false),
)
.source_frame();
pub static DYADIC_DT: Op = Op::method(
    "PhysicsDyadic.dt",
    "sympy.physics.vector.dyadic.Dyadic.dt",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| time(c, &a.value(0), &a.value(1), &Value::int(1)),
)
.source_frame();
