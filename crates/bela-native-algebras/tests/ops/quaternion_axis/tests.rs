use super::*;

#[test]
fn axis_uses_owning_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let cls = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let q = base::construct(&c, &cls, [1, 0, 3, 0].map(Value::int).to_vec(), vec![])?;
        let args = crate::bind(&QUATERNION_AXIS, vec![q], Vec::<(String, Value)>::new())?;
        let result = QUATERNION_AXIS.run(&c, &args)?;
        for (field, expected) in [("a", 0), ("b", 0), ("c", 1), ("d", 0)] {
            assert_eq!(
                c.sympify_expr(&attr::get(&c, &result, field)?)?,
                core.integer(expected)
            );
        }
    }
    Ok(())
}
