use super::*;
#[test]
fn unbound_native_body() -> Result<()> {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let bound = crate::bind(
        &PATHWAYBASE_TO_LOADS,
        vec![Value::None, Value::str("force")],
        Vec::<(String, Value)>::new(),
    )?;
    assert!(PATHWAYBASE_TO_LOADS.run(&c, &bound)?.is_none());
    Ok(())
}
