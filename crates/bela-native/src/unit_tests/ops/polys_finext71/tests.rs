use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn standalone_finite_leaf_unit_and_expression_protocols() {
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    for base in [Dom::ZZ, Dom::QQ] {
        let domain = Dom::FinExt(std::sync::Arc::new(bela_polys::finext::FinExtDom {
            modulus: vec![base.one(), base.zero(), base.one()],
            dom: base.clone(),
            symbol: c.core.expr_gen(&c.core.symbol("x")),
            mod_str: "x**2 + 1".into(),
        }));
        let element = |rep| Value::element(&domain, bela_polys::finext::ext(rep));
        let run = |op: &'static Op, args| {
            op.run(
                &c,
                &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
            )
        };
        let one = element(vec![base.one()]);
        assert!(matches!(
            run(&IS_UNIT, vec![Value::Domain(domain.clone()), one]).unwrap(),
            Value::Bool(true)
        ));
        let x = element(vec![base.one(), base.zero()]);
        let unit = run(&IS_UNIT, vec![Value::Domain(domain.clone()), x.clone()]).unwrap();
        assert!(if base == Dom::QQ {
            matches!(unit, Value::Bool(true))
        } else {
            matches!(unit, Value::None)
        });
        let expression = run(&AS_EXPR, vec![x]).unwrap();
        assert_eq!(c.host.to_str(&expression).unwrap(), "x");
    }
}
