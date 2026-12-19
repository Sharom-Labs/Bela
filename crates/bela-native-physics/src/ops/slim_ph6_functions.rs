//! Source system momentum/energy sums and mechanics solver dispatch.
use crate::object::{attr, base};
use crate::ops::slim_ph6_util::*;
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn class(c: &Ctx<'_>, name: &str, module: &str) -> Result<Value> {
    let default = match name {
        "Point" => Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
        "ReferenceFrame" => {
            Value::ClassIdentity(crate::ops::physics_vector_records::frame::CLASS.identity())
        }
        "Vector" => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        _ => Value::Class(name.into()),
    };
    base::global_value(c, module, name, default)
}
fn check_body(c: &Ctx<'_>, body: &Value) -> Result<()> {
    let p = class(c, "Particle", "sympy.physics.mechanics.particle")?;
    let r = class(c, "RigidBody", "sympy.physics.mechanics.rigidbody")?;
    if !c.host.instance_of(body, &r)? && !c.host.instance_of(body, &p)? {
        return Err(Error::Type("*body must have only Particle or RigidBody".into()).into());
    }
    Ok(())
}
fn vector_zero(c: &Ctx<'_>) -> Result<Value> {
    base::construct(
        c,
        &class(c, "Vector", "sympy.physics.vector")?,
        vec![Value::int(0)],
        vec![],
    )
}
fn system(c: &Ctx<'_>, frame: &Value, point: &Value, bodies: &Value, kind: &str) -> Result<Value> {
    if kind != "potential"
        && !c
            .host
            .instance_of(frame, &class(c, "ReferenceFrame", "sympy.physics.vector")?)?
    {
        return Err(Error::Type(
            match kind {
                "linear" => "Please specify a valid ReferenceFrame",
                "lagrangian" => "Please supply a valid ReferenceFrame",
                _ => "Please enter a valid ReferenceFrame",
            }
            .into(),
        )
        .into());
    }
    if kind == "angular"
        && !c
            .host
            .instance_of(point, &class(c, "Point", "sympy.physics.vector")?)?
    {
        return Err(Error::Type("Please specify a valid Point".into()).into());
    }
    if kind == "lagrangian" {
        let bs = crate::context::readers::list(c, bodies)?;
        for b in &bs {
            check_body(c, b)?;
        }
        let mut args = vec![frame.clone()];
        args.extend(bs);
        let kinetic = function(c, "kinetic_energy", args)?;
        let potential = function(
            c,
            "potential_energy",
            crate::context::readers::list(c, bodies)?,
        )?;
        return raw_ops::binary(c, Arith::Sub, &kinetic, &potential);
    }
    let mut result = if kind == "linear" || kind == "angular" {
        vector_zero(c)?
    } else {
        let singleton = base::global_value(c, "sympy", "S", Value::Builtin("_ph6_singletons"))?;
        if matches!(singleton, Value::Builtin("_ph6_singletons")) {
            Value::Expr(c.core.zero())
        } else {
            attr::get(c, &singleton, "Zero")?
        }
    };
    let it = c.host.iterator(bodies)?;
    while let Some(b) = c.host.next_object(&it)? {
        check_body(c, &b)?;
        let term = match kind {
            "linear" => attr::call(c, &b, "linear_momentum", vec![frame.clone()])?,
            "angular" => attr::call(
                c,
                &b,
                "angular_momentum",
                vec![point.clone(), frame.clone()],
            )?,
            "kinetic" => attr::call(c, &b, "kinetic_energy", vec![frame.clone()])?,
            "potential" => attr::get(c, &b, "potential_energy")?,
            _ => unreachable!(),
        };
        result = raw_ops::binary(c, Arith::Add, &result, &term)?;
    }
    Ok(result)
}
fn center(c: &Ctx<'_>, point: &Value, bodies: &Value) -> Result<Value> {
    if crate::object::slot::len(c, bodies)? == 0 {
        return Err(Error::Type(
            "No bodies(instances of Particle or Rigidbody) were passed.".into(),
        )
        .into());
    }
    let mut mass = Value::int(0);
    let mut vector = vector_zero(c)?;
    let it = c.host.iterator(bodies)?;
    while let Some(b) = c.host.next_object(&it)? {
        mass = raw_ops::binary(c, Arith::Add, &mass, &attr::get(c, &b, "mass")?)?;
        let center = if c.host.exports_containers() {
            c.host
                .optional_attribute(&b, "masscenter")?
                .unwrap_or(Value::None)
        } else {
            match attr::get(c, &b, "masscenter") {
                Ok(v) => v,
                Err(crate::NativeError::Core(Error::Attribute(_))) => Value::None,
                Err(e) => return Err(e),
            }
        };
        let center = if crate::ops::slim_ph5_body::none(c, &center) {
            attr::get(c, &b, "point")?
        } else {
            center
        };
        let term = raw_ops::binary(
            c,
            Arith::Mul,
            &attr::get(c, &b, "mass")?,
            &attr::call(c, &center, "pos_from", vec![point.clone()])?,
        )?;
        vector = raw_ops::binary(c, Arith::Add, &vector, &term)?;
    }
    raw_ops::true_divide(c, &vector, &mass)
}
fn solve(c: &Ctx<'_>, a: &Value, b: &Value, method: &Value) -> Result<Value> {
    let matrix = base::global_value(c, "sympy", "Matrix", Value::Builtin("_ph6_matrix"))?;
    if matches!(matrix, Value::Builtin("_ph6_matrix")) {
        let op = crate::ops::find("MatrixBase.solve").expect("matrix solve");
        op.run(
            c,
            &crate::bind(
                op,
                vec![a.clone(), b.clone()],
                vec![("method", method.clone())],
            )?,
        )
    } else {
        base::construct(
            c,
            &attr::get(c, &matrix, "solve")?,
            vec![a.clone(), b.clone()],
            vec![("method".into(), method.clone())],
        )
    }
}
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
pub static VALIDATE_COORDINATES: Op = Op::function(
    "_validate_coordinates",
    "sympy.physics.mechanics.functions._validate_coordinates",
    &[
        opt("coordinates", Ty::Any, Lit::None),
        opt("speeds", Ty::Any, Lit::None),
        opt("check_duplicates", Ty::Any, Lit::Bool(true)),
        opt("is_dynamicsymbols", Ty::Any, Lit::Bool(true)),
        opt("u_auxiliary", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        invoke(
            c,
            "_slim_ph5_validate_coordinates",
            (0..5).map(|i| a.value(i)).collect(),
        )
    },
)
.borrow_objects();
macro_rules! sum_op {
    ($v:ident,$name:literal,$kind:literal) => {
        pub static $v: Op = Op::function(
            $name,
            concat!("sympy.physics.mechanics.functions.", $name),
            &[pos("frame", Ty::Any), varargs("body", Ty::Any)],
            Ty::Any,
            |c, a| {
                system(
                    c,
                    &a.value(0),
                    &Value::None,
                    &Value::Tuple(a.varargs.clone()),
                    $kind,
                )
            },
        )
        .borrow_objects();
    };
}
sum_op!(LINEAR, "linear_momentum", "linear");
sum_op!(KINETIC, "kinetic_energy", "kinetic");
sum_op!(LAGRANGIAN, "Lagrangian", "lagrangian");
pub static ANGULAR: Op = Op::function(
    "angular_momentum",
    "sympy.physics.mechanics.functions.angular_momentum",
    &[
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
        varargs("body", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        system(
            c,
            &a.value(1),
            &a.value(0),
            &Value::Tuple(a.varargs.clone()),
            "angular",
        )
    },
)
.borrow_objects();
pub static POTENTIAL: Op = Op::function(
    "potential_energy",
    "sympy.physics.mechanics.functions.potential_energy",
    &[varargs("body", Ty::Any)],
    Ty::Any,
    |c, a| {
        system(
            c,
            &Value::None,
            &Value::None,
            &Value::Tuple(a.varargs.clone()),
            "potential",
        )
    },
)
.borrow_objects();
pub static CENTER: Op = Op::function(
    "center_of_mass",
    "sympy.physics.mechanics.functions.center_of_mass",
    &[pos("point", Ty::Any), varargs("bodies", Ty::Any)],
    Ty::Any,
    |c, a| center(c, &a.value(0), &Value::Tuple(a.varargs.clone())),
)
.source_documentation(Some(crate::ops::slim_ph6_docs::CENTER_OF_MASS))
.borrow_objects();
pub static PRINTING: Op = Op::function(
    "mechanics_printing",
    "sympy.physics.mechanics.functions.mechanics_printing",
    &[varkw("kwargs")],
    Ty::Any,
    |c, a| {
        let f = base::global_value(
            c,
            "sympy.physics.mechanics.functions",
            "init_vprinting",
            Value::Builtin("init_vprinting"),
        )?;
        base::construct(c, &f, vec![], a.varkw.clone())?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static PARSE_SOLVER: Op = Op::function(
    "_slim_ph6_parse_solver",
    "sympy_bela._sympy_bela._slim_ph6_parse_solver",
    &[pos("solver", Ty::Any), pos("adapter", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(if c.host.is_callable(&a.value(0)) {
            a.value(0)
        } else {
            a.value(1)
        })
    },
)
.borrow_objects();
pub static SOLVE: Op = Op::function(
    "_slim_ph6_solve",
    "sympy_bela._sympy_bela._slim_ph6_solve",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("method", Ty::Any)],
    Ty::Any,
    |c, a| solve(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
crate::register_ops! {LINEAR,KINETIC,LAGRANGIAN,ANGULAR,POTENTIAL,CENTER,PRINTING,PARSE_SOLVER,SOLVE,VALIDATE_COORDINATES,}
