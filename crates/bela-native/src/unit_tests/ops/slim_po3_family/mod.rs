//! Source-state constructor spike, linked with the complete facade table.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "../slim_po3_call/mod.rs"]
mod application;
#[path = "../slim_po3_boundary/mod.rs"]
mod boundary;
#[path = "../slim_po3_coeff_wrt/mod.rs"]
mod coefficient_selection;
#[path = "../slim_po3_compose/mod.rs"]
mod composition;
#[path = "../../../../../bela-native-polys/tests/ops/polys/domains/compound_domain_owned/mod.rs"]
mod compound_domains;
#[path = "../slim_po3_diff/mod.rs"]
mod differentiation;
#[path = "../slim_po3_division_slots/mod.rs"]
mod division_slots;
#[path = "../slim_po3_element_drop/mod.rs"]
mod element_drop;
#[path = "../slim_po3_evaluate/mod.rs"]
mod evaluation;
#[path = "../slim_po3_expressions/mod.rs"]
mod expressions;
#[path = "../slim_po3_factories/mod.rs"]
mod factories;
#[path = "../slim_po3_field_builders/mod.rs"]
mod field_builders;
#[path = "../slim_po3_hash/mod.rs"]
mod hashing;
#[path = "../slim_po3_parent_coercion/mod.rs"]
mod parent_coercion;
#[path = "../slim_po3_parent_operations/mod.rs"]
mod parent_operations;
#[path = "../slim_po3_parent_printing/mod.rs"]
mod parent_printing;
#[path = "../../../../../bela-native-polys/tests/ops/polys/rings/parent_methods/mod.rs"]
mod parent_producers;
#[path = "../slim_po3_pseudo/mod.rs"]
mod pseudo_division;
#[path = "../slim_po3_publish/mod.rs"]
mod publication;
#[path = "../../../../../bela-native-polys/tests/ops/polys/series/puiseux_general14/mod.rs"]
mod puiseux_codec;
#[path = "../slim_po3_puiseux_protocols/mod.rs"]
mod puiseux_protocols;
#[path = "../slim_po3_subtract/mod.rs"]
mod subtraction;
#[path = "../slim_po3_symmetrize/mod.rs"]
mod symmetrization;
#[path = "../slim_po3_mul_term/mod.rs"]
mod term_multiplication;
#[path = "../slim_po3_quo_term/mod.rs"]
mod term_quotient;
use crate::object::{attr, instance, slot};
use crate::ops::polys::ring_general14::CLASS;
use crate::{Ctx, NativeHost, Op, Value};
use bela_core::Context;
pub use bela_native_polys::ops::slim_po3_family::*;
use bela_polys::domain::Dom;

fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> crate::Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
fn ring(c: &Ctx<'_>, names: &str) -> Value {
    run(
        c,
        &RING_NEW,
        vec![
            Value::ClassIdentity(CLASS.identity()),
            Value::str(names),
            Value::Domain(Dom::QQ),
        ],
    )
    .unwrap()
}
#[test]
fn lexical_monomial_functions_are_native_and_keep_negative_exponents() {
    use crate::ops::slim_po3_monomials::{LDIV, MUL};
    let c = Ctx::new(Context::global(), &NativeHost);
    let env = Value::Tuple(vec![Value::int(1)]);
    for (op, expected) in [(&MUL, Value::int(-1)), (&LDIV, Value::int(-5))] {
        let result = run(
            &c,
            op,
            vec![
                env.clone(),
                Value::Tuple(vec![Value::int(-3)]),
                Value::Tuple(vec![Value::int(2)]),
            ],
        )
        .unwrap();
        assert!(crate::native_eq(&result, &Value::Tuple(vec![expected])));
    }
}
#[test]
fn monomial_unpacking_stops_at_the_first_excess_item() {
    use crate::ops::slim_po3_monomials::MUL;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let iterator = Value::iter(move || {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(Some(Value::int(1)))
    });
    let error = run(
        &c,
        &MUL,
        vec![Value::Tuple(vec![Value::int(1)]), iterator, Value::None],
    )
    .unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}
