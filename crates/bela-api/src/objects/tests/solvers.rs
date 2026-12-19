//! solvers object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn ode_solve_flags_use_typed_truth_without_consuming_iterators() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let f = Value::Expr(
        c.apply(
            &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
            &[c.symbol("x")],
        )
        .unwrap(),
    );
    let squared = Value::Expr(
        c.pow(&to_expr(&c, &f).unwrap().unwrap(), &c.int(2))
            .unwrap(),
    );
    let sol = call(&c, "Eq", &[squared, Value::Int(1)], &[]).unwrap();
    let empty = call(&c, "Array", &[Value::List(vec![])], &[]).unwrap();
    let range = call(&c, "Range", &[Value::Int(0)], &[]).unwrap();
    for flag in [
        empty,
        range,
        Value::Float(-0.0),
        Value::SymbolicTuple(vec![]),
    ] {
        assert!(matches!(
            call(
                &c,
                "checkodesol",
                &[f.clone(), sol.clone()],
                &[("func".into(), f.clone()), ("solve_for_func".into(), flag)]
            )
            .unwrap(),
            Value::Tuple(_)
        ));
    }
    let iterator = iter_value(&c, &Value::List(vec![Value::Int(7)])).unwrap();
    assert!(
        matches!(call(&c, "checkodesol", &[f.clone(), sol], &[("func".into(), f), ("solve_for_func".into(), iterator.clone())]).unwrap(), Value::List(v) if v.len() == 2)
    );
    assert!(matches!(
        next_value(&c, &iterator).unwrap(),
        Some(Value::Int(7))
    ));
}

#[test]
fn ode_empty_solutions_bypass_truth_but_scalar_solutions_report_it() {
    let c = Context::new();
    let f = Value::Expr(
        c.apply(
            &crate::function::FunctionHead::undefined("f", &[]).unwrap(),
            &[c.symbol("x")],
        )
        .unwrap(),
    );
    let unknown = call(
        &c,
        "Range",
        &[Value::Int(0), Value::Expr(c.symbol("n"))],
        &[],
    )
    .unwrap();
    for flag in [unknown, Value::NotImplemented] {
        let kw = [("func".into(), f.clone()), ("solve_for_func".into(), flag)];
        assert!(
            matches!(call(&c, "checkodesol", &[f.clone(), Value::List(vec![])], &kw).unwrap(), Value::List(v) if v.is_empty())
        );
        assert!(matches!(
            call(&c, "checkodesol", &[f.clone(), Value::Int(0)], &kw),
            Err(Error::InvalidArgument(_)) | Err(Error::Type(_))
        ));
    }
}
