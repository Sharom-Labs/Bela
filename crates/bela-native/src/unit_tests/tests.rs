//! The table, the shared binder and kernels under the native host.
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::Context;

use crate::{Ctx, NativeError, NativeHost, OPS, Value, bind, find};

fn call(name: &str, args: Vec<Value>, kw: Vec<(&str, Value)>) -> Result<Value, NativeError> {
    let op = find(name).expect("an operation");
    let args = bind(op, args, kw)?;
    let c = Context::global();
    op.run(&Ctx::new(c, &NativeHost), &args)
}

fn text(v: Result<Value, NativeError>) -> String {
    match v {
        Ok(v) => v.py_str().expect("printable"),
        Err(e) => format!("{}: {e}", crate::exception_class(&e).unwrap_or("?")),
    }
}

#[test]
fn unsupported_operand_is_a_distinct_owned_runtime_value() {
    use crate::Host;
    let value = Value::NotImplemented;
    assert_eq!(value.py_repr().unwrap(), "NotImplemented");
    assert_eq!(NativeHost.type_name(&value), "NotImplementedType");
    assert!(NativeHost.same_object(&value, &value.clone()));
    assert!(crate::context::native_eq(&value, &value.clone()));
    assert!(!crate::context::native_eq(&value, &Value::None));
    let error = crate::context::native_truthy(&value).unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("TypeError"));
    assert_eq!(
        error.to_string(),
        "NotImplemented should not be used in a boolean context"
    );
}

#[test]
fn dense_boolean_slot_and_generic_runtime_share_raw_zero_policy() {
    for (level, rep, expected) in [
        (0, Value::List(vec![]), false),
        (0, Value::Tuple(vec![]), false),
        (0, Value::List(vec![Value::Bool(false)]), true),
        (1, Value::List(vec![]), true),
        (1, Value::Tuple(vec![Value::Tuple(vec![])]), false),
    ] {
        let f = call(
            "DMP.new",
            vec![
                Value::Class("DMP".into()),
                rep,
                Value::Domain(bela_polys::domain::Dom::ZZ),
                Value::int(level),
            ],
            vec![],
        )
        .unwrap();
        assert_eq!(crate::context::native_truthy(&f).unwrap(), expected);
        assert!(
            matches!(call("DMP.__bool__", vec![f], vec![]).unwrap(), Value::Bool(value) if value == expected)
        );
    }
}

#[test]
fn dense_hash_composes_runtime_metadata_and_numeric_coefficients() {
    use crate::Host;
    use bela_polys::domain::Dom;
    for domain in [Dom::ZZ, Dom::QQ, Dom::RR(53), Dom::CC(53)] {
        let make = |coefficient| {
            call(
                "DMP.new",
                vec![
                    Value::Class("DMP".into()),
                    Value::List(vec![coefficient]),
                    Value::Domain(domain.clone()),
                    Value::int(0),
                ],
                vec![],
            )
            .unwrap()
        };
        let raw = make(Value::int(1));
        let canonical = make(Value::element(&domain, domain.from_int(1)));
        let expected = NativeHost
            .hash_value(&Value::Tuple(vec![
                Value::Str("DMP_Python".into()),
                Value::Tuple(vec![Value::int(1)]),
                Value::int(0),
                Value::Domain(domain.clone()),
            ]))
            .unwrap();
        assert_eq!(NativeHost.hash_value(&raw).unwrap(), expected);
        assert_eq!(NativeHost.hash_value(&canonical).unwrap(), expected);
        assert!(
            matches!(call("DMP.__hash__", vec![raw], vec![]).unwrap(), Value::Int(value) if value.to_i64() == Some(expected))
        );
        assert!(
            matches!(call("DMP.__hash__", vec![canonical], vec![]).unwrap(), Value::Int(value) if value.to_i64() == Some(expected))
        );
    }
}

#[test]
fn native_runtime_numeric_hashes_preserve_fraction_and_integer_equalities() {
    use crate::Host;
    let modulus = num_bigint::BigInt::from((1_i64 << 61) - 1);
    assert_eq!(NativeHost.hash_value(&Value::Float(-1.0)).unwrap(), -2);
    assert_eq!(
        NativeHost.hash_value(&Value::Float(0.5)).unwrap(),
        1_i64 << 60
    );
    let domain = bela_polys::domain::Dom::QQ;
    let value = Value::element(
        &domain,
        bela_polys::domain::Coef::Rat(num_rational::BigRational::new(1.into(), modulus)),
    );
    assert_eq!(NativeHost.hash_value(&value).unwrap(), 314159);
}

#[test]
fn native_binary_float_hash_reduces_arbitrary_exponents_without_expansion() {
    use crate::Host;
    use num_bigint::BigInt;
    use bela_polys::domain::{Coef, Dom};
    let domain = Dom::RR(53);
    let Coef::Real(mut value, precision) = domain.from_int(1) else {
        unreachable!()
    };
    let exponent = BigInt::from((1_i64 << 61) - 2) * BigInt::from(10).pow(100);
    for exponent in [exponent.clone(), -exponent] {
        value.exp = exponent.into();
        let coefficient = Value::element(&domain, Coef::Real(value.clone(), precision));
        assert_eq!(NativeHost.hash_value(&coefficient).unwrap(), 1);
    }
}

