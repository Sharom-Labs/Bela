use super::*;

#[test]
fn vector_geometry_uses_owning_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let cls = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let make =
            |parts: [i64; 4]| base::construct(&c, &cls, parts.map(Value::int).to_vec(), vec![]);
        let left = make([0, 1, 0, 0])?;
        let right = make([0, 0, 1, 0])?;
        let third = make([0, 1, 1, 0])?;
        let args = crate::bind(
            &QUATERNION_VECTOR_COPLANAR,
            vec![cls, left.clone(), right.clone(), third],
            Vec::<(String, Value)>::new(),
        )?;
        assert!(matches!(
            QUATERNION_VECTOR_COPLANAR.run(&c, &args)?,
            Value::Bool(true)
        ));
        let args = crate::bind(
            &QUATERNION_ORTHOGONAL,
            vec![left, right],
            Vec::<(String, Value)>::new(),
        )?;
        assert!(matches!(
            QUATERNION_ORTHOGONAL.run(&c, &args)?,
            Value::Bool(true)
        ));
    }
    Ok(())
}
