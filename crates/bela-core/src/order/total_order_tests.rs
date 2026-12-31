//! Sort keys with decimals have a total order, also where Python has none
//! (`1` and `1.0` are neither equal nor ordered in a key).
use std::cmp::Ordering;

use super::{Key, ordered, sort_key};
use crate::expr::{Context, Expr};
use crate::number::{Float, Integer, Number};
use proptest::prelude::*;

/// A number of few values, so that a decimal often has the value of an exact one.
fn number(c: &Context, value: i64, kind: u8) -> Expr {
    match kind {
        0 => c.number(Number::rational(Integer::Small(value), Integer::Small(2)).unwrap()),
        1 => c.number(Number::Float(Float::new(value as f64 / 2.0).unwrap())),
        _ => c.number(Number::Float(
            Float::from_mpf(Number::float(value as f64 / 2.0).unwrap().to_mpf(100), 100).unwrap(),
        )),
    }
}

/// `n1*(x + n2)**n3` or `n1*sin(x**n2)**n3`, from few choices.
fn term(c: &Context, parts: &[(i64, u8); 3], shape: u8) -> Expr {
    let x = c.symbol(["x", "y"][usize::from(shape % 2)]);
    let [a, b, d] = parts.map(|(value, kind)| number(c, value, kind));
    let base = if shape < 2 {
        c.add_(vec![x, b])
    } else {
        c.func_(crate::Func::Sin, vec![c.pow_(&x, &b)])
    };
    c.mul_(vec![a, c.pow_(&base, &d)])
}

fn any_term() -> impl Strategy<Value = ([(i64, u8); 3], u8)> {
    (
        [(1i64..4, 0u8..3), (1i64..4, 0u8..3), (1i64..4, 0u8..3)],
        0u8..4,
    )
}

/// The factors have the order of SymPy, whose keys leave these two level: that
/// of its arguments, in which powers come first.
#[test]
fn factors_with_decimals_keep_the_order_of_sympy() {
    let c = Context::new();
    let x = c.symbol("x");
    let float = |v: f64| c.number(Number::Float(Float::new(v).unwrap()));
    let sum = |a: Expr, b: Expr| c.add_(vec![a, b]);
    let square = c.pow_(
        &sum(c.mul_(vec![float(1.0), x.clone()]), float(-1.0)),
        &c.int(2),
    );
    for (other, printed) in [
        (sum(x.clone(), c.int(-1)), "(1.0*x - 1.0)**2*(x - 1)"),
        (sum(x.clone(), c.int(2)), "(1.0*x - 1.0)**2*(x + 2)"),
    ] {
        assert_eq!(c.mul_(vec![other, square.clone()]).to_string(), printed);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn keys_with_decimals_are_ordered(terms in prop::array::uniform3(any_term())) {
        let c = Context::new();
        let [p, q, r]: [Key; 3] = terms.map(|(parts, shape)| sort_key(&term(&c, &parts, shape)));
        prop_assert_eq!(p.cmp(&q), q.cmp(&p).reverse());
        if p.cmp(&q) != Ordering::Greater && q.cmp(&r) != Ordering::Greater {
            prop_assert_ne!(p.cmp(&r), Ordering::Greater);
        }
        if p.cmp(&q) == Ordering::Equal {
            prop_assert_eq!(p.cmp(&r), q.cmp(&r));
        }
    }

    /// Rust's sort panics if it notices an order that isn't total.
    #[test]
    fn many_terms_with_decimals_are_sorted(terms in prop::collection::vec(any_term(), 21..60)) {
        let c = Context::new();
        let mut terms: Vec<Expr> = terms.iter().map(|(parts, shape)| term(&c, parts, *shape)).collect();
        let sum = c.add_(terms.clone());
        let _ = super::ordered_terms(&sum);
        let mut factors = terms.clone();
        super::sort_factors(&mut factors);
        prop_assert_eq!(factors.len(), terms.len());
        ordered(&mut terms);
        terms.sort_by_cached_key(sort_key);
        let keys: Vec<Key> = terms.iter().map(sort_key).collect();
        prop_assert!(keys.is_sorted());
    }
}
