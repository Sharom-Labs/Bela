use crate::{Ctx, NativeHost, Result, Value, bind::run_op, find};
use bela_core::{Context, Expr};

fn call(c: &Context, name: &str, args: Vec<Value>) -> Result<Value> {
    run_op(&Ctx::new(c, &NativeHost), find(name).unwrap(), args, vec![])
}

fn unit(c: &Context, name: &str) -> Expr {
    call(c, "units.si", vec![Value::str(name)])
        .unwrap()
        .to_expr()
        .expect("unit expression")
}

#[test]
fn test_si_unit() {
    let c = Context::new();
    assert!(c.add([unit(&c, "m"), unit(&c, "s")]).is_err());
}

#[test]
fn test_convert_units() {
    let c = Context::new();
    let target = unit(&c, "s");
    let result = call(
        &c,
        "native.convert_units",
        vec![Value::Expr(unit(&c, "h")), Value::Expr(target.clone())],
    )
    .unwrap();
    assert_eq!(
        result.to_expr().unwrap(),
        c.mul([c.integer(3600), target]).unwrap()
    );
}

#[test]
fn test_si_quantity_kinds() {
    let c = Context::new();
    let Value::Dict(values) = call(&c, "units.kinds", vec![]).unwrap() else {
        panic!("kind catalogue")
    };
    let (_, Value::Tuple(mass)) = values
        .iter()
        .find(|(k, _)| matches!(k, Value::Str(s) if s.as_ref() == "mass"))
        .unwrap()
    else {
        panic!("mass kind")
    };
    assert_ne!(mass[0].to_expr().unwrap(), mass[1].to_expr().unwrap());
}

#[test]
fn test_celsius_at() {
    let c = Context::new();
    let result = call(
        &c,
        "units.temperature.celsius.at",
        vec![Value::Expr(unit(&c, "celsius")), Value::Int(20.into())],
    )
    .unwrap();
    assert_eq!(
        result.to_expr().unwrap(),
        c.mul([c.rational(5863, 20).unwrap(), unit(&c, "K")])
            .unwrap()
    );
}

#[test]
fn test_celsius_difference() {
    let c = Context::new();
    let result = call(
        &c,
        "units.temperature.celsius.difference",
        vec![Value::Expr(unit(&c, "celsius")), Value::Int(5.into())],
    )
    .unwrap();
    assert_eq!(
        result.to_expr().unwrap(),
        c.mul([c.integer(5), unit(&c, "delta_K")]).unwrap()
    );
}

fn catalogue(c: &Context, op: &str, name: &str) -> Expr {
    call(c, op, vec![Value::str(name)])
        .unwrap()
        .to_expr()
        .unwrap()
}

fn convert(c: &Context, value: Expr, target: Expr) -> Expr {
    call(
        c,
        "native.convert_units",
        vec![Value::Expr(value), Value::Expr(target)],
    )
    .unwrap()
    .to_expr()
    .unwrap()
}

#[test]
fn test_imperial_unit() {
    let cx = Context::new();
    let gallon = catalogue(&cx, "units.imperial", "gallon");
    let pint = catalogue(&cx, "units.imperial", "pint");
    let value = cx.add([gallon.clone(), pint]).unwrap();
    let expected = cx
        .mul([cx.rational(9, 8).unwrap(), gallon.clone()])
        .unwrap();
    assert_eq!(convert(&cx, value, gallon), expected);
}

#[test]
fn test_us_customary_unit() {
    let cx = Context::new();
    let selector = catalogue(&cx, "units.us_customary", "us_customary");
    let gallon = catalogue(&cx, "units.us_customary", "gallon");
    let ounce = catalogue(&cx, "units.us_customary", "fluid_ounce");
    assert_eq!(
        convert(&cx, ounce, selector),
        cx.mul([cx.rational(1, 128).unwrap(), gallon]).unwrap()
    );
}

#[test]
fn test_astronomical_unit() {
    let cx = Context::new();
    let ly = catalogue(&cx, "units.astronomical", "light_year");
    let year = catalogue(&cx, "units.astronomical", "julian_year");
    let m_per_s = cx.div(&unit(&cx, "m"), &unit(&cx, "s")).unwrap();
    assert_eq!(
        convert(&cx, cx.div(&ly, &year).unwrap(), m_per_s.clone()),
        cx.mul([cx.integer(299792458), m_per_s]).unwrap()
    );
}

#[test]
fn test_fahrenheit_at() {
    let cx = Context::new();
    let scale = catalogue(&cx, "units.us_customary", "fahrenheit");
    let t = call(
        &cx,
        "units.temperature.fahrenheit.at",
        vec![Value::Expr(scale), Value::Int(0.into())],
    )
    .unwrap()
    .to_expr()
    .unwrap();
    let rankine = catalogue(&cx, "units.us_customary", "rankine");
    assert_eq!(
        convert(&cx, t, rankine.clone()),
        cx.mul([cx.rational(45967, 100).unwrap(), rankine]).unwrap()
    );
}

#[test]
fn test_fahrenheit_difference() {
    let cx = Context::new();
    let scale = catalogue(&cx, "units.us_customary", "fahrenheit");
    let change = call(
        &cx,
        "units.temperature.fahrenheit.difference",
        vec![Value::Expr(scale), Value::Int((-9).into())],
    )
    .unwrap()
    .to_expr()
    .unwrap();
    assert_eq!(
        change,
        cx.mul([cx.integer(-5), unit(&cx, "delta_K")]).unwrap()
    );
}
