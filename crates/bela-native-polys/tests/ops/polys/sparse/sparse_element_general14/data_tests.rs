use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{callable, dict, slot},
};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
fn call(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> Value {
    op.run(
        c,
        &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
    )
    .unwrap()
}
fn polynomial(c: &Ctx<'_>) -> Value {
    let ring =
        bela_polys::rings::PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let this = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    call(
        c,
        &POLYELEMENT_DUNDER_INIT,
        vec![
            this.clone(),
            Value::Ring(ring, false),
            Value::Dict(vec![
                (Value::Tuple(vec![Value::int(1)]), Value::int(3)),
                (Value::Tuple(vec![Value::int(0)]), Value::int(0)),
            ]),
        ],
    );
    this
}
#[test]
fn default_new_and_copy_construct_general_dict_subclass_owners() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    let copy = call(&c, &POLYELEMENT_COPY, vec![p.clone()]);
    assert!(instance::of(&copy).is_some());
    let Value::Shared(copy_object) = &copy else {
        panic!("general copy")
    };
    let Value::Shared(original_object) = &p else {
        panic!("general source")
    };
    assert_ne!(copy_object.identity(), original_object.identity());
    slot::set_item(&c, &copy, Value::Tuple(vec![Value::int(1)]), Value::int(17)).unwrap();
    assert!(crate::native_eq(
        &slot::get_item(&c, &p, &Value::Tuple(vec![Value::int(1)])).unwrap(),
        &Value::int(3)
    ));
    assert!(crate::native_eq(
        &slot::get_item(&c, &copy, &Value::Tuple(vec![Value::int(1)])).unwrap(),
        &Value::int(17)
    ));
}
#[test]
fn data_operations_use_the_general_builtin_part() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    let copy = call(&c, &POLYELEMENT_TO_DICT, vec![p.clone()]);
    let copy = dict::of(&copy).expect("ordinary dictionary result");
    let cursor = call(&c, &POLYELEMENT_ITERCOEFFS, vec![p.clone()]);
    slot::set_item(&c, &p, Value::Tuple(vec![Value::int(1)]), Value::int(5)).unwrap();
    assert!(crate::native_eq(
        &next(&c, &cursor).unwrap().unwrap(),
        &Value::int(5)
    ));
    assert!(crate::native_eq(
        &dict::get_item(&c, &copy, &Value::Tuple(vec![Value::int(1)])).unwrap(),
        &Value::int(3)
    ));
    call(&c, &POLYELEMENT_STRIP_ZERO, vec![p.clone()]);
    assert_eq!(c.host.sequence_len(&p).unwrap(), 1);
    let terms = call(&c, &POLYELEMENT_ITERTERMS, vec![p.clone()]);
    let terms = iter::items(&c, &terms).unwrap();
    assert_eq!(terms.len(), 1);
    let args = call(&c, &POLYELEMENT_DUNDER_GETNEWARGS, vec![p]);
    assert!(
        matches!(args,Value::Tuple(ref args) if args.len()==2 && crate::object::list::of(&args[1]).is_some_and(|terms| crate::object::list::len(&terms).unwrap()==1))
    );
}
#[test]
fn coefficient_accessors_return_raw_values_and_the_domain_zero() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    // Ordinary source fields, not a numeric codec/profile: accessors must
    // also work with caller-supplied ring/domain objects and raw values.
    static NAMESPACE: ClassSpec = ClassSpec {
        key: "source_probe.Namespace14",
        name: "Namespace14",
        module: "source_probe",
        properties: &[],
        methods: &[],
    };
    let base = &NAMESPACE;
    let domain = Value::Shared(instance::new(base, base.identity()).object());
    attr::set(&c, &domain, "zero", Value::int(0)).unwrap();
    let ring = Value::Shared(instance::new(base, base.identity()).object());
    attr::set(&c, &ring, "domain", domain).unwrap();
    attr::set(&c, &ring, "zero_monom", Value::Tuple(vec![Value::int(0)])).unwrap();
    attr::set(&c, &p, "ring", ring).unwrap();
    let raw = Value::Shared(crate::object::list::new(vec![Value::int(7)]).object());
    slot::set_item(&c, &p, Value::Tuple(vec![Value::int(0)]), raw.clone()).unwrap();
    let coefficient = call(&c, &POLYELEMENT_CONST, vec![p.clone()]);
    assert!(c.host.same_object(&coefficient, &raw));
    let missing = call(
        &c,
        &POLYELEMENT_GET_COEFF,
        vec![p, Value::Tuple(vec![Value::int(9)])],
    );
    assert!(crate::native_eq(&missing, &Value::int(0)));
}
#[test]
fn ordered_accessors_pass_a_mutable_copy_to_the_live_sorted_method() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    static REVERSE: Op = Op::function(
        "reverse",
        "sympy_bela._probes.polynomial_reverse",
        &[
            pos("captures", Ty::Any),
            pos("seq", Ty::Any),
            pos("order", Ty::Any),
        ],
        Ty::Any,
        |_, a| {
            let seq = a.value(1);
            let list = crate::object::list::of(&seq).expect("a real mutable source list");
            crate::object::list::reverse(&list)?;
            Ok(seq)
        },
    );
    let reverse = callable::function(callable::Function {
        op: &REVERSE,
        captures: Value::None,
        capture_names: &[],
        defaults: vec![],
        name: "_sorted",
        qualname: "_sorted",
        module: "source_probe",
    });
    attr::set(&c, &p, "_sorted", reverse).unwrap();
    let coefficients = call(&c, &POLYELEMENT_COEFFS, vec![p.clone(), Value::None]);
    assert!(crate::native_eq(
        &Value::List(iter::items(&c, &coefficients).unwrap()),
        &Value::List(vec![Value::int(0), Value::int(3)])
    ));
    let monomials = call(&c, &POLYELEMENT_MONOMS, vec![p.clone(), Value::None]);
    assert!(crate::native_eq(
        &Value::List(iter::items(&c, &monomials).unwrap()),
        &Value::List(vec![
            Value::Tuple(vec![Value::int(0)]),
            Value::Tuple(vec![Value::int(1)])
        ])
    ));
    assert!(crate::native_eq(
        &slot::get_item(&c, &p, &Value::Tuple(vec![Value::int(1)])).unwrap(),
        &Value::int(3)
    ));
}
#[test]
fn hash_uses_source_items_and_retains_the_source_cache_after_mutation() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    // Source __init__ deliberately does not validate the ring object;
    // a scalar also makes the source hash tuple independently checkable.
    attr::set(&c, &p, "ring", Value::int(17)).unwrap();
    let hash = call(&c, &POLYELEMENT_DUNDER_HASH, vec![p.clone()]);
    assert!(matches!(hash, Value::Int(_)));
    slot::set_item(&c, &p, Value::Tuple(vec![Value::int(9)]), Value::int(11)).unwrap();
    assert!(crate::native_eq(
        &call(&c, &POLYELEMENT_DUNDER_HASH, vec![p.clone()]),
        &hash
    ));
    attr::set(&c, &p, "_hash", Value::None).unwrap();
    assert!(!crate::native_eq(
        &call(&c, &POLYELEMENT_DUNDER_HASH, vec![p.clone()]),
        &hash
    ));
    attr::set(&c, &p, "_hash", Value::str("caller cache")).unwrap();
    assert!(crate::native_eq(
        &call(&c, &POLYELEMENT_DUNDER_HASH, vec![p]),
        &Value::str("caller cache")
    ));
}
#[test]
fn method_values_remain_live_instead_of_bypassing_instance_attributes() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let p = polynomial(&c);
    static ITEMS: Op = Op::function(
        "source_items",
        "sympy_bela._probes.source_items",
        &[pos("captures", Ty::Any)],
        Ty::Any,
        |_, a| Ok(a.value(0)),
    );
    let expected = Value::Tuple(vec![Value::Tuple(vec![Value::int(9), Value::int(11)])]);
    let function = callable::function(callable::Function {
        op: &ITEMS,
        captures: expected.clone(),
        capture_names: &[],
        defaults: vec![],
        name: "items",
        qualname: "items",
        module: "source_probe",
    });
    attr::set(&c, &p, "items", function).unwrap();
    let terms = call(&c, &POLYELEMENT_ITERTERMS, vec![p]);
    assert!(crate::native_eq(
        &Value::Tuple(iter::items(&c, &terms).unwrap()),
        &expected
    ));
}
