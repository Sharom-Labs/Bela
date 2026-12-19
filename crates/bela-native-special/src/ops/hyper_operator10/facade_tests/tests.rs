use super::*;
use crate::ValueExt as _;
use crate::object::base;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn native_polynomial_composition_and_unused_callback() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let x = c.core.symbol("x");
    let z = Value::Expr(c.core.symbol("z"));
    for (expression, callback, expected) in [
        (x.clone(), Value::Class("sin".into()), "sin(z)"),
        (c.core.integer(3), Value::None, "3*z"),
    ] {
        let options = bela_polytools::options::PolyOpts {
            gens: vec![x.clone()],
            ..Default::default()
        };
        let poly = Value::poly(c.core.poly_new_opts(&expression, &options).unwrap(), false);
        let owner =
            base::construct(&c, &Value::ClassIdentity(CLASS.identity()), vec![], vec![]).unwrap();
        attr::set(&c, &owner, "_poly", poly).unwrap();
        let result = attr::call(&c, &owner, "apply", vec![z.clone(), callback]).unwrap();
        assert_eq!(result.py_repr().unwrap(), expected);
    }
}
