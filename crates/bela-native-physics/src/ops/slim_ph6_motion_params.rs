//! Vector motion integration with the source boundary-condition order.
use crate::object::{attr, base, slot};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, Result, Value, raw_ops};
fn function(
    c: &Ctx<'_>,
    name: &'static str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.vector.functions",
        name,
        Value::Builtin(match name {
            "express" => "_slim_ph6_vector_express",
            "time_derivative" => "_slim_ph6_vector_time",
            _ => unreachable!("motion source function"),
        }),
    )?;
    base::construct(c, &f, args, kwargs)
}
fn zero_vector(c: &Ctx<'_>) -> Result<Value> {
    let cls = base::global_value(
        c,
        "sympy.physics.vector",
        "Vector",
        Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
    )?;
    base::construct(c, &cls, vec![Value::int(0)], vec![])
}
fn process(
    c: &Ctx<'_>,
    differential: &Value,
    condition: &Value,
    variable: &Value,
    ordinate: &Value,
    frame: &Value,
) -> Result<Value> {
    let condition = if !raw_ops::equal_objects(c, condition, &Value::int(0))? {
        function(
            c,
            "express",
            vec![condition.clone(), frame.clone()],
            vec![("variables".into(), Value::Bool(true))],
        )?
    } else {
        condition.clone()
    };
    if raw_ops::equal_objects(c, differential, &zero_vector(c)?)? {
        return Ok(Value::Tuple(vec![Value::int(0), Value::int(0), condition]));
    }
    let expressed = function(
        c,
        "express",
        vec![differential.clone(), frame.clone()],
        vec![],
    )?;
    let derivative = function(
        c,
        "time_derivative",
        vec![differential.clone(), frame.clone()],
        vec![],
    )?;
    let mut integral = zero_vector(c)?;
    let it = c.host.iterator(frame)?;
    while let Some(axis) = c.host.next_object(&it)? {
        let f = attr::call(c, &expressed, "dot", vec![axis.clone()])?;
        let subs = new_dict(c)?;
        slot::set_item(c, &subs, variable.clone(), ordinate.clone())?;
        let boundary = attr::call(
            c,
            &attr::call(c, &axis, "dot", vec![condition.clone()])?,
            "subs",
            vec![subs],
        )?;
        let integrate = base::global_value(c, "sympy", "integrate", Value::Builtin("integrate"))?;
        let integrated = base::construct(
            c,
            &integrate,
            vec![
                f,
                Value::Tuple(vec![variable.clone(), ordinate.clone(), variable.clone()]),
            ],
            vec![],
        )?;
        let term = raw_ops::binary(
            c,
            Arith::Mul,
            &raw_ops::binary(c, Arith::Add, &integrated, &boundary)?,
            &axis,
        )?;
        integral = raw_ops::binary(c, Arith::Add, &integral, &term)?;
    }
    Ok(Value::Tuple(vec![
        derivative,
        differential.clone(),
        integral,
    ]))
}
fn motion(c: &Ctx<'_>, frame: &Value, kwargs: &Value) -> Result<Value> {
    crate::ops::physics_vector_records::check_frame(c, frame)?;
    let mode = if slot::contains(c, kwargs, &Value::str("acceleration"))? {
        2
    } else if slot::contains(c, kwargs, &Value::str("velocity"))? {
        1
    } else {
        0
    };
    for (i, key) in [
        "acceleration",
        "velocity",
        "position",
        "timevalue",
        "timevalue1",
        "timevalue2",
    ]
    .iter()
    .enumerate()
    {
        if slot::contains(c, kwargs, &Value::str(key))? {
            let v = slot::get_item(c, kwargs, &Value::str(key))?;
            if i < 3 {
                crate::ops::physics_vector_records::check_vector(c, &v)?;
            } else {
                slot::set_item(c, kwargs, Value::str(key), c.sympify(&v)?)?;
            }
        } else {
            let value = if i < 3 {
                zero_vector(c)?
            } else {
                let singleton =
                    base::global_value(c, "sympy", "S", Value::Builtin("_ph6_singletons"))?;
                if matches!(singleton, Value::Builtin("_ph6_singletons")) {
                    Value::Expr(c.core.zero())
                } else {
                    attr::get(c, &singleton, "Zero")?
                }
            };
            slot::set_item(c, kwargs, Value::str(key), value)?;
        }
    }
    let get = |key: &str| slot::get_item(c, kwargs, &Value::str(key));
    let t = time(c)?;
    match mode {
        2 => {
            let vel = item(
                c,
                &process(
                    c,
                    &get("acceleration")?,
                    &get("velocity")?,
                    &t,
                    &get("timevalue2")?,
                    frame,
                )?,
                2,
            )?;
            let pos = item(
                c,
                &process(c, &vel, &get("position")?, &t, &get("timevalue1")?, frame)?,
                2,
            )?;
            Ok(Value::Tuple(vec![get("acceleration")?, vel, pos]))
        }
        1 => process(
            c,
            &get("velocity")?,
            &get("position")?,
            &t,
            &get("timevalue1")?,
            frame,
        ),
        _ => {
            let vel = function(
                c,
                "time_derivative",
                vec![get("position")?, frame.clone()],
                vec![],
            )?;
            let acc = function(
                c,
                "time_derivative",
                vec![vel.clone(), frame.clone()],
                vec![],
            )?;
            Ok(Value::Tuple(vec![acc, vel, get("position")?]))
        }
    }
}
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
// The existing Python functions are signature-only wrappers around PH4's
// shared kernels. Carry those same defaults into the native module binding.
pub static EXPRESS_SOURCE: Op = Op::function(
    "_slim_ph6_vector_express",
    "sympy_bela._sympy_bela._slim_ph6_vector_express",
    &[
        pos("expr", Ty::Any),
        pos("frame", Ty::Any),
        opt("frame2", Ty::Any, Lit::None),
        opt("variables", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        crate::ops::physics_vector_records::vector_functions::express(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            c.host.strict_bool(&a.value(3), "variables")?,
        )
    },
)
.borrow_objects();
pub static TIME_SOURCE: Op = Op::function(
    "_slim_ph6_vector_time",
    "sympy_bela._sympy_bela._slim_ph6_vector_time",
    &[
        pos("expr", Ty::Any),
        pos("frame", Ty::Any),
        opt("order", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    |c, a| {
        crate::ops::physics_vector_records::vector_functions::time(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
        )
    },
)
.borrow_objects();
pub static MOTION: Op = Op::function(
    "get_motion_params",
    "sympy.physics.vector.functions.get_motion_params",
    &[pos("frame", Ty::Any), varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let kw = new_dict(c)?;
        for (k, v) in &a.varkw {
            slot::set_item(c, &kw, Value::str(k), v.clone())?;
        }
        motion(c, &a.value(0), &kw)
    },
)
.borrow_objects();
crate::register_ops! {MOTION,EXPRESS_SOURCE,TIME_SOURCE,}
