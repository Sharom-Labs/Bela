//! Source pseudo-division and intrinsic carrier parity.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, slot};
use crate::ops::slim_po3_pseudo::{PDIV, PEXQUO, PQUO, PREM};
use crate::{Arith, Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};
fn arithmetic(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Value {
    crate::raw_ops::binary(c, op, a, b).unwrap()
}
fn evaluate(c: &Ctx<'_>, value: &Value) -> Coef {
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(c, value).unwrap() else {
        panic!("polynomial")
    };
    poly.evaluate_in(0, &Dom::QQ.from_int(2))
        .evaluate_univariate(&Dom::QQ.from_int(3))
}
#[test]
fn source_pseudo_quotients_and_remainders_keep_the_original_parent() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "pseudo_x,pseudo_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let f = arithmetic(
        &c,
        Arith::Add,
        &arithmetic(&c, Arith::Mul, &x, &x),
        &arithmetic(&c, Arith::Mul, &x, &y),
    );
    let g = arithmetic(
        &c,
        Arith::Mul,
        &Value::int(2),
        &arithmetic(&c, Arith::Add, &x, &y),
    );
    let qr = run(&c, &PDIV, vec![f.clone(), g.clone()]).unwrap();
    let qr = crate::ops::slim_po3_monomials::unpack(&c, &qr, 2).unwrap();
    assert_eq!(evaluate(&c, &qr[0]), Dom::QQ.from_int(4));
    assert_eq!(evaluate(&c, &qr[1]), Dom::QQ.from_int(0));
    for value in &qr {
        assert!(
            c.host
                .same_object(&parent, &attr::get(&c, value, "ring").unwrap())
        );
    }
    for op in [&PQUO, &PEXQUO] {
        let q = run(&c, op, vec![f.clone(), g.clone()]).unwrap();
        assert_eq!(evaluate(&c, &q), Dom::QQ.from_int(4));
    }
    let r = run(&c, &PREM, vec![f.clone(), g]).unwrap();
    assert_eq!(evaluate(&c, &r), Dom::QQ.from_int(0));
    let h = arithmetic(
        &c,
        Arith::Mul,
        &Value::int(2),
        &arithmetic(&c, Arith::Add, &x, &Value::int(1)),
    );
    let error = run(&c, &PEXQUO, vec![f.clone(), h.clone()]).unwrap_err();
    let crate::NativeError::Raised { class, args, .. } = error else {
        panic!("source exception")
    };
    assert_eq!(class, "ExactQuotientFailed");
    assert!(c.host.same_object(&args[0], &f));
    assert!(c.host.same_object(&args[1], &h));
}
#[test]
fn source_pseudo_low_degree_results_keep_integer_quotient_and_receiver_alias() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "pseudo_low_x,pseudo_low_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let divisor = arithmetic(&c, Arith::Mul, &y, &y);
    let r = run(&c, &PREM, vec![x.clone(), divisor.clone(), y.clone()]).unwrap();
    assert!(c.host.same_object(&r, &x));
    let qr = run(&c, &PDIV, vec![x.clone(), divisor, y.clone()]).unwrap();
    let qr = crate::ops::slim_po3_monomials::unpack(&c, &qr, 2).unwrap();
    assert!(crate::native_eq(&qr[0], &Value::int(1)));
    assert!(c.host.same_object(&qr[1], &x));
    let zero = attr::get(&c, &parent, "zero").unwrap();
    let error = run(&c, &PREM, vec![x, zero, y]).unwrap_err();
    assert_eq!(
        crate::error::exception_class(&error),
        Some("ZeroDivisionError")
    );
}
#[test]
fn intrinsic_pseudo_division_uses_the_shared_kernel_and_keeps_low_degree_integer() {
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("pseudo_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let f = Value::element(&Dom::Poly(parent.clone()), Coef::Poly(Arc::new(x.clone())));
    let g = Value::element(&Dom::Poly(parent), Coef::Poly(Arc::new(x.pow(2))));
    let qr = run(&c, &PDIV, vec![f, g]).unwrap();
    assert!(crate::native_eq(
        &slot::get_item(&c, &qr, &Value::int(0)).unwrap(),
        &Value::int(0)
    ));
}

#[test]
fn source_subresultants_retain_original_prefix_and_sparse_remainder() {
    use crate::ops::slim_po3_pseudo::SUBRESULTANTS;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "subres_source_x,subres_source_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let xy = arithmetic(&c, Arith::Mul, &x, &y);
    let f = arithmetic(&c, Arith::Add, &arithmetic(&c, Arith::Mul, &x, &xy), &xy);
    let g = arithmetic(&c, Arith::Add, &x, &y);
    let result = run(&c, &SUBRESULTANTS, vec![f.clone(), g.clone()]).unwrap();
    let values = crate::object::iter::items(&c, &result).unwrap();
    assert_eq!(values.len(), 3);
    assert!(c.host.same_object(&values[0], &f));
    assert!(c.host.same_object(&values[1], &g));
    assert_eq!(evaluate(&c, &values[2]), Dom::QQ.from_int(18));
    let zero = attr::get(&c, &parent, "zero").unwrap();
    let result = run(&c, &SUBRESULTANTS, vec![zero.clone(), f.clone()]).unwrap();
    let values = crate::object::iter::items(&c, &result).unwrap();
    assert!(c.host.same_object(&values[0], &f));
    assert!(crate::native_eq(&values[1], &Value::int(1)));
    let result = run(&c, &SUBRESULTANTS, vec![zero.clone(), zero]).unwrap();
    assert!(crate::native_eq(
        &result,
        &Value::List(vec![Value::int(0), Value::int(0)])
    ));
}

#[test]
fn intrinsic_exact_pseudo_quotient_uses_the_remainder_carrier_without_host_attributes() {
    use std::sync::Arc;
    use bela_polys::rings::{Gen, PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(vec![Gen::named("pseudo_exact_intrinsic_x")], Dom::QQ);
    let x = SPoly::generator(&parent, 0);
    let wrap = |poly| Value::element(&Dom::Poly(parent.clone()), Coef::Poly(Arc::new(poly)));
    let x_value = wrap(x.clone());
    let quotient = run(&c, &PEXQUO, vec![wrap(x.pow(2)), x_value.clone()]).unwrap();
    let Some((_, Coef::Poly(polynomial))) = crate::elements::element_of(&c, &quotient).unwrap()
    else {
        panic!("intrinsic polynomial quotient")
    };
    assert_eq!(polynomial.as_ref(), &x);
    // Exception formatting needs expression generators, as real adapters
    // supply; NamedGen intentionally has no expression projection.
    let source_parent = ring(&c, "pseudo_exact_error_x");
    let (parent, _) = c.poly_ring(&source_parent).unwrap().unwrap();
    let x = SPoly::generator(&parent, 0);
    let wrap = |poly| Value::element(&Dom::Poly(parent.clone()), Coef::Poly(Arc::new(poly)));
    let nonexact = run(
        &c,
        &PEXQUO,
        vec![wrap(x.add(&SPoly::one(&parent))), wrap(x)],
    )
    .unwrap_err();
    assert_eq!(
        crate::error::exception_class(&nonexact),
        Some("ExactQuotientFailed")
    );
}
