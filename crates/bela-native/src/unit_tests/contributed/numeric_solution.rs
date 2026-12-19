use crate::payload::{self, Attempt};
use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;
use bela_core::function::FunctionHead;

#[test]
fn test_numeric_solution() {
    // f' = -f, f(0) = 1 on [0, 2]: f = exp(-t).
    bela_engine::install_all();
    let c = Context::global();
    let t = c.symbol("t");
    let f = FunctionHead::undefined("f", &[]).unwrap();
    let ft = c.apply(&f, std::slice::from_ref(&t)).unwrap();
    let df = c.derivative(&ft, &[(t.clone(), c.one())], true).unwrap();
    let ode = c.add([df, ft.clone()]).unwrap();
    let f0 = c.apply(&f, &[c.integer(0)]).unwrap();
    let op = find("native.numeric_solution").unwrap();
    let args = bind(
        op,
        vec![Value::Expr(ode), Value::Expr(ft)],
        [
            ("over", Value::Tuple(vec![Value::int(0), Value::int(2)])),
            ("given", Value::Dict(vec![(Value::Expr(f0), Value::int(1))])),
        ],
    )
    .unwrap();
    let ctx = Ctx::new(c, &NativeHost);
    let solution = op.run(&ctx, &args).unwrap();
    let Some(Ok(Attempt::Handled(Value::Float(error)))) =
        payload::get_attr(&ctx, &solution, "error_estimate")
    else {
        panic!("expected an error estimate")
    };
    let Some(Ok(Attempt::Handled(Value::Float(y)))) =
        payload::call_method(&ctx, &solution, "__call__", vec![Value::Float(1.5)], vec![])
    else {
        panic!("expected a value")
    };
    assert!((y - (-1.5f64).exp()).abs() <= error && error < 1e-6);
}
