use super::*;

// ---------------------------------------------------------------------------
// Functions

/// `_torf(i.is_<fact> for i in args)`: True if all are, False if none are.
fn torf(args: &[Expr], f: Fact) -> Option<bool> {
    let (mut saw_t, mut saw_f) = (false, false);
    for a in args {
        match is(a, f) {
            Some(true) if !saw_f => saw_t = true,
            Some(false) if !saw_t => saw_f = true,
            _ => return None,
        }
    }
    Some(saw_t)
}

/// `MinMaxBase._eval_is_*`, with `Max` and `Min`'s own sign rules.
pub(super) fn minmax(func: Func, args: &[Expr], f: Fact) -> R {
    let max = func == Func::Max;
    let any = |g: Fact| fuzzy_or(args.iter().map(|a| is(a, g)));
    let all = |g: Fact| fuzzy_and(args.iter().map(|a| is(a, g)));
    // A positive argument makes the largest extended positive only on an
    // ordered domain. To conclude ordinary positivity, also require finite
    // arguments: the positive maximum may otherwise be +oo.
    let finite = || all(Fact::Real) == Some(true);
    let ordered = || all(Fact::ExtendedReal) == Some(true);
    Some(match f {
        Fact::Positive | Fact::Nonnegative if max => any(f).filter(|k| !*k || finite()),
        Fact::Negative if !max => any(f).filter(|k| !*k || finite()),
        // An infinite argument has none of these facts, but need not be the
        // extremum: Max(-oo, -1) is -1.
        Fact::Positive | Fact::Nonnegative | Fact::Negative => all(f).filter(|k| *k || finite()),
        Fact::ExtendedPositive | Fact::ExtendedNonnegative => {
            if max {
                any(f).filter(|k| !*k || ordered())
            } else {
                all(f)
            }
        }
        Fact::ExtendedNegative | Fact::ExtendedNonpositive => {
            if max {
                all(f)
            } else {
                any(f).filter(|k| !*k || ordered())
            }
        }
        Fact::Algebraic
        | Fact::Antihermitian
        | Fact::Commutative
        | Fact::Complex
        | Fact::Composite
        | Fact::Even
        | Fact::Finite
        | Fact::Hermitian
        | Fact::Imaginary
        | Fact::Infinite
        | Fact::Integer
        | Fact::Irrational
        | Fact::Noninteger
        | Fact::Nonpositive
        | Fact::Nonzero
        | Fact::Odd
        | Fact::Prime
        | Fact::Rational
        | Fact::Real
        | Fact::ExtendedReal
        | Fact::Transcendental
        | Fact::Zero => torf(args, f),
        _ => None,
    })
}

/// `Piecewise._eval_template_is_attr`: the fact when every expression
/// agrees on it.
pub(super) fn piecewise(args: &[Expr], f: Fact) -> R {
    let exprs: Vec<&Expr> = args.iter().map(|p| &p.args()[0]).collect();
    if f == Fact::Commutative {
        // `ExprCondPair.is_commutative` is its expression's.
        return Some(fuzzy_and(exprs.iter().map(|e| is(e, f))));
    }
    if !matches!(
        f,
        Fact::Finite
            | Fact::Complex
            | Fact::Even
            | Fact::Imaginary
            | Fact::Integer
            | Fact::Irrational
            | Fact::Negative
            | Fact::Nonnegative
            | Fact::Nonpositive
            | Fact::Nonzero
            | Fact::Odd
            | Fact::Positive
            | Fact::ExtendedReal
            | Fact::ExtendedPositive
            | Fact::ExtendedNegative
            | Fact::ExtendedNonzero
            | Fact::ExtendedNonpositive
            | Fact::ExtendedNonnegative
            | Fact::Real
            | Fact::Zero
    ) {
        return Some(None);
    }
    let mut b = None;
    for e in exprs {
        let Some(a) = is(e, f) else {
            return Some(None);
        };
        match b {
            None => b = Some(a),
            Some(x) if x != a => return Some(None),
            _ => {}
        }
    }
    Some(b)
}
