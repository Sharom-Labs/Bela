use super::*;
use crate::object::attr;
use bela_parsing::sympy;

#[test]
fn axis_angle_uses_owning_context() -> Result<()> {
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let class = Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity());
        let angle = Value::Expr(
            sympy::parse_expr(&core, "pi")
                .map_err(|error| crate::error::owner_error("parsing.error/v1", error))?,
        );
        let vector = Value::Tuple(vec![Value::int(1), Value::int(0), Value::int(0)]);
        let args = crate::bind(
            &QUATERNION_FROM_AXIS_ANGLE,
            vec![class, vector, angle],
            Vec::<(String, Value)>::new(),
        )?;
        let result = QUATERNION_FROM_AXIS_ANGLE.run(&c, &args)?;
        let components = iter::items(&c, &attr::get(&c, &result, "args")?)?;
        assert_eq!(components.len(), 4);
        for (component, expected) in components.iter().zip([0, 1, 0, 0]) {
            assert_eq!(c.sympify_expr(component)?, core.integer(expected));
        }
    }
    Ok(())
}
