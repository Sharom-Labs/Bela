use crate::{Ctx, NativeHost, Result, Value, bind::run_op, find, payload, report_transport};
use bela_core::{Context, Expr, Func};

fn call(c: &Ctx<'_>, op: &str, args: Vec<Value>, kwargs: Vec<(&str, Value)>) -> Result<Value> {
    run_op(c, find(op).unwrap(), args, kwargs)
}

fn case(f: impl FnOnce(&Ctx<'_>, Expr, Value)) {
    bela_engine::install_all();
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let x = core.symbol("x");
    let regime = call(
        &c,
        "native.much_less_than",
        vec![Value::Expr(x.clone()), Value::int(1)],
        vec![],
    )
    .unwrap();
    f(&c, x, regime);
}

fn zero_region(c: &Ctx<'_>) -> Value {
    Value::Tuple(vec![
        Value::int(0),
        Value::Expr(c.core.rational(1, 8).unwrap()),
    ])
}

#[test]
fn test_series_expansion() {
    case(|c, x, regime| {
        let shifted = c.core.add([c.core.one(), x]).unwrap();
        let f = c.core.div(&c.core.one(), &shifted).unwrap();
        let s = call(
            c,
            "native.series_expansion",
            vec![Value::Expr(f), regime],
            vec![
                ("over", zero_region(c)),
                ("tolerance", Value::Expr(c.core.rational(1, 256).unwrap())),
            ],
        )
        .unwrap();
        // At 1/8 the linear truncation misses, but the quadratic meets 1/256.
        let Some(Ok(payload::Attempt::Handled(degree))) = payload::get_attr(c, &s, "up_to") else {
            panic!("series has no degree");
        };
        assert_eq!(c.index_big(&degree, "degree").unwrap(), 2.into());
    });
}

#[test]
fn test_series_expansion_report() {
    case(|c, x, regime| {
        let report = call(
            c,
            "native.series_expansion.report",
            vec![Value::Expr(x), regime],
            vec![("over", zero_region(c)), ("digits", Value::int(4))],
        )
        .unwrap();
        assert!(matches!(
            report_transport::field(c, &report, "result").unwrap(),
            Value::None
        ));
        let text = report_transport::field(c, &report, "text").unwrap();
        assert!(
            c.string_value(&text)
                .unwrap()
                .contains("the value may be zero")
        );
    });
}

#[test]
fn test_series_expansion_suggestions() {
    case(|c, x, regime| {
        let advice = call(
            c,
            "native.series_expansion.suggestions",
            vec![Value::Expr(x), regime],
            vec![("over", zero_region(c)), ("digits", Value::int(4))],
        )
        .unwrap();
        let Value::Tuple(ranked) = advice else {
            panic!("no ranked advice");
        };
        assert!(c.string_value(&ranked[0]).unwrap().contains("tolerance="));
    });
}

#[test]
fn test_series_expansion_without_big_o() {
    case(|c, x, regime| {
        let f = c.core.func_r(Func::Cos, vec![x.clone()]).unwrap();
        let s = call(
            c,
            "native.series_expansion",
            vec![Value::Expr(f), regime],
            vec![("up_to", Value::int(2))],
        )
        .unwrap();
        let e = call(c, "SeriesExpansion.without_big_o", vec![s], vec![]).unwrap();
        let squared = c.core.pow(&x, &c.core.int_(2)).unwrap();
        let expected = c
            .core
            .sub(
                &c.core.one(),
                &c.core.div(&squared, &c.core.int_(2)).unwrap(),
            )
            .unwrap();
        assert_eq!(c.convert(&e).unwrap(), expected);
    });
}

fn geometric_expansion(c: &Ctx<'_>, x: Expr, regime: Value) -> Value {
    let shifted = c.core.add([c.core.one(), x]).unwrap();
    let f = c.core.div(&c.core.one(), &shifted).unwrap();
    call(
        c,
        "native.series_expansion",
        vec![Value::Expr(f), regime],
        vec![
            ("up_to", Value::int(10)),
            ("over", Value::Expr(c.core.rational(1, 2).unwrap())),
        ],
    )
    .unwrap()
}

fn record_field(e: Value, key: &str) -> Value {
    let Value::Dict(fields) = e else {
        panic!("expected estimate record");
    };
    fields
        .into_iter()
        .find_map(|(k, v)| matches!(k,Value::Str(s) if &*s == key).then_some(v))
        .unwrap()
}

fn check_geometric_estimate(c: &Ctx<'_>, e: Value) {
    let y = c.convert(&record_field(e, "value")).unwrap();
    let approx = y.as_number().unwrap().to_big_rational().unwrap();
    let (n, d) = (approx.numer(), approx.denom());
    let error: num_bigint::BigInt = n * 3 - d * 2;
    assert!((error.clone() * 10i64.pow(9) < *d) && (-error * 10i64.pow(9) < *d));
}

#[test]
fn test_series_radius_of_convergence() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let r = call(c, "SeriesExpansion.radius_of_convergence", vec![s], vec![]).unwrap();
        assert_eq!(c.convert(&r).unwrap(), c.core.one());
    });
}