#[test]
fn native_sequence_ordering_skips_equal_exact_coefficients_and_retains_prefix_order() {
    use crate::Host;
    use bela_polys::domain::{Coef, Dom};
    let rational = |n| {
        Value::element(
            &Dom::QQ,
            Coef::Rat(num_rational::BigRational::from_integer(n)),
        )
    };
    let huge = num_bigint::BigInt::from(10).pow(400);
    let first = rational(huge.clone());
    let left = Value::List(vec![first.clone(), rational(2.into())]);
    let right = Value::List(vec![first, rational(3.into())]);
    assert!(NativeHost.compare("<", &left, &right).unwrap());
    assert!(NativeHost.compare(">=", &right, &left).unwrap());
    let prefix = Value::List(vec![rational(huge)]);
    assert!(NativeHost.compare("<", &prefix, &left).unwrap());
    assert!(NativeHost.compare("<=", &left, &left).unwrap());
    assert!(!NativeHost.compare(">", &left, &left).unwrap());
    let coefficient = rational(1.into());
    assert!(NativeHost.eq(&coefficient, &Value::Bool(true)).unwrap());
    let half = Value::element(
        &Dom::QQ,
        Coef::Rat(num_rational::BigRational::new(1.into(), 2.into())),
    );
    // PythonMPQ excludes float from its compatible comparison types.
    assert!(!NativeHost.eq(&half, &Value::Float(0.5)).unwrap());
    let integer = Value::int((1_i64 << 53) + 1);
    let rounded = Value::Float((1_u64 << 53) as f64);
    assert!(!NativeHost.eq(&integer, &rounded).unwrap());
    assert!(NativeHost.compare(">", &integer, &rounded).unwrap());
    assert!(
        NativeHost
            .compare("<", &integer, &Value::Float(f64::INFINITY))
            .unwrap()
    );
    assert!(
        !NativeHost
            .compare("<", &integer, &Value::Float(f64::NAN))
            .unwrap()
    );
    let denominator = num_bigint::BigInt::from(10).pow(400);
    let near_one = Value::element(
        &Dom::QQ,
        Coef::Rat(num_rational::BigRational::new(
            &denominator + 1,
            denominator,
        )),
    );
    assert!(
        NativeHost
            .compare(">", &near_one, &Value::Float(1.0))
            .is_err()
    );
}

#[test]
fn native_gaussian_ordering_preserves_class_equality_and_imaginary_priority() {
    use crate::Host;
    use bela_polys::domain::{Coef, Dom};
    let integer = |x: i64, y: i64| {
        Value::element(
            &Dom::ZZ_I,
            Coef::GInt(Box::new((
                num_bigint::BigInt::from(x),
                num_bigint::BigInt::from(y),
            ))),
        )
    };
    let rational = |x: i64, y: i64| {
        Value::element(
            &Dom::QQ_I,
            Coef::GRat(Box::new((
                num_rational::BigRational::from_integer(x.into()),
                num_rational::BigRational::from_integer(y.into()),
            ))),
        )
    };
    let left = integer(100_i64, 1_i64);
    let right = rational(-100_i64, 2_i64);
    assert!(NativeHost.compare("<", &left, &right).unwrap());
    assert!(NativeHost.compare(">", &right, &left).unwrap());
    assert!(
        !NativeHost
            .eq(&integer(1, 0), &rational(1_i64, 0_i64))
            .unwrap()
    );
    assert!(NativeHost.eq(&left, &integer(100, 1)).unwrap());
    assert!(NativeHost.compare("<=", &left, &integer(101, 1)).is_err());
    let same = Value::List(vec![integer(100, 1), integer(101, 1)]);
    assert!(NativeHost.compare("<=", &same, &same).unwrap());
    let later = Value::List(vec![integer(100, 1), integer(-100, 2)]);
    assert!(NativeHost.compare("<", &same, &later).unwrap());
}

#[test]
fn native_real_runtime_compares_huge_exponents_without_expanding_them() {
    use crate::Host;
    use bela_mp::mpf::Mpf;
    use bela_polys::domain::{Coef, Dom};
    let make = |value| Value::element(&Dom::RR(53), Coef::Real(Box::new(value), 53));
    let huge = make(Mpf::new(
        0,
        1.into(),
        num_bigint::BigInt::from(10).pow(100),
        1,
    ));
    assert!(NativeHost.eq(&huge, &huge).unwrap());
    assert!(NativeHost.compare(">", &huge, &Value::int(1)).unwrap());
    assert!(NativeHost.compare("<", &huge, &make(Mpf::inf())).unwrap());
    assert!(!NativeHost.eq(&make(Mpf::nan()), &make(Mpf::nan())).unwrap());
    let nan = make(Mpf::nan());
    assert!(!NativeHost.eq(&nan, &nan).unwrap());
    assert!(NativeHost.same_object(&nan, &nan.clone()));
    let same_nan_items = Value::List(vec![nan]);
    assert!(
        NativeHost
            .eq(&same_nan_items, &same_nan_items.clone())
            .unwrap()
    );
    assert!(
        NativeHost
            .compare("<=", &same_nan_items, &same_nan_items.clone())
            .unwrap()
    );
    assert!(
        !NativeHost
            .compare("<=", &make(Mpf::nan()), &Value::int(1))
            .unwrap()
    );
    let one = make(Mpf::one());
    assert!(NativeHost.eq(&one, &Value::Float(1.0)).unwrap());
    let prefix = Value::List(vec![huge.clone(), Value::int(2)]);
    let later = Value::List(vec![huge, Value::int(3)]);
    assert!(NativeHost.compare("<", &prefix, &later).unwrap());
}

