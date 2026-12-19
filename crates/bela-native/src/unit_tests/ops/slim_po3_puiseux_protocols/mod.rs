//! Source Puiseux protocols and deferred monomial conversion helpers.
use super::run;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, slot};
use crate::ops::slim_po3_puiseux_protocols::*;
use crate::ops::slim_po3_puiseux_state::{POLY_CLASS, RING_CLASS};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

fn owner(c: &Ctx<'_>) -> Value {
    base::construct(
        c,
        &Value::ClassIdentity(RING_CLASS.identity()),
        vec![Value::str("puiseux_protocol_x"), Value::Domain(Dom::QQ)],
        vec![],
    )
    .unwrap()
}
#[test]
fn source_puiseux_language_protocols_retain_parent_and_identity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = owner(&c);
    let gens = attr::get(&c, &ring, "gens").unwrap();
    let x = slot::get_item(&c, &gens, &Value::int(0)).unwrap();
    let positive = run(&c, &POLY_POS, vec![x.clone()]).unwrap();
    assert!(c.host.same_object(&positive, &x));
    let negative = run(&c, &POLY_NEG, vec![x.clone()]).unwrap();
    assert!(
        c.host
            .same_object(&ring, &attr::get(&c, &negative, "ring").unwrap())
    );
    let length = run(&c, &POLY_LEN, vec![negative.clone()]).unwrap();
    assert!(crate::native_eq(&length, &Value::int(1)));
    assert!(
        c.host
            .truthy(&attr::get(&c, &negative, "is_term").unwrap())
            .unwrap()
    );
    let iterator = run(&c, &POLY_ITER, vec![negative.clone()]).unwrap();
    let monom = c.host.next_object(&iterator).unwrap().unwrap();
    let coefficient = run(&c, &POLY_GETITEM, vec![negative, monom]).unwrap();
    assert_eq!(
        crate::elements::convert(&c, &coefficient, &Dom::QQ).unwrap(),
        Dom::QQ.from_int(-1)
    );
    assert!(c.host.next_object(&iterator).unwrap().is_none());
    let repr = run(&c, &RING_REPR, vec![ring.clone()]).unwrap();
    assert_eq!(
        c.host.to_str(&repr).unwrap(),
        "PuiseuxRing((puiseux_protocol_x,), QQ)"
    );
    let one = run(&c, &RING_CALL, vec![ring.clone(), Value::int(1)]).unwrap();
    assert!(
        c.host
            .same_object(&ring, &attr::get(&c, &one, "ring").unwrap())
    );
    let equal = run(&c, &RING_EQ, vec![ring.clone(), owner(&c)]).unwrap();
    assert!(c.host.truthy(&equal).unwrap());
    assert!(matches!(
        run(&c, &RING_EQ, vec![ring, Value::int(1)]).unwrap(),
        Value::NotImplemented
    ));
}

#[test]
fn monomial_conversion_preserves_all_shift_and_denominator_branches() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let class = Value::ClassIdentity(POLY_CLASS.identity());
    for has_shift in [false, true] {
        for has_ns in [false, true] {
            let shift = if has_shift {
                Value::Tuple(vec![Value::int(1)])
            } else {
                Value::None
            };
            let ns = if has_ns {
                Value::Tuple(vec![Value::int(2)])
            } else {
                Value::None
            };
            let rational = run(
                &c,
                &MONOM_FROMINT,
                vec![
                    class.clone(),
                    Value::Tuple(vec![Value::int(4)]),
                    shift.clone(),
                    ns.clone(),
                ],
            )
            .unwrap();
            let entry = slot::get_item(&c, &rational, &Value::int(0)).unwrap();
            let expected = num_rational::BigRational::new(
                (if has_shift { 3 } else { 4 }).into(),
                (if has_ns { 2 } else { 1 }).into(),
            );
            assert_eq!(
                crate::elements::convert(&c, &entry, &Dom::QQ).unwrap(),
                Coef::Rat(expected)
            );
            let integers = run(&c, &MONOM_TOINT, vec![class.clone(), rational, shift, ns]).unwrap();
            let entry = slot::get_item(&c, &integers, &Value::int(0)).unwrap();
            assert!(crate::native_eq(&entry, &Value::int(4)));
        }
    }
}

#[test]
fn monomial_helpers_honor_zip_rebinding_and_defer_the_generator_body() {
    use crate::op::{Ty, pos};
    use crate::{Host, Op};
    use std::cell::RefCell;
    static ZIP: Op = Op::function(
        "_po3_probe_zip",
        "_po3_probe_zip",
        &[
            pos("self", Ty::Any),
            pos("first", Ty::Any),
            pos("second", Ty::Any),
        ],
        Ty::Any,
        |_c, _a| {
            Ok(Value::List(vec![Value::Tuple(vec![
                Value::int(7),
                Value::int(2),
            ])]))
        },
    );
    static TUPLE: Op = Op::function(
        "_po3_probe_tuple",
        "_po3_probe_tuple",
        &[pos("self", Ty::Any), pos("iterable", Ty::Any)],
        Ty::Any,
        |_c, a| Ok(a.value(1)),
    );
    #[derive(Default)]
    struct Scope(RefCell<Vec<String>>);
    impl Host for Scope {
        fn module_value(&self, _module: &str, name: &str, native: Value) -> crate::Result<Value> {
            self.0.borrow_mut().push(name.into());
            Ok(match name {
                "tuple" => crate::object::callable::bound(Value::None, &TUPLE),
                "zip" => crate::object::callable::bound(Value::None, &ZIP),
                _ => native,
            })
        }
    }
    let scope = Scope::default();
    let c = Ctx::new(Context::global(), &scope);
    // The rebound zip ignores its non-iterable first argument. Eagerly
    // iterating the original arguments would fail before the callback.
    let generator = run(
        &c,
        &MONOM_FROMINT,
        vec![
            Value::ClassIdentity(POLY_CLASS.identity()),
            Value::int(999),
            Value::None,
            Value::Tuple(vec![Value::int(2)]),
        ],
    )
    .unwrap();
    assert_eq!(&*scope.0.borrow(), &["tuple", "zip"]);
    let item = crate::with_iter_host(&scope, || c.host.next_object(&generator))
        .unwrap()
        .unwrap();
    assert_eq!(
        crate::elements::convert(&c, &item, &Dom::QQ).unwrap(),
        Coef::Rat(num_rational::BigRational::new(7.into(), 2.into()))
    );
    assert_eq!(&*scope.0.borrow(), &["tuple", "zip", "QQ"]);
    assert!(
        crate::with_iter_host(&scope, || c.host.next_object(&generator))
            .unwrap()
            .is_none()
    );
}
