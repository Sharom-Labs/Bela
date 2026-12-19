use crate::{Ctx, NativeHost, Value, bind::run_op, find};
use bela_core::{Context, Expr, Func};

fn registry_case(case: impl FnOnce(&Ctx<'_>, Expr)) {
    bela_engine::install_all();
    let core = Context::new();
    let x = core.symbol("x");
    case(&Ctx::new(&core, &NativeHost), x);
}

fn relation(c: &Ctx<'_>, name: &str, left: Expr, right: Expr) -> Value {
    run_op(
        c,
        find(name).unwrap(),
        vec![Value::Expr(left), Value::Expr(right)],
        vec![],
    )
    .unwrap()
}

fn in_limit(c: &Ctx<'_>, relation: Value, x: Expr, to: Expr) -> Value {
    run_op(
        c,
        find("AsymptoticRelation.in_limit").unwrap(),
        vec![relation, Value::Expr(x)],
        vec![("to", Value::Expr(to))],
    )
    .unwrap()
}

#[test]
fn test_expression_much_less_than() {
    registry_case(|c, x| {
        let squared = c.core.pow_r(&x, &c.core.int(2)).unwrap();
        let value = relation(c, "native.much_less_than", x.clone(), squared);
        assert!(matches!(
            in_limit(c, value, x, c.core.oo()),
            Value::Bool(true)
        ));
    });
}

#[test]
fn test_expression_at_most_order_of() {
    registry_case(|c, x| {
        let sine = c.core.func_r(Func::Sin, vec![x.clone()]).unwrap();
        let value = relation(c, "native.at_most_order_of", sine, c.core.one());
        assert!(matches!(
            in_limit(c, value, x, c.core.oo()),
            Value::Bool(true)
        ));
    });
}

#[test]
fn test_expression_same_order_as() {
    registry_case(|c, x| {
        let shifted = c.core.add_r(vec![x.clone(), c.core.one()]).unwrap();
        let value = relation(c, "native.same_order_as", x.clone(), shifted);
        assert!(c.truthy(&value).is_err());
        assert!(matches!(
            in_limit(c, value, x, c.core.oo()),
            Value::Bool(true)
        ));
    });
}

#[test]
fn test_expression_asymptotic_to() {
    registry_case(|c, x| {
        let twice = c.core.mul_r(vec![c.core.int(2), x.clone()]).unwrap();
        let value = relation(c, "native.asymptotic_to", twice, x.clone());
        assert!(matches!(
            in_limit(c, value, x, c.core.oo()),
            Value::Bool(false)
        ));
    });
}

#[test]
fn test_expression_at_least_order_of() {
    registry_case(|c, x| {
        let squared = c.core.pow_r(&x, &c.core.int(2)).unwrap();
        let value = relation(c, "native.at_least_order_of", squared, x.clone());
        assert!(matches!(
            in_limit(c, value, x, c.core.oo()),
            Value::Bool(true)
        ));
    });
}

#[test]
fn test_expression_much_greater_than() {
    registry_case(|c, x| {
        let shifted = c.core.add_r(vec![x.clone(), c.core.one()]).unwrap();
        let fraction = c.core.div_r(&x, &shifted).unwrap();
        let value = relation(c, "native.much_greater_than", c.core.one(), fraction);
        assert!(matches!(
            in_limit(c, value, x, c.core.zero()),
            Value::Bool(true)
        ));
    });
}

#[test]
fn test_asymptotic_relation_in_limit() {
    registry_case(|c, x| {
        let zero = c.core.zero();
        let value = relation(c, "native.asymptotic_to", zero.clone(), zero);
        assert!(matches!(in_limit(c, value, x, c.core.oo()), Value::None));
    });
}