#[test]
fn native_complex_runtime_preserves_equal_items_and_asymmetric_errors() {
    use crate::Host;
    use bela_mp::mpf::Mpf;
    use bela_polys::domain::{Coef, Dom};
    let complex = Value::element(
        &Dom::CC(53),
        Coef::Cplx(Box::new((Mpf::one(), Mpf::zero())), 53),
    );
    let real = Value::element(&Dom::RR(53), Coef::Real(Box::new(Mpf::one()), 53));
    assert!(NativeHost.eq(&complex, &Value::int(1)).unwrap());
    assert!(NativeHost.eq(&complex, &real).unwrap());
    let same = Value::List(vec![complex.clone()]);
    assert!(NativeHost.compare("<=", &same, &same).unwrap());
    let error = NativeHost.compare("<", &complex, &complex).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("no ordering relation is defined for complex numbers")
    );
    let error = NativeHost.compare("<", &real, &complex).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("cannot unpack non-iterable mpc object")
    );
}

#[test]
fn positional_only_binding_preserves_keyword_bags_and_conflicts() {
    use crate::op::{Op, Ty, pos, posonly, varkw};
    static PLAIN: Op = Op::function(
        "f",
        "test.f",
        &[
            posonly("a", Ty::Any),
            posonly("b", Ty::Any),
            pos("c", Ty::Any),
        ],
        Ty::Any,
        |_, a| Ok(a.value(0)),
    );
    assert_eq!(PLAIN.text_signature(), "(a, b, /, c)");
    let error = bind(
        &PLAIN,
        vec![],
        vec![("bad", Value::None), ("b", Value::None), ("a", Value::None)],
    )
    .err()
    .unwrap();
    assert_eq!(
        error.to_string(),
        "f() got some positional-only arguments passed as keyword arguments: 'a, b'"
    );
    let args = bind(
        &PLAIN,
        vec![Value::None, Value::None],
        vec![("c", Value::None)],
    )
    .unwrap();
    assert!(matches!(args.value(2), Value::None));
    static BAG: Op = Op::function(
        "f",
        "test.f",
        &[posonly("a", Ty::Any), varkw("kwargs")],
        Ty::Any,
        |_, a| Ok(a.value(0)),
    );
    let args = bind(&BAG, vec![Value::Bool(true)], vec![("a", Value::None)]).unwrap();
    assert!(matches!(args.value(0), Value::Bool(true)));
    assert!(matches!(&args.varkw[..], [(name, Value::None)] if name == "a"));
    let error = bind(&BAG, vec![], vec![("a", Value::None)]).err().unwrap();
    assert_eq!(
        error.to_string(),
        "f() missing 1 required positional argument: 'a'"
    );
}

#[test]
fn strict_tuple_conversion_uses_the_registered_tuple_converter() {
    let core = Context::new();
    let context = Ctx::new(&core, &NativeHost);
    let tuple = Value::Tuple(vec![Value::int(1), Value::int(2)]);
    assert_eq!(
        context.strict_sympify(&tuple).unwrap().to_string(),
        "(1, 2)"
    );
    assert_eq!(
        crate::exception_class(
            &context
                .strict_sympify(&Value::List(vec![Value::int(1)]))
                .unwrap_err()
        ),
        Some("SympifyError")
    );
}

#[test]
fn table_names_are_unique_and_found_by_both_names() {
    for (i, op) in OPS.iter().enumerate() {
        assert!(
            OPS[..i].iter().all(|o| o.name != op.name),
            "duplicate operation {}",
            op.name
        );
        assert!(
            std::ptr::eq(find(op.name).unwrap(), *op),
            "short name {} resolves incorrectly",
            op.name
        );
        assert!(
            std::ptr::eq(find(op.sympy).unwrap(), *op),
            "qualified name {} for {} resolves to {}",
            op.sympy,
            op.name,
            find(op.sympy).unwrap().name
        );
    }
}

#[test]
fn signatures_render_as_inspect_does() {
    let sig = |n: &str| find(n).unwrap().text_signature();
    assert_eq!(sig("limit"), "(e, z, z0, dir='+')");
    assert_eq!(
        sig("Expr.as_leading_term"),
        "($self, *symbols, logx=None, cdir=0)"
    );
    assert_eq!(
        sig("MatrixBase.rank"),
        "($self, iszerofunc=_iszero, simplify=False)"
    );
    assert!(sig("expand").ends_with("basic=True, **hints)"));
}

