use super::*;
#[allow(unused_imports)]
use bela_algebras::prelude::*;

#[test]
fn euler_rotations_keep_the_callers_symbol_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let angle = core.symbol("caller_angle");
        for (angles, seq, axes, extrinsic) in [
            (
                vec![angle.clone(), core.zero(), core.zero()],
                "xyz",
                [0, 1, 2],
                true,
            ),
            (
                vec![angle.clone(), core.zero(), core.zero()],
                "XYZ",
                [0, 1, 2],
                false,
            ),
            (
                vec![angle.clone(), core.zero(), angle],
                "xyx",
                [0, 1, 0],
                true,
            ),
        ] {
            let result = attr::call(
                &c,
                &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
                "from_euler",
                vec![
                    Value::List(angles.iter().cloned().map(Value::Expr).collect()),
                    Value::str(seq),
                ],
            )?;
            let expected =
                core.quaternion_from_euler(&angles.clone().try_into().unwrap(), axes, extrinsic)?;
            for (field, expected) in [
                ("a", expected.a),
                ("b", expected.b),
                ("c", expected.c),
                ("d", expected.d),
            ] {
                assert_eq!(
                    c.sympify_expr(&attr::get(&c, &result, field)?)?,
                    core.trigsimp(&expected, "matching", false)?
                );
            }
        }
    }
    Ok(())
}