#[test]
fn constructor_creates_source_instance_and_live_canonical_fields() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let r = ring(&c, "x");
    assert!(instance::of(&r).is_some());
    let dict = attr::get(&c, &r, "__dict__").unwrap();
    slot::set_item(&c, &dict, Value::str("ngens"), Value::int(17)).unwrap();
    assert!(crate::native_eq(
        &attr::get(&c, &r, "ngens").unwrap(),
        &Value::int(17)
    ));
    let alias = attr::get(&c, &r, "__dict__").unwrap();
    assert!(c.host.same_object(&dict, &alias));
}
#[test]
fn constructed_generator_retains_source_parent_identity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let r = ring(&c, "x");
    let generators = attr::get(&c, &r, "gens").unwrap();
    let x = slot::get_item(&c, &generators, &Value::int(0)).unwrap();
    let parent = attr::get(&c, &x, "ring").unwrap();
    assert!(c.host.same_object(&r, &parent));
}
#[test]
fn stored_monomial_function_captures_constructor_arity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let r = ring(&c, "x");
    attr::set(&c, &r, "ngens", Value::int(17)).unwrap();
    let result = attr::call(
        &c,
        &r,
        "monomial_mul",
        vec![
            Value::Tuple(vec![Value::int(2)]),
            Value::Tuple(vec![Value::int(3)]),
        ],
    )
    .unwrap();
    assert!(crate::native_eq(
        &result,
        &Value::Tuple(vec![Value::int(5)])
    ));
}
#[test]
fn puiseux_projection_reads_the_current_source_fields() {
    use crate::ops::slim_po3_puiseux_state::{NEW_RAW, POLY_CLASS, snapshot};
    let c = Ctx::new(Context::global(), &NativeHost);
    let r = ring(&c, "x");
    let x = slot::get_item(&c, &attr::get(&c, &r, "gens").unwrap(), &Value::int(0)).unwrap();
    let p = run(
        &c,
        &NEW_RAW,
        vec![
            Value::ClassIdentity(POLY_CLASS.identity()),
            r,
            x,
            Value::None,
            Value::None,
        ],
    )
    .unwrap();
    let first = snapshot(&c, &p).unwrap().unwrap();
    attr::set(&c, &p, "monom", Value::Tuple(vec![Value::int(1)])).unwrap();
    let second = snapshot(&c, &p).unwrap().unwrap();
    assert!(!first.p.is_one());
    assert!(second.p.is_one());
}

#[test]
fn source_reducer_keeps_dictionary_size_changed_failure() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let r = ring(&c, "x");
    let error = run(&c, &RING_GETSTATE, vec![r]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("RuntimeError"));
    assert!(
        error
            .to_string()
            .contains("dictionary changed size during iteration")
    );
}

