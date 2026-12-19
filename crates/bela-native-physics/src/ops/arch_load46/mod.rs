//! Arch load creation/removal through live source globals and owned state protocols.
use crate::object::{attr, base, dict, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
const HOME: &str = "sympy.physics.continuum_mechanics.arch";
/// Live Symbol constructor, with the existing native scalar constructor default.
fn symbol(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let f = base::global_value(c, HOME, "Symbol", Value::Builtin("_arch_symbol46"))?;
    if matches!(f, Value::Builtin("_arch_symbol46")) {
        Ok(Value::Expr(c.core.symbol(name)))
    } else {
        base::construct(c, &f, vec![Value::str(name)], vec![])
    }
}
/// Live Min constructor, without replacing custom source bindings.
fn minimum(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    let f = base::global_value(c, HOME, "Min", Value::Builtin("_arch_min46"))?;
    if !matches!(f, Value::Builtin("_arch_min46")) {
        return base::construct(c, &f, vec![a.clone(), b.clone()], vec![]);
    }
    let args = [c.sympify_expr(a)?, c.sympify_expr(b)?];
    Ok(Value::Expr(if bela_core::parameters::evaluate() {
        c.core.func(bela_core::Func::Min, &args)?
    } else {
        c.core.func_unevaluated(bela_core::Func::Min, &args)?
    }))
}
/// Read a field of the current load mapping, repeating source state lookups.
fn load_field(c: &Ctx<'_>, this: &Value, map: &str, label: &Value, field: &str) -> Result<Value> {
    let mapping = attr::get(c, this, map)?;
    let load = slot::get_item(c, &mapping, label)?;
    slot::get_item(c, &load, &Value::str(field))
}
/// Mapping pop retains live hosted overrides and native owner mutation.
fn pop(c: &Ctx<'_>, mapping: &Value, key: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(state) = dict::of(mapping)
    {
        return dict::pop(c, &state, key, None);
    }
    attr::call(c, mapping, "pop", vec![key.clone()])
}
/// Augmented subscription evaluates and reads the target before its RHS.
fn update(
    c: &Ctx<'_>,
    this: &Value,
    field: &str,
    key: &Value,
    op: Arith,
    rhs: impl FnOnce() -> Result<Value>,
) -> Result<()> {
    let mapping = attr::get(c, this, field)?;
    let old = slot::get_item(c, &mapping, key)?;
    let rhs = rhs()?;
    let symbol = match op {
        Arith::Add => "+",
        Arith::Sub => "-",
        _ => unreachable!("Arch additive update"),
    };
    let value = if let Some(value) = c.host.inplace_operator(symbol, &old, &rhs)? {
        value
    } else {
        raw_ops::binary(c, op, &old, &rhs)?
    };
    slot::set_item(c, &mapping, key.clone(), value)
}
/// Runtime division imports native results from nested protocol contexts.
fn half(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let value = if let Value::Expr(e) = v {
        Value::Expr(c.core.import(e)?)
    } else {
        v.clone()
    };
    Ok(c.host.div(c.core, &value, &Value::int(2))?)
}
/// Distributed moment expression, preserving the two independent Min calls.
fn moment(
    c: &Ctx<'_>,
    mag: &Value,
    x: &Value,
    end: &Value,
    start: &Value,
    x0: &Value,
) -> Result<Value> {
    let limit = minimum(c, x, end)?;
    let span = raw_ops::binary(c, Arith::Sub, &limit, start)?;
    let force = raw_ops::binary(c, Arith::Mul, mag, &span)?;
    let limit = minimum(c, x, end)?;
    let sum = raw_ops::binary(c, Arith::Add, start, &limit)?;
    let centroid = half(c, &sum)?;
    let arm = raw_ops::binary(c, Arith::Sub, x0, &centroid)?;
    raw_ops::binary(c, Arith::Mul, &force, &arm)
}
/// A shared discontinuity remains until its final contributing load is gone.
/// Source removes it unconditionally, breaking subsequent removal at the same x.
fn remove_discontinuity(
    c: &Ctx<'_>,
    this: &Value,
    field: &str,
    start: &Value,
    label: &Value,
    current: &str,
) -> Result<()> {
    let maps: &[(&str, &str)] = if field == "_points_disc_x" {
        &[("_conc_loads", "x")]
    } else {
        &[("_distributed_loads", "start"), ("_conc_loads", "x")]
    };
    for &(name, coordinate) in maps {
        let map = attr::get(c, this, name)?;
        let items = attr::call(c, &map, "items", vec![])?;
        let iterator = iter::of(c, &items)?;
        while let Some(item) = c.host.next_item(&iterator)? {
            let key = slot::get_item(c, &item, &Value::int(0))?;
            if name == current && (c.host.same_object(&key, label) || c.host.eq(&key, label)?) {
                continue;
            }
            let load = slot::get_item(c, &item, &Value::int(1))?;
            let position = slot::get_item(c, &load, &Value::str(coordinate))?;
            let equal = c.host.rich_compare("==", &position, start)?;
            if c.truthy(&equal)? {
                return Ok(());
            }
        }
    }
    attr::call(
        c,
        &attr::get(c, this, field)?,
        "remove",
        vec![start.clone()],
    )?;
    Ok(())
}
fn remove(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let label = a.value(1);
    let y = symbol(c, "y")?;
    let x = symbol(c, "x")?;
    let x0 = symbol(c, "x0")?;
    let distributed = attr::get(c, &this, "_distributed_loads")?;
    let value = if slot::contains(c, &distributed, &label)? {
        pop(c, &attr::get(c, &this, "_loads_applied")?, &label)?;
        let start = load_field(c, &this, "_distributed_loads", &label, "start")?;
        let end = load_field(c, &this, "_distributed_loads", &label, "end")?;
        let mag = load_field(c, &this, "_distributed_loads", &label, "f_y")?;
        remove_discontinuity(
            c,
            &this,
            "_points_disc_y",
            &start,
            &label,
            "_distributed_loads",
        )?;
        update(c, &this, "_load_y", &start, Arith::Sub, || {
            let limit = minimum(c, &x, &end)?;
            let span = raw_ops::binary(c, Arith::Sub, &limit, &start)?;
            raw_ops::binary(c, Arith::Mul, &mag, &span)
        })?;
        update(c, &this, "_moment_y", &start, Arith::Add, || {
            moment(c, &mag, &x, &end, &start, &x0)
        })?;
        pop(c, &attr::get(c, &this, "_distributed_loads")?, &label)?
    } else {
        let concentrated = attr::get(c, &this, "_conc_loads")?;
        if !slot::contains(c, &concentrated, &label)? {
            return Err(bela_core::Error::InvalidArgument("label not found".into()).into());
        }
        pop(c, &attr::get(c, &this, "_loads_applied")?, &label)?;
        let start = load_field(c, &this, "_conc_loads", &label, "x")?;
        remove_discontinuity(c, &this, "_points_disc_x", &start, &label, "_conc_loads")?;
        remove_discontinuity(c, &this, "_points_disc_y", &start, &label, "_conc_loads")?;
        update(c, &this, "_moment_y", &start, Arith::Add, || {
            let force = load_field(c, &this, "_conc_loads", &label, "f_y")?;
            let arm = raw_ops::binary(c, Arith::Sub, &x0, &start)?;
            raw_ops::binary(c, Arith::Mul, &force, &arm)
        })?;
        update(c, &this, "_moment_x", &start, Arith::Sub, || {
            let force = load_field(c, &this, "_conc_loads", &label, "f_x")?;
            let height = load_field(c, &this, "_conc_loads", &label, "y")?;
            let arm = raw_ops::binary(c, Arith::Sub, &y, &height)?;
            raw_ops::binary(c, Arith::Mul, &force, &arm)
        })?;
        update(c, &this, "_load_x", &start, Arith::Sub, || {
            load_field(c, &this, "_conc_loads", &label, "f_x")
        })?;
        update(c, &this, "_load_y", &start, Arith::Sub, || {
            load_field(c, &this, "_conc_loads", &label, "f_y")
        })?;
        pop(c, &attr::get(c, &this, "_conc_loads")?, &label)?
    };
    let print = base::global_value(c, HOME, "print", Value::Builtin("_arch_print46"))?;
    let label = c.host.format_object(&label)?;
    let value = c.host.format_object(&value)?;
    let line = format!("removed load {label}: {value}");
    if matches!(print, Value::Builtin("_arch_print46")) {
        c.host.print_line(&line)?;
    } else {
        base::construct(c, &print, vec![Value::str(&line)], vec![])?;
    }
    Ok(Value::None)
}
pub static REMOVE: Op = Op::method(
    "Arch.remove_load",
    "sympy.physics.continuum_mechanics.arch.Arch.remove_load",
    "Arch",
    &[pos("self", Ty::Any), pos("label", Ty::Any)],
    Ty::Any,
    remove,
)
.borrow_objects();
crate::register_ops! {REMOVE, APPLY}

/// Source sympify, including its None passthrough and live replacement.
fn sympify(c: &Ctx<'_>, v: Value) -> Result<Value> {
    let f = base::global_value(c, HOME, "sympify", Value::Builtin("_arch_sympify46"))?;
    if !matches!(f, Value::Builtin("_arch_sympify46")) {
        return base::construct(c, &f, vec![v], vec![]);
    }
    if v.is_none() { Ok(v) } else { c.sympify(&v) }
}
/// Source dictionary literal allocation, owning values without coercing them.
fn record(c: &Ctx<'_>, items: Vec<(&str, Value)>) -> Result<Value> {
    let state = dict::new(dict::Flavor::Dict);
    for (key, value) in items {
        dict::set_item(c, &state, Value::str(key), value)?;
    }
    Ok(Value::Shared(state.object()))
}
/// Source assignment evaluates its RHS before looking up the target mapping.
fn assign(c: &Ctx<'_>, this: &Value, field: &str, key: &Value, value: Value) -> Result<()> {
    let mapping = attr::get(c, this, field)?;
    slot::set_item(c, &mapping, key.clone(), value)
}
/// The live trigonometric function is loaded before its rad(angle) argument.
fn component(c: &Ctx<'_>, name: &str, angle: &Value, mag: &Value) -> Result<Value> {
    let f = base::global_value(c, HOME, name, Value::Builtin("_arch_trig46"))?;
    let rad = base::global_value(c, HOME, "rad", Value::Builtin("_arch_rad46"))?;
    let radians = if matches!(rad, Value::Builtin("_arch_rad46")) {
        let op = crate::find("geometry.rad").expect("registered geometry rad");
        op.run(
            c,
            &crate::bind(op, vec![angle.clone()], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &rad, vec![angle.clone()], vec![])?
    };
    let trig = if matches!(f, Value::Builtin("_arch_trig46")) {
        let arg = c.sympify_expr(&radians)?;
        let func = if name == "cos" {
            bela_core::Func::Cos
        } else {
            bela_core::Func::Sin
        };
        Value::Expr(if bela_core::parameters::evaluate() {
            c.core.func(func, &[arg])?
        } else {
            c.core.func_unevaluated(func, &[arg])?
        })
    } else {
        base::construct(c, &f, vec![radians], vec![])?
    };
    raw_ops::binary(c, Arith::Mul, mag, &trig)
}
fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let label = a.value(2);
    let start = a.value(3);
    let end = a.value(5);
    let y = symbol(c, "y")?;
    let x = symbol(c, "x")?;
    let x0 = symbol(c, "x0")?;
    let order = sympify(c, a.value(1))?;
    let mag = sympify(c, a.value(4))?;
    let angle = sympify(c, a.value(6))?;
    if slot::contains(c, &attr::get(c, &this, "_loads_applied")?, &label)? {
        return Err(bela_core::Error::InvalidArgument(
            "load with the given label already exists".into(),
        )
        .into());
    }
    let reserved = Value::List(vec![Value::str("A"), Value::str("B")]);
    if slot::contains(c, &reserved, &label)? {
        return Err(bela_core::Error::InvalidArgument(
            "cannot use the given label, reserved for supports".into(),
        )
        .into());
    }
    let equal = c.host.rich_compare("==", &order, &Value::int(0))?;
    if c.truthy(&equal)? {
        if end.is_none()
            || c.host.same_object(&end, &Value::None)
            || c.host.compare("<", &end, &start)?
        {
            return Err(bela_core::Error::Key("provide end greater than start".into()).into());
        }
        let value = record(
            c,
            vec![
                ("start", start.clone()),
                ("end", end.clone()),
                ("f_y", mag.clone()),
            ],
        )?;
        assign(c, &this, "_distributed_loads", &label, value)?;
        attr::call(
            c,
            &attr::get(c, &this, "_points_disc_y")?,
            "add",
            vec![start.clone()],
        )?;
        if slot::contains(c, &attr::get(c, &this, "_moment_y")?, &start)? {
            update(c, &this, "_moment_y", &start, Arith::Sub, || {
                moment(c, &mag, &x, &end, &start, &x0)
            })?;
            update(c, &this, "_load_y", &start, Arith::Add, || {
                let limit = minimum(c, &end, &x)?;
                let span = raw_ops::binary(c, Arith::Sub, &limit, &start)?;
                raw_ops::binary(c, Arith::Mul, &mag, &span)
            })?;
        } else {
            let negative = raw_ops::negate(c, &mag)?;
            let value = moment(c, &negative, &x, &end, &start, &x0)?;
            assign(c, &this, "_moment_y", &start, value)?;
            let limit = minimum(c, &end, &x)?;
            let span = raw_ops::binary(c, Arith::Sub, &limit, &start)?;
            let value = raw_ops::binary(c, Arith::Mul, &mag, &span)?;
            assign(c, &this, "_load_y", &start, value)?;
        }
        assign(
            c,
            &this,
            "_loads_applied",
            &label,
            Value::str("distributed"),
        )?;
    }
    let equal = c.host.rich_compare("==", &order, &Value::int(-1))?;
    if c.truthy(&equal)? {
        if angle.is_none() || c.host.same_object(&angle, &Value::None) {
            return Err(bela_core::Error::Type("please provide direction of force".into()).into());
        }
        let shape = attr::get(c, &this, "_shape_eqn")?;
        let subs = attr::get(c, &shape, "subs")?;
        let replacements = record(c, vec![("x", start.clone())])?;
        let height = base::construct(c, &subs, vec![replacements], vec![])?;
        let fx = component(c, "cos", &angle, &mag)?;
        let fy = component(c, "sin", &angle, &mag)?;
        let value = record(
            c,
            vec![
                ("x", start.clone()),
                ("y", height),
                ("f_x", fx),
                ("f_y", fy),
                ("mag", mag.clone()),
                ("angle", angle),
            ],
        )?;
        assign(c, &this, "_conc_loads", &label, value)?;
        attr::call(
            c,
            &attr::get(c, &this, "_points_disc_x")?,
            "add",
            vec![start.clone()],
        )?;
        attr::call(
            c,
            &attr::get(c, &this, "_points_disc_y")?,
            "add",
            vec![start.clone()],
        )?;
        let present = slot::contains(c, &attr::get(c, &this, "_moment_x")?, &start)?;
        let moment_x = || {
            let force = load_field(c, &this, "_conc_loads", &label, "f_x")?;
            let height = load_field(c, &this, "_conc_loads", &label, "y")?;
            let arm = raw_ops::binary(c, Arith::Sub, &y, &height)?;
            raw_ops::binary(c, Arith::Mul, &force, &arm)
        };
        if present {
            update(c, &this, "_moment_x", &start, Arith::Add, moment_x)?;
            update(c, &this, "_load_x", &start, Arith::Add, || {
                load_field(c, &this, "_conc_loads", &label, "f_x")
            })?;
        } else {
            let value = moment_x()?;
            assign(c, &this, "_moment_x", &start, value)?;
            let value = load_field(c, &this, "_conc_loads", &label, "f_x")?;
            assign(c, &this, "_load_x", &start, value)?;
        }
        let present = slot::contains(c, &attr::get(c, &this, "_moment_y")?, &start)?;
        let moment_y = || {
            let force = load_field(c, &this, "_conc_loads", &label, "f_y")?;
            let arm = raw_ops::binary(c, Arith::Sub, &x0, &start)?;
            raw_ops::binary(c, Arith::Mul, &force, &arm)
        };
        if present {
            update(c, &this, "_moment_y", &start, Arith::Sub, moment_y)?;
            update(c, &this, "_load_y", &start, Arith::Add, || {
                load_field(c, &this, "_conc_loads", &label, "f_y")
            })?;
        } else {
            // Source negates the force before multiplying by the moment arm.
            let force = load_field(c, &this, "_conc_loads", &label, "f_y")?;
            let force = raw_ops::negate(c, &force)?;
            let arm = raw_ops::binary(c, Arith::Sub, &x0, &start)?;
            let value = raw_ops::binary(c, Arith::Mul, &force, &arm)?;
            assign(c, &this, "_moment_y", &start, value)?;
            let value = load_field(c, &this, "_conc_loads", &label, "f_y")?;
            assign(c, &this, "_load_y", &start, value)?;
        }
        assign(
            c,
            &this,
            "_loads_applied",
            &label,
            Value::str("concentrated"),
        )?;
    }
    Ok(Value::None)
}
pub static APPLY: Op = Op::method(
    "Arch.apply_load",
    "sympy.physics.continuum_mechanics.arch.Arch.apply_load",
    "Arch",
    &[
        pos("self", Ty::Any),
        pos("order", Ty::Any),
        pos("label", Ty::Any),
        pos("start", Ty::Any),
        pos("mag", Ty::Any),
        opt("end", Ty::Any, Lit::None),
        opt("angle", Ty::Any, Lit::None),
    ],
    Ty::Any,
    apply,
)
.borrow_objects();
