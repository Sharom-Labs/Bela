//! Frame angular relations and live coordinate-map caches.
use super::{
    check_frame, check_vector,
    kinematics::{SourceKin, item, vector},
};
use crate::object::{attr, base, callable, dict, iter, slot};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::matrix_node;
use bela_physics::vector::kinematics;

pub static FU: Op = Op::function(
    "_slim_ph4_fu",
    "sympy.physics.vector.functions._slim_ph4_fu",
    &[
        pos("captures", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let argument = item(c, &Value::Tuple(a.varargs.clone()), 0)?;
        let function = base::global_value(c, "sympy", "trigsimp", Value::Builtin("trigsimp"))?;
        base::construct(
            c,
            &function,
            vec![argument],
            vec![("method".into(), Value::str("fu"))],
        )
    },
)
.borrow_objects();

pub fn fu_matrix(c: &Ctx<'_>, matrix: &Value) -> Result<Value> {
    let function = callable::function(callable::Function {
        op: &FU,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "fu",
        qualname: "fu_matrix.<locals>.fu",
        module: "sympy_bela.physics.vector.functions",
    });
    attr::call(c, matrix, "applyfunc", vec![function])
}

pub static VARIABLE_MAP: Op = Op::method(
    "ReferenceFrame.variable_map",
    "sympy.physics.vector.frame.ReferenceFrame.variable_map",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let other = a.value(1);
        check_frame(c, &other)?;
        let class = match c
            .host
            .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
        {
            Some(class) => class,
            None => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        };
        let simp = attr::get(c, &class, "simp")?;
        let key = Value::Tuple(vec![other.clone(), simp.clone()]);
        let cache = attr::get(c, &this, "_var_dict")?;
        if slot::contains(c, &cache, &key)? {
            return slot::get_item(c, &cache, &key);
        }
        let dcm = attr::call(c, &this, "dcm", vec![other.clone()])?;
        let constructor = base::global_value(
            c,
            "sympy",
            "ImmutableMatrix",
            Value::Builtin("_physics_coordinate_column"),
        )?;
        let variables = attr::get(c, &other, "varlist")?;
        let column = if matches!(constructor, Value::Builtin("_physics_coordinate_column")) {
            let values = iter::items(c, &variables)?
                .iter()
                .map(|v| c.convert(v))
                .collect::<Result<Vec<_>>>()?;
            Value::Expr(matrix_node::new(c.core, values.len(), 1, values)?)
        } else {
            base::construct(c, &constructor, vec![variables], vec![])?
        };
        let mut matrix = raw_ops::binary(c, Arith::Mul, &dcm, &column)?;
        if c.truthy(&simp)? {
            matrix = fu_matrix(c, &matrix)?;
        }
        let mapping = Value::Shared(dict::new(dict::Flavor::Dict).object());
        for i in 0..3 {
            let coordinate = item(c, &attr::get(c, &this, "varlist")?, i)?;
            slot::set_item(c, &mapping, coordinate, item(c, &matrix, i)?)?;
        }
        slot::set_item(c, &cache, key, mapping.clone())?;
        Ok(mapping)
    },
)
.source_frame();

fn set(c: &Ctx<'_>, a: &Args, acceleration: bool) -> Result<Value> {
    let value = a.value(2);
    let value = if c.host.eq(&value, &Value::int(0))? {
        vector(c, Value::int(0))?
    } else {
        value
    };
    check_vector(c, &value)?;
    let other = a.value(1);
    check_frame(c, &other)?;
    kinematics::set_ang(
        &mut SourceKin { c },
        &a.value(0),
        &other,
        value,
        acceleration,
    )?;
    Ok(Value::None)
}

macro_rules! setter {
    ($id:ident,$name:literal,$qualified:literal,$acceleration:expr) => {
        pub static $id: Op = Op::method(
            $name,
            $qualified,
            "ReferenceFrame",
            &[
                pos("self", Ty::Any),
                pos("otherframe", Ty::Any),
                pos("value", Ty::Any),
            ],
            Ty::Any,
            |c, a| set(c, a, $acceleration),
        )
        .source_frame();
    };
}
setter!(
    SET_VEL,
    "ReferenceFrame.set_ang_vel",
    "sympy.physics.vector.frame.ReferenceFrame.set_ang_vel",
    false
);
setter!(
    SET_ACC,
    "ReferenceFrame.set_ang_acc",
    "sympy.physics.vector.frame.ReferenceFrame.set_ang_acc",
    true
);

pub static VEL: Op = Op::method(
    "ReferenceFrame.ang_vel_in",
    "sympy.physics.vector.frame.ReferenceFrame.ang_vel_in",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| {
        let other = a.value(1);
        check_frame(c, &other)?;
        kinematics::ang_vel_in(&mut SourceKin { c }, &a.value(0), &other)
    },
)
.source_frame();

pub static ACC: Op = Op::method(
    "ReferenceFrame.ang_acc_in",
    "sympy.physics.vector.frame.ReferenceFrame.ang_acc_in",
    "ReferenceFrame",
    &[pos("self", Ty::Any), pos("otherframe", Ty::Any)],
    Ty::Any,
    |c, a| {
        let other = a.value(1);
        check_frame(c, &other)?;
        kinematics::ang_acc_in(&mut SourceKin { c }, &a.value(0), &other)
    },
)
.source_frame();

crate::register_ops! { FU,VARIABLE_MAP,SET_VEL,SET_ACC,VEL,ACC, }
