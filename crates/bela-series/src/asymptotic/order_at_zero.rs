//! `O(f)` against `O(g)` at 0 from the values there.
//!
//! Whether `O(f)` contains `O(g)` depends on whether `f/g` tends to 0. When
//! `f` and `g` are entire and one of their values at 0 isn't zero, that value
//! says so without the limit of the quotient, whose leading terms may need the
//! same question for each function inside `f` and `g`.

use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Context, Expr, Func, Node};
use bela_ball_eval::{Dyadic, Sign, ball_sign, evaluate_at_point};

/// Precision of a value at 0, in bits.
const BITS: u32 = 128;

/// Whether `e` is a sum, product, natural power, or entire function of
/// numbers and commutative symbols throughout.
fn is_entire(e: &Expr) -> bool {
    use Func::{Cos, Cosh, Exp, Sin, Sinh};
    !crate::traverse::any_post_order(std::slice::from_ref(e), |n| match n.node() {
        Node::Symbol(_) => ask(n, Fact::Commutative) != Some(true),
        Node::Number(_) | Node::Add(_) | Node::Mul(_) => false,
        Node::Pow([_, power]) => {
            ask(power, Fact::Integer) != Some(true) || ask(power, Fact::Nonnegative) != Some(true)
        }
        Node::Func(Sin | Cos | Sinh | Cosh | Exp, _) => false,
        _ => true,
    })
}

/// Values for `symbols`: 0 for `x`, and distinct integers from 2 up (negated
/// for a nonpositive symbol) for the others. `None` for a symbol that only
/// takes separate values, where a function may vanish everywhere.
fn values(c: &Context, e: &Expr, x: &Expr) -> Option<Vec<(Expr, Dyadic)>> {
    let mut values = vec![(x.clone(), Dyadic::integer(0).ok()?)];
    let others = c.free_symbols_sorted(e).into_iter().filter(|s| s != x);
    for (s, v) in others.zip(2_i64..) {
        let separate = [Fact::Integer, Fact::Zero];
        if separate.iter().any(|f| ask(&s, *f) == Some(true)) || ask(&s, Fact::Real) == Some(false)
        {
            return None;
        }
        let v = if ask(&s, Fact::Nonpositive) == Some(true) {
            -v
        } else {
            v
        };
        values.push((s, Dyadic::integer(v).ok()?));
    }
    Some(values)
}

/// Whether `e` is entire and certain not to be zero at `x = 0`, for some
/// values of the other symbols: its leading term is then its value there.
pub(crate) fn has_nonzero_value(c: &Context, e: &Expr, x: &Expr) -> bool {
    if !is_entire(e) {
        return false;
    }
    let Some(values) = values(c, e, x) else {
        return false;
    };
    evaluate_at_point(e, &values, BITS)
        .and_then(|value| ball_sign(&value))
        .is_ok_and(|sign| matches!(sign, Sign::Positive | Sign::Negative))
}

/// Whether the entire function `e` has a term `x` in its series at `x = 0`.
/// `None` if that isn't certain either way.
pub(crate) fn has_linear_term(c: &Context, e: &Expr, x: &Expr) -> Result<Option<bool>> {
    let slope = c.diff1(e, x)?;
    if has_nonzero_value(c, &slope, x) {
        return Ok(Some(true));
    }
    let at_zero = c.xreplace1(&slope, x, &c.zero());
    Ok((is_entire(&slope) && at_zero == c.zero()).then_some(false))
}

/// Whether `O(f)` contains `O(g)` as `x` tends to 0, if the values there
/// decide it.
pub(crate) fn contains(c: &Context, f: &Expr, g: &Expr, x: &Expr) -> Option<bool> {
    (is_entire(g) && has_nonzero_value(c, f, x)).then_some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_at_zero_decide_only_for_entire_functions() {
        let c = Context::new();
        let [x, y] = ["x", "y"].map(|s| c.symbol(s));
        let f = |g: Func, e: &Expr| c.func_(g, vec![e.clone()]);
        let one = c.one();
        let cos = f(Func::Cos, &x);
        let sin = f(Func::Sin, &x);
        assert!(has_nonzero_value(&c, &cos, &x));
        assert!(has_nonzero_value(&c, &f(Func::Exp, &y), &x));
        assert!(!has_nonzero_value(&c, &sin, &x));
        // cos(x) - 1 is 0 there, which no precision proves.
        assert!(!has_nonzero_value(
            &c,
            &c.add_(vec![cos.clone(), c.neg_(&one)]),
            &x
        ));
        // exp(1/x) has no value there.
        let pole = f(Func::Exp, &c.pow_(&x, &c.neg_(&one)));
        assert!(!has_nonzero_value(&c, &pole, &x));
        assert_eq!(contains(&c, &cos, &sin, &x), Some(true));
        assert_eq!(contains(&c, &cos, &pole, &x), None);
        assert_eq!(contains(&c, &sin, &cos, &x), None);
        let shifted = |e: Expr| f(Func::Sinh, &c.add_(vec![e, y.clone()]));
        let linear = |e: Expr| has_linear_term(&c, &shifted(e), &x).unwrap();
        assert_eq!(linear(x.clone()), Some(true));
        assert_eq!(linear(c.pow_(&x, &c.int(2))), Some(false));
        assert_eq!(linear(c.add_(vec![cos, c.neg_(&x), sin])), Some(false));
    }
}