#[test]
fn binding_errors_are_cpythons() {
    let s = |x: &str| Value::str(x);
    assert_eq!(
        text(call("Domain.add", vec![], vec![])),
        "TypeError: Domain.add() missing 3 required positional arguments: 'self', 'a', and 'b'"
    );
    assert_eq!(
        text(call("limit", vec![], vec![])),
        "TypeError: limit() missing 3 required positional arguments: 'e', 'z', and 'z0'"
    );
    assert_eq!(
        text(call("limit", vec![s("x")], vec![])),
        "TypeError: limit() missing 2 required positional arguments: 'z' and 'z0'"
    );
    assert_eq!(
        text(call("expand_mul", vec![s("x"), s("1"), s("2")], vec![])),
        "TypeError: expand_mul() takes from 1 to 2 positional arguments but 3 were given"
    );
    assert_eq!(
        text(call(
            "limit",
            vec![s("x"), s("x"), s("0")],
            vec![("e", s("1"))]
        )),
        "TypeError: limit() got multiple values for argument 'e'"
    );
    assert_eq!(
        text(call(
            "limit",
            vec![s("x"), s("x"), s("0")],
            vec![("sign", s("1"))]
        )),
        "TypeError: limit() got an unexpected keyword argument 'sign'"
    );
}

#[test]
fn kernels_run_natively() {
    bela_engine::install_all();
    let s = |x: &str| Value::str(x);
    assert_eq!(
        text(call(
            "limit",
            vec![s("sin(x)/x"), s("x"), Value::int(0)],
            vec![]
        )),
        "1"
    );
    assert_eq!(
        text(call(
            "limit",
            vec![s("1/x"), s("x"), Value::int(0)],
            vec![("dir", s("-"))]
        )),
        "-oo"
    );
    assert_eq!(
        text(call(
            "expand",
            vec![s("(x + 1)**2")],
            vec![("modulus", Value::int(2))]
        )),
        "x**2 + 1"
    );
    assert_eq!(
        text(call(
            "expand",
            vec![s("x")],
            vec![("modulus", Value::int(-2))]
        )),
        "ValueError: modulus must be a positive integer, got -2"
    );
    assert_eq!(
        text(call(
            "series",
            vec![s("sin(x)"), s("x"), Value::int(0), Value::int(4)],
            vec![]
        )),
        "x - x**3/6 + O(x**4)"
    );
}

// prep-n3: retain facade linkage while storing the unit beside its owner.
#[path = "../../../bela-native-core-ops/src/ops/core/tests.rs"]
mod core_kernel;

#[test]
fn one_exception_table() {
    use bela_core::Error;
    let class = |e: Error| crate::core_exception(&e).map(|(c, m)| format!("{c}: {m}"));
    assert_eq!(
        class(Error::Polynomial(
            "ExactQuotientFailed: x does not divide 1".into()
        ))
        .unwrap(),
        "ExactQuotientFailed: x does not divide 1"
    );
    assert_eq!(
        class(Error::Polynomial("can't do it".into())).unwrap(),
        "PolynomialError: can't do it"
    );
    assert_eq!(class(Error::Memory), None);
}

#[test]
fn by_name_calls_run_the_table() {
    bela_engine::install_all();
    let c = Context::global();
    let x = c.symbol("x");
    let e = bela_parsing::sympy::parse_expr(c, "sin(x)/x").unwrap();
    let r = crate::legacy::call(c, "limit", &[e, x, c.zero()], &[])
        .expect("served")
        .unwrap()
        .unwrap();
    assert_eq!(r, c.integer(1));
    assert!(crate::legacy::call(c, "linsolve", &[], &[]).is_none());
}

#[test]
fn detached_descriptors_preserve_the_flag_and_reject_nested_host_arguments() {
    use crate::op::{Op, Ty, pos, varargs, varkw};
    use std::sync::Arc;
    static PURE: Op = Op::function(
        "test_detached",
        "test.detached",
        &[
            pos("first", Ty::Any),
            varargs("rest", Ty::Any),
            varkw("kwargs"),
        ],
        Ty::Any,
        |_, _| Ok(Value::None),
    )
    .detached();
    let alias = Op::alias(&PURE, "Test.detached", "test.Test.detached", "Test");
    assert!(alias.detached);
    assert!(!find("expand").unwrap().detached);
    let values = || {
        vec![Value::Tuple(vec![Value::Dict(vec![(
            Value::str("x"),
            Value::List(vec![Value::None]),
        )])])]
    };
    let args = bind(&PURE, values(), Vec::<(String, Value)>::new()).unwrap();
    assert!(args.native_only());
    let opaque = || Value::Foreign(Arc::new(()));
    for host_value in [
        opaque(),
        Value::List(vec![opaque()]),
        Value::Dict(vec![(opaque(), Value::None)]),
        Value::FrozenSet(vec![opaque()]),
    ] {
        let args = bind(&PURE, vec![host_value], Vec::<(String, Value)>::new()).unwrap();
        assert!(!args.native_only());
    }
    let mut positional = values();
    positional.push(opaque());
    assert!(
        !bind(&PURE, positional, Vec::<(String, Value)>::new())
            .unwrap()
            .native_only()
    );
    assert!(
        !bind(&PURE, values(), vec![("extra", opaque())])
            .unwrap()
            .native_only()
    );
}

