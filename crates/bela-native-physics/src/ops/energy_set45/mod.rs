//! Deprecated mechanics setters preserve warning-before-assignment semantics.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
/// Shared source body; warning globals remain live independently per module.
fn set(c: &Ctx<'_>, a: &Args, rigid: bool) -> Result<Value> {
    let (owner, letter, module) = if rigid {
        ("RigidBody", "B", "rigidbody")
    } else {
        ("Particle", "P", "particle")
    };
    let message = format!(
        "\nThe sympy.physics.mechanics.{owner}.set_potential_energy()\nmethod is deprecated. Instead use\n\n    {letter}.potential_energy = scalar\n            "
    );
    let home = format!("sympy.physics.mechanics.{module}");
    let warning = base::global_value(
        c,
        &home,
        "sympy_deprecation_warning",
        Value::Builtin("_energy_warn45"),
    )?;
    if matches!(warning, Value::Builtin("_energy_warn45")) {
        c.host
            .deprecation_warning(&message, "1.5", "deprecated-set-potential-energy", 2)?;
    } else {
        // The native method has no Python method frame. Adjust only the
        // captured default helper; live replacements receive source kwargs.
        let original = base::global_value(
            c,
            &home,
            "_native_energy_warning45",
            Value::Builtin("_energy_warn45"),
        )?;
        let mut kwargs = vec![
            ("deprecated_since_version".into(), Value::str("1.5")),
            (
                "active_deprecations_target".into(),
                Value::str("deprecated-set-potential-energy"),
            ),
        ];
        if c.host.same_object(&warning, &original) {
            kwargs.push(("stacklevel".into(), Value::int(2)));
        }
        base::construct(c, &warning, vec![Value::str(&message)], kwargs)?;
    }
    attr::set(c, &a.value(0), "potential_energy", a.value(1))?;
    Ok(Value::None)
}
pub static PARTICLE: Op = Op::method(
    "Particle.set_potential_energy",
    "sympy.physics.mechanics.particle.Particle.set_potential_energy",
    "Particle",
    &[pos("self", Ty::Any), pos("scalar", Ty::Any)],
    Ty::Any,
    |c, a| set(c, a, false),
)
.borrow_objects();
pub static RIGID: Op = Op::method(
    "RigidBody.set_potential_energy",
    "sympy.physics.mechanics.rigidbody.RigidBody.set_potential_energy",
    "RigidBody",
    &[pos("self", Ty::Any), pos("scalar", Ty::Any)],
    Ty::Any,
    |c, a| set(c, a, true),
)
.borrow_objects();
crate::register_ops! {PARTICLE,RIGID}