#[test]
fn mathematical_snapshots_keep_the_exact_source_parent() {
    use crate::ops::polys::{parents, ring_general14};
    use std::sync::Arc;
    use bela_polys::{domain::Coef, rings::SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let first = ring(&c, "x");
    let second = ring(&c, "x");
    let first_core = ring_general14::snapshot(&c, &first).unwrap().unwrap();
    let second_core = ring_general14::snapshot(&c, &second).unwrap().unwrap();
    assert!(first_core == second_core);
    assert!(!Arc::ptr_eq(&first_core, &second_core));
    for (source, core) in [(first, first_core), (second, second_core)] {
        let value = Value::element(
            &Dom::Poly(core.clone()),
            Coef::Poly(Arc::new(SPoly::one(&core))),
        );
        let __n16_source_258 = value;
        let Some(element) = crate::models::transport::elem(&__n16_source_258) else {
            panic!("polynomial snapshot")
        };
        let logical_parent = Value::Shared(element.parent.clone().unwrap());
        assert!(c.host.same_object(&logical_parent, &source));
        assert!(parents::source_of(&core, false).is_some());
    }
}

#[test]
fn snapshot_owner_registry_does_not_pin_either_allocation() {
    use crate::ops::polys::parents;
    use crate::shared::Shared;
    use std::sync::Arc;
    let source = Shared::new("snapshot-registry-lifetime-test", ());
    let owner = source.object();
    let owner_weak = owner.downgrade();
    let core = bela_polys::rings::PolyRing::new(vec![], Dom::QQ);
    let core_weak = Arc::downgrade(&core);
    parents::remember_source(&core, false, &owner);
    assert!(parents::source_of(&core, false).unwrap().is(&owner));
    drop(source);
    drop(owner);
    assert!(!owner_weak.is_alive());
    assert!(parents::source_of(&core, false).is_none());
    drop(core);
    assert!(core_weak.upgrade().is_none());
}

#[test]
fn snapshot_source_lease_ends_with_its_call_context() {
    use crate::ops::polys::{parents, ring_general14};
    let c = Ctx::new(Context::global(), &NativeHost);
    let source = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    for (name, value) in [
        ("symbols", Value::Tuple(vec![])),
        ("domain", Value::Domain(Dom::ZZ)),
        ("order", Value::str("lex")),
    ] {
        attr::set(&c, &source, name, value).unwrap();
    }
    let Value::Shared(owner) = &source else {
        unreachable!()
    };
    let weak = owner.downgrade();
    let core = ring_general14::snapshot(&c, &source).unwrap().unwrap();
    drop(source);
    assert!(weak.is_alive());
    assert!(parents::source_of(&core, false).is_some());
    drop(c);
    assert!(!weak.is_alive());
    assert!(parents::source_of(&core, false).is_none());
}

#[test]
fn fraction_arithmetic_publishes_source_records_with_original_parents() {
    use crate::object::base;
    use crate::ops::polys::{field_general14, fraction_element_general14};
    use crate::ops::slim_po3_fraction::{self, Binary};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    // A field source shell suffices here: construction itself is tested by the
    // coupled constructor switch. No immutable mathematical field is stored.
    let field = Value::Shared(
        instance::new(&field_general14::CLASS, field_general14::CLASS.identity()).object(),
    );
    attr::set(&c, &field, "ring", parent.clone()).unwrap();
    for name in ["symbols", "ngens", "domain", "order"] {
        attr::set(&c, &field, name, attr::get(&c, &parent, name).unwrap()).unwrap();
    }
    let generator =
        slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let value = base::construct(
        &c,
        &Value::ClassIdentity(fraction_element_general14::CLASS.identity()),
        vec![field.clone(), generator],
        vec![],
    )
    .unwrap();
    let doubled = slim_po3_fraction::binary(&c, &value, &value, Binary::Add, false).unwrap();
    assert!(instance::of(&doubled).is_some());
    assert!(
        c.host
            .same_object(&field, &attr::get(&c, &doubled, "field").unwrap())
    );
    for name in ["numer", "denom"] {
        let child = attr::get(&c, &doubled, name).unwrap();
        assert!(instance::of(&child).is_some());
        assert!(
            c.host
                .same_object(&parent, &attr::get(&c, &child, "ring").unwrap())
        );
    }
    let (_, snapshot) = fraction_element_general14::snapshot(&c, &doubled)
        .unwrap()
        .unwrap();
    let bela_polys::domain::Coef::Frac(snapshot) = snapshot else {
        panic!("small fraction")
    };
    assert!(snapshot.denom.is_one());
    assert_eq!(snapshot.numer.terms.len(), 1);
}

#[test]
fn puiseux_arithmetic_reconstructs_the_source_family() {
    use crate::ops::slim_po3_puiseux::{ADD, POWER};
    use crate::ops::slim_po3_puiseux_state::{NEW_RAW, POLY_CLASS, RING_CLASS, snapshot};
    let c = Ctx::new(Context::global(), &NativeHost);
    let polynomial_parent = ring(&c, "x");
    let parent = Value::Shared(instance::new(&RING_CLASS, RING_CLASS.identity()).object());
    attr::set(&c, &parent, "poly_ring", polynomial_parent.clone()).unwrap();
    let x = slot::get_item(
        &c,
        &attr::get(&c, &polynomial_parent, "gens").unwrap(),
        &Value::int(0),
    )
    .unwrap();
    let value = run(
        &c,
        &NEW_RAW,
        vec![
            Value::ClassIdentity(POLY_CLASS.identity()),
            parent.clone(),
            x,
            Value::None,
            Value::None,
        ],
    )
    .unwrap();
    for (op, operand) in [(&ADD, value.clone()), (&POWER, Value::int(2))] {
        let result = run(&c, op, vec![value.clone(), operand]).unwrap();
        assert!(instance::of(&result).is_some());
        assert!(
            c.host
                .same_object(&parent, &attr::get(&c, &result, "ring").unwrap())
        );
        let polynomial = attr::get(&c, &result, "poly").unwrap();
        assert!(instance::of(&polynomial).is_some());
        assert!(c.host.same_object(
            &polynomial_parent,
            &attr::get(&c, &polynomial, "ring").unwrap()
        ));
        assert!(snapshot(&c, &result).unwrap().is_some());
    }
}

#[test]
fn source_deflation_noop_retains_the_original_operand() {
    use crate::ops::slim_po3_sparse::POLYELEMENT_DEFLATE;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let result = run(&c, &POLYELEMENT_DEFLATE, vec![x.clone()]).unwrap();
    let values = slot::get_item(&c, &result, &Value::int(1)).unwrap();
    let original = slot::get_item(&c, &values, &Value::int(0)).unwrap();
    assert!(c.host.same_object(&x, &original));
}

#[test]
fn native_source_gcd_calls_an_instance_override_before_decoding_the_operand() {
    use crate::object::{callable, dict};
    use crate::op::{Ty, pos};
    use crate::ops::slim_po3_sparse::GCD;
    static OVERRIDE: Op = Op::function(
        "test_po3_cofactors_override",
        "test.po3.cofactors_override",
        &[pos("env", Ty::Any), pos("other", Ty::Any)],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), Value::None, Value::None])),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let override_method = callable::function(callable::Function {
        op: &OVERRIDE,
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "cofactors",
        qualname: "cofactors",
        module: "test",
    });
    attr::set(&c, &x, "cofactors", override_method).unwrap();
    // Not a polynomial: the override, rather than coefficient decoding,
    // owns how this argument is interpreted.
    let argument = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let result = run(&c, &GCD, vec![x, argument.clone()]).unwrap();
    assert!(c.host.same_object(&argument, &result));
}

