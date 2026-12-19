use super::*;
#[test]
fn native_unbound_pass_bodies() -> Result<()> {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    for (op, arity) in [
        (&BODYBASE_ANGULAR_MOMENTUM, 3),
        (&BODYBASE_KINETIC_ENERGY, 2),
        (&BODYBASE_LINEAR_MOMENTUM, 2),
        (&BODYBASE_PARALLEL_AXIS, 3),
    ] {
        let bound = crate::bind(op, vec![Value::None; arity], Vec::<(String, Value)>::new())?;
        assert!(op.run(&c, &bound)?.is_none());
    }
    Ok(())
}
