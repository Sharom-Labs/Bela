//! Shared symmetrization keeps source results and copy-result observations.
use super::{ring, run};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    attr,
    callable::{self, Function},
    slot,
};
use crate::op::{Ty, pos};
use crate::{Arith, Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
fn generator(c: &Ctx<'_>, parent: &Value, index: i64) -> Value {
    slot::get_item(
        c,
        &attr::get(c, parent, "gens").unwrap(),
        &Value::int(index),
    )
    .unwrap()
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Value {
    crate::raw_ops::binary(c, op, a, b).unwrap()
}
#[test]
fn source_symmetrization_reconstructs_symmetric_and_remainder_terms() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "symmetrize_native_x,symmetrize_native_y");
    let x = generator(&c, &parent, 0);
    let y = generator(&c, &parent, 1);
    let xx = binary(&c, Arith::Mul, &x, &x);
    let yy = binary(&c, Arith::Mul, &y, &y);
    for op in [Arith::Add, Arith::Sub] {
        let f = binary(&c, op, &xx, &yy);
        let result = run(
            &c,
            &crate::ops::slim_po3_symmetrize::SYMMETRIZE,
            vec![f.clone()],
        )
        .unwrap();
        let values = c.host.tuple_items(&result).unwrap();
        assert_eq!(values.len(), 3);
        for value in &values[..2] {
            assert!(
                c.host
                    .same_object(&parent, &attr::get(&c, value, "ring").unwrap())
            );
        }
        let composed = run(
            &c,
            &crate::ops::slim_po3_compose::COMPOSE,
            vec![values[0].clone(), values[2].clone()],
        )
        .unwrap();
        let rebuilt = binary(&c, Arith::Add, &composed, &values[1]);
        assert!(crate::object::compare::equal(&c, &rebuilt, &f).unwrap());
        assert_eq!(c.truthy(&values[1]).unwrap(), matches!(op, Arith::Sub));
    }
}
static COPIED: Op = Op::function(
    "_symmetrize_test_copy",
    "sympy_bela._tests.symmetrize_copy",
    &[pos("env", Ty::Any)],
    Ty::Any,
    |_, a| Ok(a.value(0)),
)
.borrow_objects();
#[test]
fn source_symmetrization_observes_the_copy_result_parent_before_arity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "symmetrize_copy_native_x");
    let x = generator(&c, &parent, 0);
    let other = ring(&c, "");
    let copied = attr::get(&c, &other, "one").unwrap();
    let copy = callable::function(Function {
        op: &COPIED,
        captures: copied.clone(),
        capture_names: &["copied"],
        defaults: vec![],
        name: "copy",
        qualname: "copy",
        module: "sympy_bela._tests",
    });
    attr::set(&c, &x, "copy", copy).unwrap();
    let result = run(&c, &crate::ops::slim_po3_symmetrize::SYMMETRIZE, vec![x]).unwrap();
    let values = c.host.tuple_items(&result).unwrap();
    assert!(c.host.same_object(&copied, &values[0]));
    assert!(
        c.host
            .same_object(&other, &attr::get(&c, &values[1], "ring").unwrap())
    );
    assert!(!c.truthy(&values[1]).unwrap());
    assert!(
        crate::object::iter::items(&c, &values[2])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn intrinsic_symmetrization_keeps_named_generator_carriers() {
    use std::sync::Arc;
    use bela_polys::{
        domain::{Coef, Dom},
        rings::{Gen, PolyRing, SPoly},
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = PolyRing::new(
        vec![
            Gen::named("intrinsic_symm_x"),
            Gen::named("intrinsic_symm_y"),
        ],
        Dom::QQ,
    );
    let x = SPoly::generator(&parent, 0);
    let y = SPoly::generator(&parent, 1);
    let original = x.mul(&x).add(&y.mul(&y));
    let f = Value::element(&Dom::Poly(parent), Coef::Poly(Arc::new(original.clone())));
    let result = run(&c, &crate::ops::slim_po3_symmetrize::SYMMETRIZE, vec![f]).unwrap();
    let parts = c.host.tuple_items(&result).unwrap();
    assert!(!c.truthy(&parts[1]).unwrap());
    let rebuilt = run(
        &c,
        &crate::ops::slim_po3_compose::COMPOSE,
        vec![parts[0].clone(), parts[2].clone()],
    )
    .unwrap();
    let Some((_, Coef::Poly(poly))) = crate::elements::element_of(&c, &rebuilt).unwrap() else {
        panic!("polynomial carrier")
    };
    assert_eq!(*poly, original);
}