#[test]
fn snapshot_publication_materializes_source_elements_and_container_children() {
    use crate::elements::publication;
    use crate::ops::polys::{ring_general14, sparse_element_general14};
    use std::sync::Arc;
    use bela_polys::{domain::Coef, rings::SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let core = ring_general14::snapshot(&c, &parent).unwrap().unwrap();
    let snapshot = Value::element(
        &Dom::Poly(core.clone()),
        Coef::Poly(Arc::new(SPoly::one(&core))),
    );
    let result = publication::result(
        &c,
        Value::Tuple(vec![Value::List(vec![snapshot.clone(), snapshot])]),
    )
    .unwrap();
    let list = slot::get_item(&c, &result, &Value::int(0)).unwrap();
    let source = slot::get_item(&c, &list, &Value::int(0)).unwrap();
    let repeated = slot::get_item(&c, &list, &Value::int(1)).unwrap();
    assert!(c.host.same_object(&source, &repeated));
    let state = instance::of(&source).expect("source polynomial instance");
    assert!(std::ptr::eq(
        instance::spec(&state).unwrap(),
        &sparse_element_general14::CLASS
    ));
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &source, "ring").unwrap())
    );
    let (_, coefficient) = sparse_element_general14::snapshot(&c, &source)
        .unwrap()
        .unwrap();
    let Coef::Poly(poly) = coefficient else {
        panic!("small polynomial")
    };
    assert!(poly.is_one());
}