#[test]
fn agca_values_retain_their_engine_data_and_source_type_names() {
    let ctx = Context::global();
    let x = Value::Expr(ctx.symbol("x"));
    let ring = call(
        "Domain.old_poly_ring",
        vec![Value::Domain(bela_polys::domain::Dom::QQ), x.clone()],
        vec![("order", Value::str("ilex"))],
    )
    .unwrap();
    let ideal = call("Ring.ideal", vec![ring.clone(), x], vec![]).unwrap();
    assert!(
        crate::object::instance::of(&ideal).is_some(),
        "general Ideal owner"
    );
    let ideal = crate::ops::polys::agca::ideal_of(&Ctx::new(ctx, &crate::NativeHost), &ideal)
        .unwrap()
        .expect("mathematical snapshot of the general Ideal");
    assert_eq!(
        Value::AgcaModule(ideal.m.clone()).py_str().unwrap(),
        "<[DMF([1, 0], [1], QQ)]>"
    );
    let module = call(
        "PolynomialRingBase.free_module",
        vec![ring, Value::int(2)],
        vec![],
    )
    .unwrap();
    assert_eq!(module.builtin_type_name(), Some("FreeModulePolyRing"));
    assert_eq!(module.py_str().unwrap(), "QQ[x order=ilex]**2");
}

#[test]
fn general_agca_elements_keep_quotient_and_container_graphs() {
    use std::sync::Arc;
    let c = Context::global();
    let ring = call(
        "Domain.old_poly_ring",
        vec![
            Value::Domain(bela_polys::domain::Dom::QQ),
            Value::Expr(c.symbol("element_x")),
        ],
        vec![],
    )
    .unwrap();
    let parent = call(
        "PolynomialRingBase.free_module",
        vec![ring, Value::int(2)],
        vec![],
    )
    .unwrap();
    let __n16_source_633 = parent;
    let Some(free) = crate::models::transport::agca_module(&__n16_source_633) else {
        panic!("module")
    };
    let killed = free
        .submodule(vec![vec![free.ring.one(), free.ring.zero()]], None)
        .unwrap();
    let quotient = free.quotient_module(&killed).unwrap();
    for (module, name, class) in [
        (
            free.clone(),
            "FreeModule.convert",
            crate::ModuleElementKind::Free,
        ),
        (
            killed.clone(),
            "SubModule.convert",
            crate::ModuleElementKind::Free,
        ),
        (
            quotient.clone(),
            "QuotientModule.convert",
            crate::ModuleElementKind::Quotient,
        ),
    ] {
        let parent = Value::AgcaModule(module.clone());
        let result = call(name, vec![parent.clone(), Value::int(0)], vec![]).unwrap();
        assert!(crate::object::instance::of(&result).is_some());
        let c = Ctx::new(Context::global(), &crate::NativeHost);
        let e = crate::ops::polys::agca_elements::element_of(&c, &result)
            .unwrap()
            .expect("live source fields");
        assert!(Arc::ptr_eq(&e.module, &module));
        assert_eq!(e.kind, class);
        assert_eq!(e.data.len(), 2);
        let again = call(name, vec![parent.clone(), result.clone()], vec![]).unwrap();
        assert!(crate::Host::same_object(
            &crate::NativeHost,
            &result,
            &again
        ));
        assert!(matches!(
            call("Module.contains", vec![parent, result], vec![]).unwrap(),
            Value::Bool(true)
        ));
    }
    assert!(Arc::ptr_eq(quotient.killed_module().unwrap(), &killed));
    assert!(Arc::ptr_eq(quotient.data_module().unwrap(), &free));
}

#[test]
fn ideal_ring_metadata_survives_a_distinct_backing_module() {
    let ctx = Context::global();
    let x = Value::Expr(ctx.symbol("ideal_meta_x"));
    let y = Value::Expr(ctx.symbol("ideal_data_y"));
    let qq = Value::Domain(bela_polys::domain::Dom::QQ);
    let ring = call("Domain.old_poly_ring", vec![qq.clone(), x], vec![]).unwrap();
    let other = call("Domain.old_poly_ring", vec![qq, y.clone()], vec![]).unwrap();
    let source = call("Ring.ideal", vec![other, y], vec![]).unwrap();
    assert!(crate::object::instance::of(&source).is_some());
    let source = crate::ops::polys::agca::ideal_of(&Ctx::new(ctx, &crate::NativeHost), &source)
        .unwrap()
        .expect("general Ideal snapshot");
    let __n16_source_695 = &ring;
    let Some(domain) = crate::models::transport::domain(&__n16_source_695) else {
        panic!("domain")
    };
    let ideal = Value::AgcaIdeal(std::sync::Arc::new(crate::IdealValue {
        ring: domain.clone(),
        m: source.m.clone(),
    }));
    assert_eq!(ideal.py_str().unwrap(), "<ideal_meta_x>");
    assert_eq!(source.m.ring.name(), "QQ[ideal_data_y]");
    let quotient = call("Ring.quotient_ring", vec![ring, ideal], vec![]).unwrap();
    assert_eq!(
        quotient.py_str().unwrap(),
        "QQ[ideal_meta_x]/<ideal_meta_x>"
    );
}

