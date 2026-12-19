use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr};

pub(super) fn context() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

/// Call native function `name` (`"ln"` is `native.ln`) with keywords.
pub(super) fn try_apply(name: &str, args: &[Expr], keywords: &[(&str, Value)]) -> Result<Expr> {
    let ctx = Ctx::new(context(), &NativeHost);
    let op = find(&format!("native.{name}")).unwrap();
    let args = args.iter().cloned().map(Value::Expr).collect();
    let keywords = keywords.iter().map(|(k, v)| (*k, v.clone()));
    Ok(op
        .run(&ctx, &bind(op, args, keywords)?)?
        .as_expr()
        .unwrap()
        .clone())
}

pub(super) fn apply(name: &str, args: &[Expr]) -> Expr {
    try_apply(name, args, &[]).unwrap()
}

pub(super) fn error(name: &str, args: &[Expr], keywords: &[(&str, Value)]) -> String {
    match try_apply(name, args, keywords) {
        Ok(e) => panic!("{name} returned {e}"),
        Err(e) => crate::error_message(&e),
    }
}

pub(super) fn rational(n: i64, d: i64) -> Expr {
    context().rational(n, d).unwrap()
}

/// The value of native function `name` at the float `x`.
pub(super) fn at_float(name: &str, x: f64) -> f64 {
    let value = apply(name, &[context().float(x)]);
    value
        .as_number()
        .unwrap_or_else(|| panic!("{name}({x}) = {value} is not a number"))
        .to_f64()
}

/// `name` agrees with the reference on a grid of points in `range`.
pub(super) fn agrees(name: &str, reference: fn(f64) -> f64, (lo, hi): (f64, f64)) {
    // Interior points, none of them a special value such as 0 or 1/2.
    for i in 0..20 {
        let x = lo + (hi - lo) * (f64::from(i) + 0.25) / 20.25;
        let (got, want) = (at_float(name, x), reference(x));
        assert!(
            (got - want).abs() <= 1e-12 * want.abs().max(1.0),
            "{name}({x}) = {got}, expected {want}"
        );
    }
}

/// The expression `text` means, on the plain symbols these tests use (the
/// native `parse` operation reads names as native symbols).
pub(super) fn parse(text: &str) -> Expr {
    let c = context();
    c.doit(&bela_parsing::sympy::parse_held(c, text).unwrap())
        .unwrap()
}

/// `name(args..., **keywords)` with expression keyword values.
pub(super) fn call(name: &str, args: &[Expr], keywords: &[(&str, Expr)]) -> Result<Expr> {
    let keywords: Vec<(&str, Value)> = keywords
        .iter()
        .map(|(k, v)| (*k, Value::Expr(v.clone())))
        .collect();
    try_apply(name, args, &keywords)
}

/// The error message of `name(args..., **keywords)`.
pub(super) fn call_error(name: &str, args: &[Expr], keywords: &[(&str, Expr)]) -> String {
    match call(name, args, keywords) {
        Ok(e) => panic!("{name} returned {e}"),
        Err(e) => crate::error_message(&e),
    }
}

/// The complex value of the numeric expression `e`, to 15 digits.
pub(super) fn complex_value(e: &Expr) -> (f64, f64) {
    let c = context();
    let v = c
        .evalf(e, 15, &bela_core::EvalfOptions::default())
        .unwrap_or_else(|err| panic!("{e} has no numeric value: {err:?}"));
    let part = |f| {
        let p = c.func(f, std::slice::from_ref(&v)).unwrap();
        p.as_number()
            .unwrap_or_else(|| panic!("{p} is not a number"))
            .to_f64()
    };
    (part(bela_core::Func::Re), part(bela_core::Func::Im))
}

/// `e` evaluates to `want` (real and imaginary parts) within 1e-12.
pub(super) fn assert_value(e: &Expr, want: (f64, f64)) {
    let got = complex_value(e);
    assert!(
        (got.0 - want.0).abs() < 1e-12 && (got.1 - want.1).abs() < 1e-12,
        "{e} = {got:?}, expected {want:?}"
    );
}
