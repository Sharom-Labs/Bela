//! Object-M: four APIs on native values and instances (contract
//! A6.5, G18+): raw negation, floor division, reversed iteration, and
//! keyword calls of native instances returning their own result.
use crate::Value;
use crate::object::{base, class, iter};
use crate::raw_ops::{floor_divide, negate};

use super::tests::ctx;

fn probe() -> Value {
    let c = ctx();
    let spec = class::spec("sympy_bela._probes.ProtocolProbe").unwrap();
    base::construct(&c, &Value::ClassIdentity(spec.identity()), vec![], vec![]).unwrap()
}

fn text(v: &Value) -> String {
    ctx().host.repr(v).unwrap()
}

#[test]
fn negation_of_values_and_instances() {
    let c = ctx();
    assert_eq!(text(&negate(&c, &Value::int(3)).unwrap()), "-3");
    assert_eq!(text(&negate(&c, &Value::Bool(true)).unwrap()), "-1");
    assert!(
        matches!(negate(&c, &Value::Float(0.0)).unwrap(), Value::Float(f) if f.is_sign_negative())
    );
    let x = Value::Expr(c.core.symbol("x"));
    assert_eq!(text(&negate(&c, &x).unwrap()), "-x");
    let p = probe();
    let Value::Tuple(r) = negate(&c, &p).unwrap() else {
        panic!()
    };
    assert_eq!(text(&r[0]), "'neg'");
    assert!(c.host.same_object(&r[1], &p));
    let e = negate(&c, &Value::str("s")).unwrap_err();
    assert!(
        e.to_string()
            .contains("bad operand type for unary -: 'str'"),
        "{e}"
    );
}

#[test]
fn floor_division_follows_python_and_sympy() {
    let c = ctx();
    let fd = |a: Value, b: Value| floor_divide(&c, &a, &b);
    assert_eq!(text(&fd(Value::int(-7), Value::int(2)).unwrap()), "-4");
    assert_eq!(text(&fd(Value::Float(7.5), Value::int(2)).unwrap()), "3.0");
    let seven = Value::Expr(c.core.integer(7));
    let r = fd(seven.clone(), Value::int(2)).unwrap();
    assert!(matches!(&r, Value::Expr(_)), "Integer // int is an Integer");
    assert_eq!(text(&r), "3");
    let x = Value::Expr(c.core.symbol("x"));
    assert_eq!(text(&fd(x, Value::int(2)).unwrap()), "floor(x/2)");
    let e = fd(Value::int(1), Value::int(0)).unwrap_err();
    assert!(e.to_string().contains("division by zero"), "{e}");
    let e = fd(Value::int(1), Value::str("a")).unwrap_err();
    assert!(
        e.to_string()
            .contains("unsupported operand type(s) for //: 'int' and 'str'"),
        "{e}"
    );
    let Value::Tuple(r) = fd(probe(), Value::int(2)).unwrap() else {
        panic!()
    };
    assert_eq!(text(&r[0]), "'floordiv'");
}

#[test]
fn reversed_iterates_sequences_and_instances_from_the_end() {
    let c = ctx();
    let drain = |it: Value| -> Vec<String> {
        let mut out = vec![];
        while let Some(v) = c.host.next_object(&it).unwrap() {
            out.push(text(&v));
        }
        out
    };
    let l = Value::Shared(crate::object::list::new(vec![Value::int(1), Value::int(2)]).object());
    assert_eq!(drain(iter::reversed(&c, &l).unwrap()), ["2", "1"]);
    let t = Value::Tuple(vec![Value::int(1), Value::str("b")]);
    assert_eq!(drain(iter::reversed(&c, &t).unwrap()), ["'b'", "1"]);
    assert_eq!(
        drain(iter::reversed(&c, &probe()).unwrap()),
        ["'c'", "'b'", "'a'"]
    );
    let s = Value::Shared(
        crate::object::set::new(&c, crate::object::set::Flavor::Set)
            .unwrap()
            .object(),
    );
    let e = iter::reversed(&c, &s).unwrap_err();
    assert!(
        e.to_string().contains("'set' object is not reversible"),
        "{e}"
    );
}

#[test]
fn keyword_calls_of_native_instances_return_their_own_result() {
    let c = ctx();
    let p = probe();
    let r = c
        .host
        .call_kw_preserving(&p, vec![Value::int(1)], vec![("k".into(), Value::int(2))])
        .unwrap();
    let Value::Tuple(r) = r else { panic!() };
    assert!(c.host.same_object(&r[0], &p));
    assert_eq!(text(&r[1]), "(1,)");
    assert_eq!(text(&r[2]), "(('k', 2),)");
}