#[test]
fn snapshot_publication_resolves_the_live_parent_builder() {
    use crate::elements::publication;
    use crate::object::callable;
    use crate::op::{Ty, pos};
    use crate::ops::polys::ring_general14;
    use std::sync::Arc;
    use bela_polys::{domain::Coef, rings::SPoly};
    static BUILDER: Op = Op::function(
        "test_po3_projection_builder",
        "test.po3.projection_builder",
        &[pos("env", Ty::Any), pos("data", Ty::Any)],
        Ty::Any,
        |c, a| slot::get_item(c, &a.value(0), &Value::int(0)),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let expected =
        Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    let builder = callable::function(callable::Function {
        op: &BUILDER,
        captures: Value::Tuple(vec![expected.clone()]),
        capture_names: &["expected"],
        defaults: vec![],
        name: "builder",
        qualname: "builder",
        module: "test",
    });
    attr::set(&c, &parent, "dtype", builder).unwrap();
    let core = ring_general14::snapshot(&c, &parent).unwrap().unwrap();
    let snapshot = Value::element(
        &Dom::Poly(core.clone()),
        Coef::Poly(Arc::new(SPoly::one(&core))),
    );
    let result = publication::leaf(&c, snapshot).unwrap();
    assert!(c.host.same_object(&expected, &result));
}

#[test]
fn polynomial_publication_keeps_backend_term_insertion_order() {
    use crate::elements::publication::polynomial_entries;
    use std::sync::Arc;
    use bela_polys::{
        domain::Coef,
        rings::{PolyRing, SPoly},
    };
    let core = PolyRing::new(
        vec![bela_polys::rings::Gen(Arc::new(
            bela_polys::rings::NamedGen("x".into()),
        ))],
        Dom::ZZ,
    );
    let poly = SPoly::from_terms(
        &core,
        [
            (vec![2], Coef::Int(1.into())),
            (vec![0], Coef::Int(2.into())),
            (vec![1], Coef::Int(3.into())),
        ],
    );
    let Value::Dict(entries) = polynomial_entries(&Coef::Poly(Arc::new(poly))).unwrap() else {
        panic!("coefficient entries")
    };
    assert_eq!(entries.len(), 3);
    let expected = [2, 0, 1].map(|n| Value::Tuple(vec![Value::int(n)]));
    for ((key, _), expected) in entries.iter().zip(expected) {
        assert!(crate::native_eq(key, &expected));
    }
}

#[test]
fn sparse_operation_results_are_owned_source_records() {
    use crate::ops::slim_po3_sparse::{COFACTORS, DIVISION, GCD};
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    for op in [&COFACTORS, &DIVISION] {
        let output = run(&c, op, vec![x.clone(), x.clone()]).unwrap();
        let arity = if std::ptr::eq(op, &COFACTORS) { 3 } else { 2 };
        for index in 0..arity {
            let child = slot::get_item(&c, &output, &Value::int(index)).unwrap();
            assert!(instance::of(&child).is_some());
            assert!(
                c.host
                    .same_object(&parent, &attr::get(&c, &child, "ring").unwrap())
            );
        }
    }
    let gcd = run(&c, &GCD, vec![x.clone(), x]).unwrap();
    assert!(instance::of(&gcd).is_some());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &gcd, "ring").unwrap())
    );
}

#[test]
fn source_zero_cofactors_return_one_shared_zero_record() {
    use crate::ops::slim_po3_sparse::COFACTORS;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let left = attr::get(&c, &parent, "zero").unwrap();
    let right = attr::get(&c, &parent, "zero").unwrap();
    let output = run(&c, &COFACTORS, vec![left, right]).unwrap();
    let first = slot::get_item(&c, &output, &Value::int(0)).unwrap();
    assert!(instance::of(&first).is_some());
    for index in [1, 2] {
        assert!(c.host.same_object(
            &first,
            &slot::get_item(&c, &output, &Value::int(index)).unwrap()
        ));
    }
}