#[test]
fn ideal_predicates_forward_uninterpreted_host_results() {
    struct CallbackHost {
        events: std::cell::RefCell<Vec<String>>,
    }
    impl crate::Host for CallbackHost {
        fn native_attributes(&self, _: &Value, _: &[&str]) -> bool {
            false
        }
        fn get_attr(&self, value: &Value, name: &str) -> crate::Result<Value> {
            self.events.borrow_mut().push(name.into());
            if name == "_module" {
                return Ok(Value::Int(17.into()));
            }
            assert!(crate::native_eq(value, &Value::Int(17.into())));
            Ok(Value::str(name)) // An explicitly caller-owned callable handle.
        }
        fn call(&self, function: &Value, args: Vec<Value>) -> crate::Result<Value> {
            assert!(matches!(function, Value::Str(_)));
            assert!(args.is_empty());
            Ok(Value::List(vec![Value::Int(23.into())]))
        }
    }
    for (name, method) in [("is_zero", "is_zero"), ("is_whole_ring", "is_full_module")] {
        let host = CallbackHost {
            events: Default::default(),
        };
        let op = find(&format!("ModuleImplementedIdeal.{name}")).unwrap();
        let args = bind(op, vec![Value::Int(1.into())], Vec::<(&str, Value)>::new()).unwrap();
        let result = op.run(&Ctx::new(Context::global(), &host), &args).unwrap();
        assert!(crate::native_eq(
            &result,
            &Value::List(vec![Value::Int(23.into())])
        ));
        assert_eq!(*host.events.borrow(), ["_module", method]);
    }
}

#[test]
fn coefficient_selection_is_shared_borrowed_data() {
    use crate::CoeffAddKind as K;
    use crate::ops::basic::{CoeffAddDecision as D, coeff_add_decision};
    let c = Context::global();
    let zero = c.integer(0);
    let three = c.integer(3);
    let x = c.symbol("x");
    let add = c.add([x.clone(), three.clone()]).unwrap();
    assert_eq!(
        coeff_add_decision(
            K::Expr,
            || panic!("Expr decision must not materialize a receiver"),
            None
        ),
        D::ZeroReceiver
    );
    assert_eq!(coeff_add_decision(K::Number, || &zero, None), D::Receiver);
    assert_eq!(coeff_add_decision(K::Number, || &three, None), D::Receiver);
    assert_eq!(coeff_add_decision(K::Number, || &x, None), D::ZeroReceiver);
    assert_eq!(
        coeff_add_decision(K::Add, || &add, Some(&three)),
        D::FirstTail
    );
    assert_eq!(
        coeff_add_decision(K::Add, || &add, Some(&zero)),
        D::ZeroArgs
    );
    assert_eq!(coeff_add_decision(K::Add, || &add, Some(&x)), D::ZeroArgs);
    assert_eq!(coeff_add_decision(K::Add, || &add, Some(&add)), D::General);
    assert_eq!(coeff_add_decision(K::Add, || &add, None), D::General);
    // An explicit Expr base-method call must not become Number's method.
    assert_eq!(
        text(call("Expr.as_coeff_add", vec![Value::Expr(three)], vec![])),
        "(0, (3,))"
    );
}

#[test]
fn discriminant_poly_value_and_expression_encodings_agree() {
    let c = Context::global();
    let x = c.symbol("x");
    for e in [x.clone(), c.add([x.clone(), c.integer(1)]).unwrap()] {
        let p = c.poly_new(&e, std::slice::from_ref(&x), None).unwrap();
        let p = Value::poly(p, false);
        let node = Value::Expr(p.to_expr().unwrap());
        let expected = format!("ValueError: {} is not an integer", p.py_str().unwrap());
        for value in [p, node] {
            assert_eq!(
                text(call(
                    "extract_fundamental_discriminant",
                    vec![value],
                    vec![]
                )),
                expected
            );
        }
    }
}

#[test]
fn discriminant_records_and_borrowed_binding_are_shared() {
    let op = find("extract_fundamental_discriminant").unwrap();
    assert_eq!(crate::single_argument_slot(op, 1, &[]), Some(0));
    assert_eq!(crate::single_argument_slot(op, 0, &["a"]), Some(0));
    for (n, names) in [(0, vec![]), (2, vec![]), (1, vec!["a"]), (0, vec!["bad"])] {
        assert_eq!(crate::single_argument_slot(op, n, &names), None);
    }
    for (n, expected) in [
        (0, "({}, {0: 1})"),
        (1, "({}, {})"),
        (-432, "({3: 1, -1: 1}, {2: 2, 3: 1})"),
    ] {
        assert_eq!(text(call(op.name, vec![Value::int(n)], vec![])), expected);
    }
    let e = NativeError::Key {
        key: Value::int(2),
        message: "2".into(),
    };
    assert_eq!(crate::exception_class(&e), Some("KeyError"));
    assert_eq!(crate::error_message(&e), "2");
}

