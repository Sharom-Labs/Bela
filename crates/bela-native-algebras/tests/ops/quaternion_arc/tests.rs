use super::*;

#[test]
fn arc_uses_owning_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let cls = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let left = base::construct(&c, &cls, [1, 4, 4, 4].map(Value::int).to_vec(), vec![])?;
        let right = base::construct(&c, &cls, [3, 8, 8, 8].map(Value::int).to_vec(), vec![])?;
        let args = crate::bind(
            &QUATERNION_ARC_COPLANAR,
            vec![left, right],
            Vec::<(String, Value)>::new(),
        )?;
        assert!(matches!(
            QUATERNION_ARC_COPLANAR.run(&c, &args)?,
            Value::Bool(true)
        ));
    }
    Ok(())
}
