use super::*;
use crate::object::{base, iter};
#[allow(unused_imports)]
use bela_algebras::prelude::*;

#[test]
fn axis_components_keep_the_callers_symbol_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        for scalar in [-1, 1] {
            let symbol = core.symbol("axis_component");
            let q = base::construct(
                &c,
                &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
                vec![
                    Value::int(scalar),
                    Value::Expr(symbol.clone()),
                    Value::int(0),
                    Value::int(0),
                ],
                vec![],
            )?;
            let args = crate::bind(
                &QUATERNION_TO_AXIS_ANGLE,
                vec![q],
                Vec::<(String, Value)>::new(),
            )?;
            let result = QUATERNION_TO_AXIS_ANGLE.run(&c, &args)?;
            let result = iter::items(&c, &result)?;
            let axis = iter::items(&c, &result[0])?;
            let expected_q = bela_algebras::quaternion::Quaternion {
                a: core.integer(scalar),
                b: symbol,
                c: core.zero(),
                d: core.zero(),
                real_field: true,
                norm: None,
            };
            let (expected_axis, expected_angle) = core.quaternion_to_axis_angle(&expected_q)?;
            for (value, expected) in axis.iter().zip(expected_axis) {
                assert_eq!(c.sympify_expr(value)?, expected);
            }
            assert_eq!(c.sympify_expr(&result[1])?, expected_angle);
        }
    }
    Ok(())
}
