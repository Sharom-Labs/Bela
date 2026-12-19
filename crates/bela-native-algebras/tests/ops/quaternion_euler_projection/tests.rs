use super::*;
#[allow(unused_imports)]
use bela_algebras::prelude::*;

#[test]
fn euler_projection_keeps_the_callers_symbol_context() -> Result<()> {
    bela_engine::install_all();
    for core in [bela_core::Context::new(), bela_core::Context::new()] {
        let c = Ctx::new(&core, &crate::NativeHost);
        let parts = [
            core.one(),
            core.symbol("caller_component"),
            core.integer(3),
            core.integer(4),
        ];
        let q = base::construct(
            &c,
            &Value::ClassIdentity(super::super::quaternion_object::QUATERNION.identity()),
            parts.iter().cloned().map(Value::Expr).collect(),
            vec![],
        )?;
        let expected_q = bela_algebras::quaternion::Quaternion {
            a: parts[0].clone(),
            b: parts[1].clone(),
            c: parts[2].clone(),
            d: parts[3].clone(),
            real_field: true,
            norm: None,
        };
        for (seq, axes, extrinsic) in [("xyz", [0, 1, 2], true), ("XYX", [0, 1, 0], false)] {
            for (addition, avoid) in [(true, false), (false, false), (true, true), (false, true)] {
                let result = attr::call(
                    &c,
                    &q,
                    "to_euler",
                    vec![Value::str(seq), Value::Bool(addition), Value::Bool(avoid)],
                )?;
                let result = crate::object::iter::items(&c, &result)?;
                let expected =
                    core.quaternion_to_euler(&expected_q, axes, extrinsic, addition, avoid)?;
                for (value, expected) in result.iter().zip(expected) {
                    assert_eq!(c.sympify_expr(value)?, expected);
                }
            }
        }
    }
    Ok(())
}
