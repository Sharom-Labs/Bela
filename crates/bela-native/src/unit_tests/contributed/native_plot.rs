use super::op_native_algebra_support::context;
use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::{Expr, Func};

fn field<'v>(dict: &'v Value, key: &str) -> &'v Value {
    let Value::Dict(items) = dict else {
        panic!("not a dict: {dict:?}")
    };
    &items
        .iter()
        .find(|(k, _)| k.as_str() == Some(key))
        .unwrap_or_else(|| panic!("no {key}"))
        .1
}

fn floats(v: &Value) -> Vec<f64> {
    let Value::List(items) = v else {
        panic!("not a list")
    };
    items
        .iter()
        .map(|i| match i {
            Value::Float(f) => *f,
            other => panic!("not a float: {other:?}"),
        })
        .collect()
}

fn plot(e: Expr, x: Expr, over: (f64, f64)) -> Value {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.plot").unwrap();
    let range = Value::Tuple(vec![Value::Float(over.0), Value::Float(over.1)]);
    let args = bind(op, vec![Value::Expr(e), Value::Expr(x)], [("over", range)]).unwrap();
    let data = op.run(&ctx, &args).unwrap();
    let Value::List(series) = field(&data, "series") else {
        panic!("series")
    };
    series[0].clone()
}

/// The engine's singularities, at their exact places, split the curve.
#[test]
fn test_native_plot() {
    let c = context();
    let x = c.symbol("x");
    let tan = c.func(Func::Tan, std::slice::from_ref(&x)).unwrap();
    let series = plot(tan, x, (-3.0, 3.0));
    assert_eq!(field(&series, "kind").as_str(), Some("curve"));
    let half_pi = std::f64::consts::FRAC_PI_2;
    assert_eq!(floats(field(&series, "poles")), vec![-half_pi, half_pi]);
    let Value::List(segments) = field(&series, "segments") else {
        panic!("segments")
    };
    assert_eq!(segments.len(), 3);
    for s in segments {
        let Value::Tuple(coords) = s else { panic!() };
        let xs = floats(&coords[0]);
        for pole in [-half_pi, half_pi] {
            assert!(!(xs.iter().any(|&t| t < pole) && xs.iter().any(|&t| t > pole)));
        }
    }
    assert!(!field(&series, "view").is_none());
}

/// Plotting samples numerically, so a float range is a pair of numbers;
/// a bare float as the plotted expression is still refused.
#[test]
fn test_native_plot_float_range_but_not_float_expression() {
    let c = context();
    let x = c.symbol("x");
    let square = c.pow(&x, &c.integer(2)).unwrap();
    let series = plot(square, x.clone(), (0.5, 2.5));
    let Value::List(over) = field(&series, "over") else {
        panic!("over")
    };
    let Value::Tuple(range) = &over[0] else {
        panic!("range")
    };
    assert_eq!(floats(&Value::List(range.clone())), vec![0.5, 2.5]);

    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.plot").unwrap();
    let range = Value::Tuple(vec![Value::Float(0.5), Value::Float(2.5)]);
    let args = bind(op, vec![Value::Float(2.5), Value::Expr(x)], [("over", range)]).unwrap();
    let message = op.run(&ctx, &args).unwrap_err().to_string();
    assert!(message.contains("bare float (2.5)"), "{message}");
}

/// `sin.plot(over=...)` plots `sin(x)` over the range, labelled `sin`.
#[test]
fn test_function_plot() {
    let c = context();
    let ctx = Ctx::new(c, &NativeHost);
    let op = find("native.Function.plot").unwrap();
    let sin = crate::function_value::operation(find("native.sin").unwrap());
    let range = Value::Tuple(vec![Value::int(0), Value::Float(6.0)]);
    let args = bind(op, vec![sin], [("over", range)]).unwrap();
    let data = op.run(&ctx, &args).unwrap();
    let Value::List(series) = field(&data, "series") else {
        panic!("series")
    };
    assert_eq!(field(&series[0], "label").as_str(), Some("sin"));
    let Value::List(segments) = field(&series[0], "segments") else {
        panic!("segments")
    };
    let Value::Tuple(coords) = &segments[0] else {
        panic!()
    };
    let (xs, ys) = (floats(&coords[0]), floats(&coords[1]));
    assert!(xs.len() > 2 && xs.iter().zip(&ys).all(|(a, b)| (a.sin() - b).abs() < 1e-12));
}