#[test]
fn test_series_transform() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let b = call(
            c,
            "SeriesExpansion.transform",
            vec![s],
            vec![("kind", Value::str("borel"))],
        )
        .unwrap();
        let r = call(c, "SeriesExpansion.radius_of_convergence", vec![b], vec![]).unwrap();
        assert_eq!(c.convert(&r).unwrap(), c.core.oo());
    });
}

#[test]
fn test_series_accelerate_convergence() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let estimates = call(
            c,
            "SeriesExpansion.accelerate_convergence",
            vec![s],
            vec![("method", Value::str("shanks"))],
        )
        .unwrap();
        let Value::Tuple(estimates) = estimates else {
            panic!("no transformed sequence");
        };
        check_geometric_estimate(c, estimates[0].clone());
    });
}

#[test]
fn test_series_limit_estimate() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let e = call(
            c,
            "SeriesExpansion.limit_estimate",
            vec![s],
            vec![("method", Value::str("shanks"))],
        )
        .unwrap();
        check_geometric_estimate(c, e.clone());
        assert_eq!(
            c.string_value(&record_field(e, "kind")).as_deref(),
            Some("estimate")
        );
    });
}

#[test]
fn test_series_approximant() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x.clone(), regime);
        let model = call(
            c,
            "SeriesExpansion.approximant",
            vec![s],
            vec![("method", Value::str("pade"))],
        )
        .unwrap();
        let model = c.convert(&model).unwrap();
        let at_two = c.core.replace_free(&model, &[(x, c.core.int_(2))]).unwrap();
        assert_eq!(at_two, c.core.rational(1, 3).unwrap());
    });
}

#[test]
fn test_series_approximant_report() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let report = call(
            c,
            "SeriesExpansion.approximant.report",
            vec![s],
            vec![("method", Value::str("pade"))],
        )
        .unwrap();
        let Value::Tuple(poles) = record_field(report, "poles") else {
            panic!("missing pole boxes")
        };
        assert_eq!(poles.len(), 1);
        let Value::Tuple(real) = record_field(poles[0].clone(), "real") else {
            panic!("missing real pole interval")
        };
        assert_eq!(real.len(), 2);
        for bound in real {
            assert_eq!(c.convert(&bound).unwrap(), c.core.int_(-1));
        }
    });
}

#[test]
fn test_series_generalized_sum() {
    case(|c, x, regime| {
        let s = geometric_expansion(c, x, regime);
        let sum = call(
            c,
            "SeriesExpansion.generalized_sum",
            vec![s],
            vec![("method", Value::str("abel")), ("at", Value::int(1))],
        )
        .unwrap();
        assert_eq!(c.convert(&sum).unwrap(), c.core.rational(1, 2).unwrap());
    });
}