#[test]
fn source_set_ring_preserves_noop_alias_and_target_parent() {
    use crate::ops::slim_po3_set_ring::POLYELEMENT_SET_RING;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x,y");
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let same = run(&c, &POLYELEMENT_SET_RING, vec![x.clone(), parent]).unwrap();
    assert!(c.host.same_object(&same, &x));
    let target = ring(&c, "y,x");
    let converted = run(&c, &POLYELEMENT_SET_RING, vec![x, target.clone()]).unwrap();
    assert!(instance::of(&converted).is_some());
    assert!(
        c.host
            .same_object(&target, &attr::get(&c, &converted, "ring").unwrap())
    );
    let expected =
        slot::get_item(&c, &attr::get(&c, &target, "gens").unwrap(), &Value::int(1)).unwrap();
    assert!(
        c.host
            .truthy(&crate::object::compare::rich_equal(&c, &converted, &expected).unwrap())
            .unwrap()
    );
}

#[test]
fn source_parent_index_uses_canonical_fields_and_generators() {
    use crate::ops::slim_po3_index::INDEX;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x,y");
    for (argument, expected) in [(Value::None, 0), (Value::int(-2), 1)] {
        let found = run(&c, &INDEX, vec![parent.clone(), argument]).unwrap();
        assert!(crate::native_eq(&found, &Value::int(expected)));
    }
    let x = slot::get_item(&c, &attr::get(&c, &parent, "gens").unwrap(), &Value::int(0)).unwrap();
    let found = run(&c, &INDEX, vec![parent, x]).unwrap();
    assert!(crate::native_eq(&found, &Value::int(0)));
    let empty = ring(&c, "");
    let found = run(&c, &INDEX, vec![empty, Value::None]).unwrap();
    assert!(crate::native_eq(&found, &Value::int(-1)));
}

#[test]
fn source_drop_all_returns_live_domain_without_mathematical_projection() {
    use crate::ops::slim_po3_drop::DROP;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x,y");
    let marker = Value::Shared(crate::object::list::new(vec![]).object());
    attr::set(&c, &parent, "domain", marker.clone()).unwrap();
    let result = run(&c, &DROP, vec![parent, Value::int(0), Value::int(1)]).unwrap();
    assert!(c.host.same_object(&marker, &result));
}

#[test]
fn source_empty_parent_slice_returns_live_domain() {
    use crate::ops::slim_po3_drop::GETITEM;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x,y");
    let marker = Value::Shared(crate::object::list::new(vec![]).object());
    attr::set(&c, &parent, "domain", marker.clone()).unwrap();
    let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::int(0),
        step: Value::None,
        original: None,
    }));
    let result = run(&c, &GETITEM, vec![parent, slice]).unwrap();
    assert!(c.host.same_object(&marker, &result));
}

