//! Source quotients run with NativeHost as well as runtime views.
use super::{ring, run};
use crate::object::{attr, slot};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn source_term_quotient_has_an_engine_only_path() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "quo_term_native_x");
    let value = attr::get(&c, &parent, "zero").unwrap();
    for (exponent, coefficient) in [(3, 2), (1, 6)] {
        slot::set_item(
            &c,
            &value,
            Value::Tuple(vec![Value::int(exponent)]),
            Value::int(coefficient),
        )
        .unwrap();
    }
    let result = run(
        &c,
        &crate::ops::slim_po3_quo_term::QUO_TERM,
        vec![
            value,
            Value::Tuple(vec![Value::Tuple(vec![Value::int(1)]), Value::int(2)]),
        ],
    )
    .unwrap();
    let Some((Dom::Poly(_), Coef::Poly(poly))) = crate::elements::element_of(&c, &result).unwrap()
    else {
        panic!("polynomial")
    };
    assert_eq!(
        poly.evaluate_univariate(&Dom::QQ.from_int(2)),
        Dom::QQ.from_int(7)
    );
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
    );
}
