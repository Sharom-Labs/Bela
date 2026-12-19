//! Small mechanics/arch state operations over the existing general protocols.
use crate::object::{attr, base, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};

fn clear_loads(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(
        c,
        &a.value(0),
        "_loads",
        Value::Shared(list::new(vec![]).object()),
    )?;
    Ok(Value::None)
}
fn to_loads(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let pathway = attr::get(c, &this, "pathway")?;
    let method = attr::get(c, &pathway, "to_loads")?;
    let force = attr::get(c, &this, "force")?;
    base::construct(c, &method, vec![force], vec![])
}
fn supports(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let allowed =
        Value::Shared(list::new(vec![Value::str("roller"), Value::str("hinge")]).object());
    for (index, side) in [(1, "left"), (2, "right")] {
        let value = a.value(index);
        if c.host.truthy(&value)? {
            if !slot::contains(c, &allowed, &value)? {
                return Err(bela_core::Error::InvalidArgument(
                    "supports must only be roller or hinge".into(),
                )
                .into());
            }
            let mapping = attr::get(c, &a.value(0), "_supports")?;
            slot::set_item(c, &mapping, Value::str(side), value)?;
        }
    }
    Ok(Value::None)
}
fn arch_at(c: &Ctx<'_>, a: &Args, field: &str, variable: &str) -> Result<Value> {
    let this = a.value(0);
    let position = a.value(1);
    if position.is_none() {
        return attr::get(c, &this, field);
    }
    let module = "sympy.physics.continuum_mechanics.arch";
    let symbol = base::global_value(c, module, "Symbol", Value::Builtin("_arch_symbol"))?;
    let x = if matches!(symbol, Value::Builtin("_arch_symbol")) {
        Value::Expr(c.core.symbol(variable))
    } else {
        base::construct(c, &symbol, vec![Value::str(variable)], vec![])?
    };
    if let Some((_, direction)) = a.varkw.iter().find(|(name, _)| name == "dir") {
        let function = base::global_value(c, module, "limit", Value::Builtin("_arch_limit"))?;
        let expr = attr::get(c, &this, field)?;
        let args = vec![expr, x, position];
        let kwargs = vec![("dir".to_owned(), direction.clone())];
        if matches!(function, Value::Builtin("_arch_limit")) {
            let op = &crate::ops::calculus::LIMIT;
            return op.run(c, &crate::bind(op, args, kwargs)?);
        }
        return base::construct(c, &function, args, kwargs);
    }
    attr::call(c, &attr::get(c, &this, field)?, "subs", vec![x, position])
}

pub static BODY_CLEAR: Op = Op::method(
    "Body.clear_loads",
    "sympy.physics.mechanics.body.Body.clear_loads",
    "Body",
    &[pos("self", Ty::Any)],
    Ty::Any,
    clear_loads,
)
.borrow_objects();
pub static FORCE_LOADS: Op = Op::method(
    "ForceActuator.to_loads",
    "sympy.physics.mechanics.actuator.ForceActuator.to_loads",
    "ForceActuator",
    &[pos("self", Ty::Any)],
    Ty::Any,
    to_loads,
)
.borrow_objects();
pub static ARCH_SHEAR: Op = Op::method(
    "Arch.shear_force_at",
    "sympy.physics.continuum_mechanics.arch.Arch.shear_force_at",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("pos", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| arch_at(c, a, "_shear_force", "x"),
)
.borrow_objects();
pub static ARCH_MOMENT: Op = Op::method(
    "Arch.bending_moment_at",
    "sympy.physics.continuum_mechanics.arch.Arch.bending_moment_at",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("pos", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| arch_at(c, a, "_bending_moment", "x0"),
)
.borrow_objects();
pub static ARCH_AXIAL: Op = Op::method(
    "Arch.axial_force_at",
    "sympy.physics.continuum_mechanics.arch.Arch.axial_force_at",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("pos", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| arch_at(c, a, "_axial_force", "x"),
)
.borrow_objects();
pub static ARCH_SUPPORTS: Op = Op::method(
    "Arch.change_support_type",
    "sympy.physics.continuum_mechanics.arch.Arch.change_support_type",
    "Arch",
    &[
        pos("self", Ty::Any),
        opt("left_support", Ty::Any, Lit::None),
        opt("right_support", Ty::Any, Lit::None),
    ],
    Ty::Any,
    supports,
)
.borrow_objects();
crate::register_ops! { BODY_CLEAR, FORCE_LOADS, ARCH_SHEAR, ARCH_MOMENT, ARCH_AXIAL, ARCH_SUPPORTS }