#[test]
fn source_field_index_rejection_does_not_snapshot_domain() {
    use crate::ops::polys::field_general14::CLASS as FIELD;
    use crate::ops::slim_po3_family::FIELD_NEW;
    use crate::ops::slim_po3_index::FIELD_INDEX;
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = run(
        &c,
        &FIELD_NEW,
        vec![
            Value::ClassIdentity(FIELD.identity()),
            Value::str("x"),
            Value::Domain(Dom::QQ),
        ],
    )
    .unwrap();
    attr::set(
        &c,
        &field,
        "domain",
        Value::Shared(crate::object::list::new(vec![]).object()),
    )
    .unwrap();
    use crate::object::callable::{Function, function};
    use crate::op::{Ty, pos};
    static REJECT: Op = Op::function(
        "field_index_reject",
        "field_index_reject",
        &[pos("environment", Ty::Any), pos("argument", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::Bool(false)),
    );
    attr::set(
        &c,
        &field,
        "is_element",
        function(Function {
            op: &REJECT,
            captures: Value::Tuple(vec![]),
            capture_names: &[],
            defaults: vec![],
            name: "reject",
            qualname: "reject",
            module: "__tests__",
        }),
    )
    .unwrap();
    attr::set(&c, &field, "dtype", Value::str("sentinel")).unwrap();
    let member = run(
        &c,
        &crate::ops::polys::parent_methods::F_IS_ELEMENT,
        vec![field.clone(), Value::None],
    )
    .unwrap();
    assert!(matches!(member, Value::Bool(false)));
    let error = run(&c, &FIELD_INDEX, vec![field, Value::None]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
    assert!(
        error
            .to_string()
            .contains("expected a sentinel, got None instead")
    );
}

#[test]
fn detached_parent_membership_keeps_typed_coefficient_acceptance() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let source = ring(&c, "x");
    let (core, _) = c.poly_ring(&source).unwrap().unwrap();
    for (field, operation) in [
        (false, &crate::ops::polys::parent_methods::R_IS_ELEMENT),
        (true, &crate::ops::polys::parent_methods::F_IS_ELEMENT),
    ] {
        let domain = if field {
            Dom::Frac(core.clone())
        } else {
            Dom::Poly(core.clone())
        };
        let element = Value::element(&domain, domain.one());
        let result = run(
            &c,
            operation,
            vec![Value::Ring(core.clone(), field), element],
        )
        .unwrap();
        assert!(
            matches!(result, Value::Bool(true)),
            "field={field}: {result:?}"
        );
    }
}

#[test]
fn source_clone_delegates_before_any_parent_projection() {
    use crate::object::callable::{Function, function};
    use crate::op::{Ty, pos};
    static DELEGATE: Op = Op::function(
        "probe",
        "probe",
        &[
            pos("capture", Ty::Any),
            pos("symbols", Ty::Any),
            pos("domain", Ty::Any),
            pos("order", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(Value::Tuple(vec![a.value(1), a.value(2), a.value(3)])),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    attr::set(
        &c,
        &parent,
        "domain",
        Value::Shared(crate::object::list::new(vec![]).object()),
    )
    .unwrap();
    attr::set(
        &c,
        &parent,
        "_clone",
        function(Function {
            op: &DELEGATE,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "probe",
            qualname: "probe",
            module: "__tests__",
        }),
    )
    .unwrap();
    let result = run(
        &c,
        &crate::ops::slim_po3_parents::CLONE,
        vec![parent, Value::List(vec![Value::str("x")])],
    )
    .unwrap();
    assert!(crate::native_eq(
        &result,
        &Value::Tuple(vec![
            Value::Tuple(vec![Value::str("x")]),
            Value::None,
            Value::None,
        ])
    ));
}

#[test]
fn cache_information_is_a_native_namedtuple() {
    use crate::ops::slim_po3_parents::{CLONE_CACHE_CLEAR, CLONE_CACHE_INFO};
    let c = Ctx::new(Context::global(), &NativeHost);
    run(&c, &CLONE_CACHE_CLEAR, vec![]).unwrap();
    let info = run(&c, &CLONE_CACHE_INFO, vec![]).unwrap();
    assert_eq!(
        crate::object::tuple::items(&info).unwrap().unwrap().len(),
        4
    );
    for field in ["hits", "misses", "currsize"] {
        assert!(crate::native_eq(
            &attr::get(&c, &info, field).unwrap(),
            &Value::int(0)
        ));
    }
    assert!(c.host.repr(&info).unwrap().starts_with("CacheInfo("));
    let error = attr::get(&c, &info, "__dict__").unwrap_err();
    assert_eq!(
        crate::error::exception_class(&error),
        Some("AttributeError")
    );
}

#[test]
fn ground_conversion_preserves_opaque_domain_and_clone_result() {
    use crate::object::callable::{Function, function};
    use crate::op::{Ty, pos};
    static CLONE: Op = Op::function(
        "ground_probe",
        "ground_probe",
        &[pos("capture", Ty::Any), pos("domain", Ty::Any)],
        Ty::Any,
        |_, a| Ok(a.value(1)),
    );
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let domain = ring(&c, "t");
    let marker = Value::Shared(crate::object::list::new(vec![]).object());
    attr::set(&c, &domain, "is_Composite", Value::Bool(true)).unwrap();
    attr::set(&c, &domain, "domain", marker.clone()).unwrap();
    attr::set(&c, &parent, "domain", domain).unwrap();
    attr::set(
        &c,
        &parent,
        "clone",
        function(Function {
            op: &CLONE,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "ground_probe",
            qualname: "ground_probe",
            module: "__tests__",
        }),
    )
    .unwrap();
    let result = run(&c, &crate::ops::slim_po3_drop::TO_GROUND, vec![parent]).unwrap();
    assert!(c.host.same_object(&marker, &result));
}

#[test]
fn detached_ground_conversion_keeps_typed_carrier_protocol() {
    use crate::ops::slim_po3_drop::TO_GROUND;
    use bela_polys::rings::PolyRing;
    use bela_polytools::bridge::expr_gen;
    let c = Ctx::new(Context::global(), &NativeHost);
    let inner = PolyRing::new(vec![expr_gen(&c.core.symbol("t"))], Dom::QQ);
    let outer = PolyRing::new(vec![expr_gen(&c.core.symbol("x"))], Dom::Poly(inner));
    let result = run(&c, &TO_GROUND, vec![Value::Ring(outer, false)]).unwrap();
    assert!(
        matches!(bela_native_polys::models::transport::ring(&result), Some((ring, false)) if ring.dom == Dom::QQ)
    );
    let ground = PolyRing::new(vec![expr_gen(&c.core.symbol("x"))], Dom::QQ);
    let error = run(&c, &TO_GROUND, vec![Value::Ring(ground, false)]).unwrap_err();
    assert!(error.to_string().contains("QQ is not a composite domain"));
}

#[test]
fn source_ground_conversion_reads_native_domain_metadata() {
    use crate::ops::slim_po3_drop::TO_GROUND;
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "x");
    let inner = c.poly_ring(&ring(&c, "t")).unwrap().unwrap().0;
    attr::set(&c, &parent, "domain", Value::Domain(Dom::Poly(inner))).unwrap();
    let result = run(&c, &TO_GROUND, vec![parent]).unwrap();
    assert!(matches!(
        bela_native_polys::models::transport::domain(&attr::get(&c, &result, "domain").unwrap()),
        Some(Dom::QQ)
    ));
    let error = run(&c, &TO_GROUND, vec![ring(&c, "x")]).unwrap_err();
    assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
}

#[test]
fn source_ring_dimension_properties_read_live_generators_not_cached_arity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&c, "dimension_source_x");
    let namespace = attr::get(&c, &parent, "__dict__").unwrap();
    // Deliberately disagree with ngens: the source properties use gens.
    slot::set_item(&c, &namespace, Value::str("ngens"), Value::int(99)).unwrap();
    for count in [0, 1, 2] {
        slot::set_item(
            &c,
            &namespace,
            Value::str("gens"),
            Value::Tuple((0..count).map(Value::int).collect()),
        )
        .unwrap();
        for (name, expected) in [
            ("is_univariate", count == 1),
            ("is_multivariate", count > 1),
        ] {
            assert!(crate::native_eq(
                &attr::get(&c, &parent, name).unwrap(),
                &Value::Bool(expected)
            ));
        }
    }
}

#[test]
fn source_ring_dimension_properties_resolve_the_live_len_binding() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static LEN: Op = Op::function(
        "po3_dimension_len",
        "test.dimension_len",
        &[pos("env", Ty::Any), pos("values", Ty::Any)],
        Ty::Any,
        |c, a| {
            assert_eq!(crate::object::iter::items(c, &a.value(1))?.len(), 1);
            Ok(Value::int(2))
        },
    );
    struct LenHost;
    impl crate::Host for LenHost {
        fn module_value(&self, module: &str, name: &str, native: Value) -> crate::Result<Value> {
            if module == "sympy.polys.rings" && name == "len" {
                Ok(callable::function(callable::Function {
                    op: &LEN,
                    captures: Value::None,
                    capture_names: &[],
                    defaults: vec![],
                    name: "len",
                    qualname: "len",
                    module: "test",
                }))
            } else {
                Ok(native)
            }
        }
    }
    let initial = Ctx::new(Context::global(), &NativeHost);
    let parent = ring(&initial, "dimension_binding_x");
    let c = Ctx::new(Context::global(), &LenHost);
    assert!(crate::native_eq(
        &attr::get(&c, &parent, "is_univariate").unwrap(),
        &Value::Bool(false)
    ));
    assert!(crate::native_eq(
        &attr::get(&c, &parent, "is_multivariate").unwrap(),
        &Value::Bool(true)
    ));
}
