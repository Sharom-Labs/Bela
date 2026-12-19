//! Parent reductions and source generator operations without a runtime.
use super::{ring, run};
use crate::object::{attr, slot};
use crate::{Ctx, NativeHost, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_polys::domain::{Coef, Dom};

#[test]
fn parent_reductions_and_extensions_have_an_engine_only_path() {
    use crate::ops::slim_po3_parent_operations::{ADD, ADD_GENS, COMPOSE, MUL};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "parent_operations_x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    for (operation, expected) in [(&ADD, 5), (&MUL, 6)] {
        let result = run(
            &c,
            operation,
            vec![parent.clone(), Value::List(vec![x.clone(), Value::int(3)])],
        )
        .unwrap();
        let Some((Dom::Poly(_), Coef::Poly(poly))) =
            crate::elements::element_of(&c, &result).unwrap()
        else {
            panic!("polynomial")
        };
        assert_eq!(
            poly.evaluate_univariate(&Dom::QQ.from_int(2)),
            Dom::QQ.from_int(expected)
        );
    }
    let result = run(
        &c,
        &ADD_GENS,
        vec![
            parent.clone(),
            Value::Tuple(vec![Value::Expr(c.core.symbol("parent_operations_y"))]),
        ],
    )
    .unwrap();
    let definition = crate::ops::polys::ring_general14::definition(&c, &result).unwrap();
    assert_eq!(definition.ngens(), 2);
    let unchanged = run(&c, &COMPOSE, vec![parent.clone(), parent.clone()]).unwrap();
    assert!(c.host.same_object(&parent, &unchanged));
}

#[test]
fn parent_drop_to_ground_injects_removed_not_retained_generators() {
    use crate::ops::slim_po3_parent_operations::DROP_TO_GROUND;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "parent_drop_x,parent_drop_y");
    let gens = attr::get(&c, &parent, "gens").unwrap();
    let y = slot::get_item(&c, &gens, &Value::int(1)).unwrap();
    let dropped = run(&c, &DROP_TO_GROUND, vec![parent, y]).unwrap();
    let symbols =
        crate::object::iter::items(&c, &attr::get(&c, &dropped, "symbols").unwrap()).unwrap();
    assert_eq!(symbols.len(), 1);
    assert_eq!(c.host.to_str(&symbols[0]).unwrap(), "parent_drop_x");
    assert_eq!(
        c.host
            .to_str(&attr::get(&c, &dropped, "domain").unwrap())
            .unwrap(),
        "QQ[parent_drop_y]"
    );
}

#[test]
fn native_hash_slot_preserves_fitting_results_and_remaps_minus_one() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "native_hash_slot_x");
    for (returned, expected) in [(isize::MAX as i64, isize::MAX as i64), (-1, -2)] {
        attr::set(&c, &parent, "_hash", Value::int(returned)).unwrap();
        assert_eq!(crate::object::key::hash(&parent).unwrap(), expected);
    }
}