#[test]
fn lp_error_class_and_message_are_independent_of_the_host() {
    for class in ["UnboundedLPError", "InfeasibleLPError"] {
        let error = NativeError::Core(bela_core::Error::InvalidArgument(format!(
            "{class}: \nmessage"
        )));
        assert_eq!(crate::exception_class(&error), Some(class));
        assert_eq!(crate::error_message(&error), "\nmessage");
    }
}

#[test]
fn symbolic_numeric_equality_keeps_float_type_and_precision() {
    use crate::Host;
    let c = Context::global();
    let integer = Value::Expr(c.integer(1));
    let float = Value::Expr(c.float(1.0));
    let precise = Value::Expr(c.float_mpf(bela_mp::mpf::Mpf::one(), 169, true));
    let plain = Value::Float(1.0);
    for (a, b, expected) in [
        (&integer, &plain, false),
        (&float, &plain, true),
        (&precise, &plain, false),
        (&integer, &float, false),
        (&Value::int(1), &plain, true),
    ] {
        assert_eq!(NativeHost.eq(a, b).unwrap(), expected);
        assert_eq!(NativeHost.eq(b, a).unwrap(), expected);
    }
}

#[test]
fn nested_codegen_token_uses_token_repr() {
    use bela_codegen::prelude::*;
    let core = bela_core::Context::global();
    let ty = core.codegen_type(bela_codegen::CodegenClass::Type, "real");
    let value = Value::Expr(ty);
    assert_eq!(value.py_str().unwrap(), "real");
    assert_eq!(value.py_repr().unwrap(), "Type(String('real'))");
    let dict = Value::Dict(vec![(Value::str("type"), value)]);
    assert_eq!(dict.py_str().unwrap(), "{'type': Type(String('real'))}");
}

#[test]
fn native_predicate_call_protocol() {
    use crate::Host;
    use bela_core::{Context, predicate::Pred};
    let core = Context::new();
    let x = core.symbol("x");
    let y = core.symbol("y");
    for &p in Pred::ALL {
        let function = Value::Expr(core.predicate(p));
        assert!(NativeHost.is_callable(&function));
        for args in [vec![], vec![x.clone()], vec![x.clone(), y.clone()]] {
            let result =
                NativeHost.call(&function, args.iter().cloned().map(Value::Expr).collect());
            if p.is_binary() && args.len() != 2 {
                let error = result.unwrap_err();
                assert_eq!(crate::error::exception_class(&error), Some("ValueError"));
                assert_eq!(
                    crate::error::error_message(&error),
                    format!(
                        "Binary relation takes two arguments, but got {}.",
                        args.len()
                    )
                );
            } else if p == Pred::IsTrue && args.len() != 1 {
                assert_eq!(
                    crate::error::exception_class(&result.unwrap_err()),
                    Some("TypeError")
                );
            } else {
                let Value::Expr(result) = result.unwrap() else {
                    panic!("predicate expression")
                };
                let expected = if p == Pred::IsTrue {
                    core.is_true_pred(&args[0])
                } else {
                    core.q(p, &args)
                };
                assert_eq!(result, expected);
                assert!(!NativeHost.is_callable(&Value::Expr(result)));
            }
        }
    }
    let p = core.undefined_predicate("P");
    let Value::Expr(applied) = NativeHost
        .call(&Value::Expr(p.clone()), vec![Value::Expr(x.clone())])
        .unwrap()
    else {
        panic!("undefined predicate")
    };
    assert_eq!(applied, core.applied(&p, &[x.clone()]));
    let is_true = Value::Expr(core.predicate(Pred::IsTrue));
    let proposition = core.q(Pred::Real, &[x]);
    assert!(
        matches!(NativeHost.call(&is_true,vec![Value::Expr(proposition.clone())]).unwrap(), Value::Expr(e) if e == proposition)
    );
    for argument in [Value::str("x"), Value::None, Value::List(vec![])] {
        let error = NativeHost
            .call(&Value::Expr(p.clone()), vec![argument])
            .unwrap_err();
        assert_eq!(crate::error::exception_class(&error), Some("SympifyError"));
    }
}

#[test]
fn native_iterability_recognizes_canonical_containers() {
    use crate::object::{dict, list, set};
    let c = crate::protocols::native_ctx();
    let values = Value::Shared(list::new(vec![Value::int(1)]).object());
    assert!(c.host.iterable(&values).unwrap());
    let matrix = bela_core::matrix_node::new(c.core, 1, 1, vec![c.core.zero()]).unwrap();
    assert!(c.host.iterable(&Value::Expr(matrix)).unwrap());
    let values = set::new(&c, set::Flavor::Set).unwrap();
    assert!(c.host.iterable(&Value::Shared(values.object())).unwrap());
    let mapping = dict::new(dict::Flavor::Dict);
    // SymPy's iterable() deliberately excludes mappings by default.
    assert!(!c.host.iterable(&Value::Shared(mapping.object())).unwrap());
}

