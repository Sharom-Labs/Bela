use crate::{Ctx, NativeHost, Result, Value, bind::run_op, find};
use bela_core::{Context, Func, Special};

fn at(name: &str, point: SpecialOption) -> Result<Value> {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let sine = c.func_r(Func::Sin, vec![x.clone()]).unwrap();
    let sinc = c.div(&sine, &x).unwrap();
    let point = match point {
        SpecialOption::Zero => c.zero(),
        SpecialOption::ComplexInfinity => c.special(Special::ComplexInfinity),
    };
    run_op(
        &Ctx::new(&c, &NativeHost),
        find(name).unwrap(),
        vec![Value::Expr(sinc), Value::Expr(x)],
        vec![("to", Value::Expr(point))],
    )
}

enum SpecialOption {
    Zero,
    ComplexInfinity,
}

#[test]
fn test_native_exact_limit() {
    let Value::Expr(e) = at("native.limit", SpecialOption::Zero).unwrap() else {
        panic!("expected an exact value");
    };
    assert!(e.is_one());
    assert!(
        at("native.limit", SpecialOption::ComplexInfinity)
            .unwrap_err()
            .to_string()
            .contains("limit_estimate")
    );
}

#[test]
fn test_native_exact_limit_suggestions() {
    let Value::Tuple(advice) =
        at("native.limit.suggestions", SpecialOption::ComplexInfinity).unwrap()
    else {
        panic!("expected advice");
    };
    assert!(matches!(&advice[0], Value::Str(s) if s.contains("estimate, not an exact limit")));
}
