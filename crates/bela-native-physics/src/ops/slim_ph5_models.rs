//! Shared mass/spring/damper and cart/pendulum model orchestration.
use crate::object::{attr, base, list, slot};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use bela_core::Error;
fn native_list(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
fn item(c: &Ctx<'_>, value: &Value, index: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int(index as i64))
}
fn add(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Add, &a, &b)
}
fn sub(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Sub, &a, &b)
}
fn mul(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    raw_ops::binary(c, Arith::Mul, &a, &b)
}
fn neg(c: &Ctx<'_>, value: Value) -> Result<Value> {
    raw_ops::negate(c, &value)
}
fn append(c: &Ctx<'_>, list: &Value, value: Value) -> Result<()> {
    attr::call(c, list, "append", vec![value]).map(|_| ())
}
fn cls(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Particle" => &crate::ops::slim_ph5_body::PARTICLE,
        "Point" => &crate::ops::point_position108::CLASS,
        "ReferenceFrame" => &crate::ops::physics_vector_records::frame::CLASS,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.mechanics",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn dynamic(c: &Ctx<'_>, name: String) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.physics.mechanics",
        "dynamicsymbols",
        Value::Builtin("_ph5_native_dynamic"),
    )?;
    if matches!(function, Value::Builtin("_ph5_native_dynamic")) {
        let op = &crate::ops::physics_vector::DYNAMICSYMBOLS;
        op.run(
            c,
            &crate::bind::<String>(op, vec![Value::str(&name)], vec![])?,
        )
    } else {
        base::construct(c, &function, vec![Value::str(&name)], vec![])
    }
}
fn symbols(c: &Ctx<'_>, name: String) -> Result<Value> {
    let function =
        base::global_value(c, "sympy", "symbols", Value::Builtin("_ph5_native_symbols"))?;
    if matches!(function, Value::Builtin("_ph5_native_symbols")) {
        let op = &crate::ops::symbols::SYMBOLS;
        op.run(
            c,
            &crate::bind::<String>(op, vec![Value::str(&name)], vec![])?,
        )
    } else {
        base::construct(c, &function, vec![Value::str(&name)], vec![])
    }
}
fn range(c: &Ctx<'_>, n: &Value) -> Result<Value> {
    let factory = base::global_value(c, "builtins", "range", Value::Builtin("_ph5_native_range"))?;
    if !matches!(factory, Value::Builtin("_ph5_native_range")) {
        return base::construct(c, &factory, vec![n.clone()], vec![]);
    }
    let stop = c.host.index_integer(n)?.to_big();
    let mut index = BigInt::zero();
    Ok(Value::iter(move || {
        if index >= stop {
            return Ok(None);
        }
        let out = Value::Int(index.clone().into());
        index += 1;
        Ok(Some(out))
    }))
}
fn index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    let index = c.host.index_integer(value)?.to_big();
    index.to_usize().ok_or_else(|| {
        Error::Overflow("Python int too large to convert to C unsigned long".into()).into()
    })
}
fn finish(
    c: &Ctx<'_>,
    frame: &Value,
    q: &Value,
    u: &Value,
    kd: Value,
    bodies: Value,
    forces: Value,
) -> Result<Value> {
    let kwargs = vec![
        ("q_ind".into(), q.clone()),
        ("u_ind".into(), u.clone()),
        ("kd_eqs".into(), kd),
    ];
    let factory = base::global_value(
        c,
        "sympy.physics.mechanics",
        "KanesMethod",
        Value::Class("sympy.physics.mechanics.kane.KanesMethod".into()),
    )?;
    let method = base::construct(c, &factory, vec![frame.clone()], kwargs)?;
    attr::call(c, &method, "kanes_equations", vec![bodies, forces])?;
    Ok(method)
}
fn mass_springs(c: &Ctx<'_>, n: &Value, gravity: &Value, external: &Value) -> Result<Value> {
    let suffix = c.host.to_str(n)?;
    let mass = symbols(c, format!("m:{suffix}"))?;
    let stiffness = symbols(c, format!("k:{suffix}"))?;
    let damping = symbols(c, format!("c:{suffix}"))?;
    let g = symbols(c, "g".into())?;
    let q = dynamic(c, format!("x:{suffix}"))?;
    let u = dynamic(c, format!("v:{suffix}"))?;
    let specified = dynamic(c, format!("f:{suffix}"))?;
    let frame = base::construct(c, &cls(c, "ReferenceFrame")?, vec![Value::str("N")], vec![])?;
    let origin = base::construct(c, &cls(c, "Point")?, vec![Value::str("origin")], vec![])?;
    attr::call(c, &origin, "set_vel", vec![frame.clone(), Value::int(0)])?;
    let mut points = vec![origin];
    let kd = native_list(vec![]);
    let bodies = native_list(vec![]);
    let forces = native_list(vec![]);
    let iterator = c.host.iterator(&range(c, n)?)?;
    while let Some(i) = c.host.next_object(&iterator)? {
        let i = index(c, &i)?;
        let displacement = mul(c, item(c, &q, i)?, attr::get(c, &frame, "x")?)?;
        let center = attr::call(
            c,
            points.last().expect("origin"),
            "locatenew",
            vec![Value::str(&format!("center{i}")), displacement],
        )?;
        let base_velocity = attr::call(
            c,
            points.last().expect("origin"),
            "vel",
            vec![frame.clone()],
        )?;
        let relative_velocity = mul(c, item(c, &u, i)?, attr::get(c, &frame, "x")?)?;
        attr::call(
            c,
            &center,
            "set_vel",
            vec![frame.clone(), add(c, base_velocity, relative_velocity)?],
        )?;
        points.push(center.clone());
        let factory = cls(c, "Particle")?;
        let block = base::construct(
            c,
            &factory,
            vec![
                Value::str(&format!("block{i}")),
                center.clone(),
                item(c, &mass, i)?,
            ],
            vec![],
        )?;
        let speed = item(c, &u, i)?;
        let derivative = attr::call(c, &item(c, &q, i)?, "diff", vec![])?;
        append(c, &kd, sub(c, speed, derivative)?)?;
        let elastic = mul(c, neg(c, item(c, &stiffness, i)?)?, item(c, &q, i)?)?;
        let viscous = mul(c, item(c, &damping, i)?, item(c, &u, i)?)?;
        let mut force = sub(c, elastic, viscous)?;
        let next = (|| -> Result<Value> {
            let elastic = mul(c, item(c, &stiffness, i + 1)?, item(c, &q, i + 1)?)?;
            let viscous = mul(c, item(c, &damping, i + 1)?, item(c, &u, i + 1)?)?;
            add(c, elastic, viscous)
        })();
        match next {
            Ok(value) => force = add(c, force, value)?,
            Err(error) if c.host.is_index_error(&error) => (),
            Err(error) => return Err(error),
        }
        if c.host.truthy(gravity)? {
            force = add(c, force, mul(c, item(c, &mass, i)?, g.clone())?)?;
        }
        if c.host.truthy(external)? {
            force = add(c, force, item(c, &specified, i)?)?;
        }
        append(
            c,
            &forces,
            Value::Tuple(vec![center, mul(c, force, attr::get(c, &frame, "x")?)?]),
        )?;
        append(c, &bodies, block)?;
    }
    finish(c, &frame, &q, &u, kd, bodies, forces)
}
fn pendulum(c: &Ctx<'_>, n: &Value, cart: &Value, torques: &Value) -> Result<Value> {
    if c.host.compare("<=", n, &Value::int(0))? {
        return Err(Error::InvalidArgument(
            "The number of links must be a positive integer.".into(),
        )
        .into());
    }
    let plus = add(c, n.clone(), Value::int(1))?;
    let q = dynamic(c, format!("q:{}", c.host.to_str(&plus)?))?;
    let u = dynamic(c, format!("u:{}", c.host.to_str(&plus)?))?;
    let torque_true = c.host.same_object(torques, &Value::Bool(true));
    let cart_true = c.host.same_object(cart, &Value::Bool(true));
    let torque = if torque_true {
        Some(dynamic(c, format!("T1:{}", c.host.to_str(&plus)?))?)
    } else {
        None
    };
    let mass = symbols(c, format!("m:{}", c.host.to_str(&plus)?))?;
    let lengths = symbols(c, format!("l:{}", c.host.to_str(n)?))?;
    let gt = symbols(c, "g t".into())?;
    let g = item(c, &gt, 0)?;
    let t = item(c, &gt, 1)?;
    let frame = base::construct(c, &cls(c, "ReferenceFrame")?, vec![Value::str("I")], vec![])?;
    let origin = base::construct(c, &cls(c, "Point")?, vec![Value::str("O")], vec![])?;
    attr::call(c, &origin, "set_vel", vec![frame.clone(), Value::int(0)])?;
    let p0 = base::construct(c, &cls(c, "Point")?, vec![Value::str("P0")], vec![])?;
    attr::call(
        c,
        &p0,
        "set_pos",
        vec![
            origin.clone(),
            mul(c, item(c, &q, 0)?, attr::get(c, &frame, "x")?)?,
        ],
    )?;
    attr::call(
        c,
        &p0,
        "set_vel",
        vec![
            frame.clone(),
            mul(c, item(c, &u, 0)?, attr::get(c, &frame, "x")?)?,
        ],
    )?;
    let factory = cls(c, "Particle")?;
    let b0 = base::construct(
        c,
        &factory,
        vec![Value::str("Pa0"), p0.clone(), item(c, &mass, 0)?],
        vec![],
    )?;
    let mut frames = vec![frame.clone()];
    let mut points = vec![p0.clone()];
    let bodies = native_list(vec![b0]);
    let force = mul(
        c,
        mul(c, neg(c, item(c, &mass, 0)?)?, g.clone())?,
        attr::get(c, &frame, "y")?,
    )?;
    let forces = native_list(vec![Value::Tuple(vec![p0.clone(), force])]);
    let derivative = attr::call(c, &item(c, &q, 0)?, "diff", vec![t.clone()])?;
    let kd = native_list(vec![sub(c, derivative, item(c, &u, 0)?)?]);
    let specified = if cart_true || torque_true {
        Some(native_list(vec![]))
    } else {
        None
    };
    let iterator = c.host.iterator(&range(c, n)?)?;
    while let Some(i) = c.host.next_object(&iterator)? {
        let i = index(c, &i)?;
        let amounts = native_list(vec![item(c, &q, i + 1)?, attr::get(c, &frame, "z")?]);
        let b = attr::call(
            c,
            &frame,
            "orientnew",
            vec![Value::str(&format!("B{i}")), Value::str("Axis"), amounts],
        )?;
        attr::call(
            c,
            &b,
            "set_ang_vel",
            vec![
                frame.clone(),
                mul(c, item(c, &u, i + 1)?, attr::get(c, &frame, "z")?)?,
            ],
        )?;
        frames.push(b.clone());
        let displacement = mul(c, item(c, &lengths, i)?, attr::get(c, &b, "y")?)?;
        let p = attr::call(
            c,
            points.last().expect("cart point"),
            "locatenew",
            vec![Value::str(&format!("P{}", i + 1)), displacement],
        )?;
        attr::call(
            c,
            &p,
            "v2pt_theory",
            vec![
                points.last().expect("cart point").clone(),
                frame.clone(),
                b.clone(),
            ],
        )?;
        points.push(p.clone());
        let factory = cls(c, "Particle")?;
        let particle = base::construct(
            c,
            &factory,
            vec![
                Value::str(&format!("Pa{}", i + 1)),
                p.clone(),
                item(c, &mass, i + 1)?,
            ],
            vec![],
        )?;
        append(c, &bodies, particle)?;
        let force = mul(
            c,
            mul(c, neg(c, item(c, &mass, i + 1)?)?, g.clone())?,
            attr::get(c, &frame, "y")?,
        )?;
        append(c, &forces, Value::Tuple(vec![p.clone(), force]))?;
        if let Some(torque) = &torque {
            append(
                c,
                specified.as_ref().expect("torques enable specified"),
                item(c, torque, i)?,
            )?;
            if i == 0 {
                let force = mul(c, neg(c, item(c, torque, i)?)?, attr::get(c, &frame, "z")?)?;
                append(c, &forces, Value::Tuple(vec![frame.clone(), force]))?;
            }
            let last = sub(c, n.clone(), Value::int(1))?;
            if c.host.eq(&Value::Int(BigInt::from(i).into()), &last)? {
                let force = mul(c, item(c, torque, i)?, attr::get(c, &frame, "z")?)?;
                append(c, &forces, Value::Tuple(vec![b, force]))?;
            } else {
                let first = mul(c, item(c, torque, i)?, attr::get(c, &frame, "z")?)?;
                let second = mul(c, item(c, torque, i + 1)?, attr::get(c, &frame, "z")?)?;
                append(c, &forces, Value::Tuple(vec![b, sub(c, first, second)?]))?;
            }
        }
        let derivative = attr::call(c, &item(c, &q, i + 1)?, "diff", vec![t.clone()])?;
        append(c, &kd, sub(c, derivative, item(c, &u, i + 1)?)?)?;
    }
    if cart_true {
        let f = dynamic(c, "F".into())?;
        append(
            c,
            &forces,
            Value::Tuple(vec![p0, mul(c, f.clone(), attr::get(c, &frame, "x")?)?]),
        )?;
        append(
            c,
            specified.as_ref().expect("cart force enables specified"),
            f,
        )?;
    }
    finish(c, &frame, &q, &u, kd, bodies, forces)
}
use crate::op::{Lit, Op, Ty, opt};
pub static MASS_SPRINGS: Op = Op::function(
    "multi_mass_spring_damper",
    "sympy.physics.mechanics.models.multi_mass_spring_damper",
    &[
        opt("n", Ty::Any, Lit::Int(1)),
        opt("apply_gravity", Ty::Any, Lit::Bool(false)),
        opt("apply_external_forces", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| mass_springs(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static PENDULUM: Op = Op::function(
    "n_link_pendulum_on_cart",
    "sympy.physics.mechanics.models.n_link_pendulum_on_cart",
    &[
        opt("n", Ty::Any, Lit::Int(1)),
        opt("cart_force", Ty::Any, Lit::Bool(true)),
        opt("joint_torques", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| pendulum(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
crate::register_ops! {MASS_SPRINGS,PENDULUM,}