#[test]
fn owned_collection_categories_read_current_state() {
    use crate::{
        Items,
        object::{dict, list, set},
    };
    let c = Ctx::new(Context::global(), &crate::NativeHost);
    let l = list::new(vec![Value::int(1)]);
    let value = Value::Shared(l.object());
    assert!(matches!(c.items(&value).unwrap(), Some(Items::Sequence(xs)) if xs.len() == 1));
    list::append(&l, Value::int(2)).unwrap();
    assert!(matches!(c.items(&value).unwrap(), Some(Items::Sequence(xs)) if xs.len() == 2));
    let d = dict::new(dict::Flavor::Dict);
    dict::set_item(&c, &d, Value::int(1), Value::int(2)).unwrap();
    assert!(
        matches!(c.items(&Value::Shared(d.object())).unwrap(), Some(Items::Mapping(xs)) if xs.len() == 1)
    );
    let s = set::from_items(&c, set::Flavor::Set, vec![Value::int(1)]).unwrap();
    assert!(
        matches!(c.items(&Value::Shared(s.object())).unwrap(), Some(Items::Set(xs)) if xs.len() == 1)
    );
}

#[test]
fn weyl_group_order_r35_retains_large_mpf_mantissas_under_native_host() {
    let core = Context::global();
    for (kind, mantissa, exponent, bits) in [
        ("A20", 194896477400625_i64, 18, 48),
        ("A100", 94357653330257, 485, 47),
        ("A1000", 5801029839423645, 8487, 53),
        ("B20", 9280784638125, 38, 44),
        ("D20", 9280784638125, 37, 44),
    ] {
        let owner = call(
            "WeylGroup.__new__",
            vec![
                Value::ClassIdentity(
                    crate::object::class::spec("sympy.liealgebras.weyl_group.WeylGroup")
                        .unwrap()
                        .identity(),
                ),
                Value::str(kind),
            ],
            vec![],
        )
        .unwrap();
        let result = call("WeylGroup.group_order", vec![owner], vec![]).unwrap();
        let expression = Ctx::new(core, &NativeHost).sympify_expr(&result).unwrap();
        let value = core.as_mpf_val(&expression, 53).unwrap();
        // Frozen independently from SymPy 1.14's default-context mpf tuple.
        assert_eq!(value.sign, 0, "{kind}");
        assert_eq!(value.man, num_bigint::BigInt::from(mantissa), "{kind}");
        assert_eq!(value.exp, exponent, "{kind}");
        assert_eq!(value.bc, bits, "{kind}");
    }
}

#[test]
fn elliptic_infinity_r35_native_point_retains_curve_and_supports_order() {
    use std::sync::Arc;
    for modulus in [0, 5, 7, 11] {
        let curve = Arc::new(crate::runtime_object::RuntimeObject {
            class: "sympy.ntheory.elliptic_curve.EllipticCurve".into(),
            fields: [
                ("a1", 0),
                ("a2", 0),
                ("a3", 0),
                ("a4", 1),
                ("a6", 1),
                ("modulus", modulus),
            ]
            .into_iter()
            .map(|(name, value)| (name.into(), Value::int(value)))
            .collect(),
            text: None,
            original: None,
        });
        let point = call(
            "EllipticCurvePoint.point_at_infinity",
            vec![Value::RuntimeObject(curve.clone())],
            vec![],
        )
        .unwrap();
        assert_eq!(point.py_str().unwrap(), "O");
        assert_eq!(point.py_repr().unwrap(), "O");
        let Value::RuntimeObject(object) = &point else {
            panic!("point codec");
        };
        let Value::RuntimeObject(retained) = object.attribute("curve").unwrap() else {
            panic!("curve codec");
        };
        assert!(Arc::ptr_eq(&curve, &retained));
        assert_eq!(
            text(call("EllipticCurvePoint.order", vec![point], vec![])),
            "1"
        );
    }
}

#[test]
fn polyhedron_reset_r35_native_store_preserves_mutable_argument_identity() {
    use crate::object::{attr, class, list};
    let context = Ctx::new(Context::global(), &NativeHost);
    let spec = class::spec("sympy.categories.baseclasses.Class").unwrap();
    let corners = list::new(vec![Value::int(1), Value::int(2)]);
    let original = Value::Shared(corners.object());
    let receiver = class::basic_new(&context, spec, &spec.identity(), &[original.clone()]).unwrap();
    attr::set(&context, &receiver, "_corners", Value::None).unwrap();
    assert_eq!(
        text(call("Polyhedron.reset", vec![receiver.clone()], vec![])),
        "None"
    );
    let stored = attr::get(&context, &receiver, "_corners").unwrap();
    let (Value::Shared(original), Value::Shared(stored)) = (original, stored) else {
        panic!("shared mutable corner argument");
    };
    assert!(original.is(&stored));
}
