//! Exact positive-parameter monomials in a series at zero.
use bela_core::assume::facts;
use bela_core::traverse::has_where;
use bela_core::{Context, Error, Expr, Node, Result};

/// A separate exact monomial does not need an exponential rewrite to
/// compute its series. Keep it unless the lower bound is proved. This
/// path is opt-in by the caller; the strict reference uses its original
/// exponential rewrite.
pub fn positive_parameter_series(
    c: &Context,
    e: &Expr,
    x: &Expr,
    n: i64,
    dir: &str,
    cdir: &Expr,
) -> Result<Option<Expr>> {
    if n < 0 {
        return Ok(None);
    }
    let find_degree = |expr: &Expr| -> Option<Expr> {
        let Node::Pow([base, exponent]) = expr.node() else {
            return None;
        };
        (base == x
            && !c.has_free(exponent, x)
            && !c.free_symbols(exponent).is_empty()
            && facts(exponent).positive() == Some(true))
        .then(|| exponent.clone())
    };
    let n_expr = c.int_(n);
    let mut exact = vec![];
    let mut regular = vec![];
    // Terms with their own remainder, such as `O(x**(a + n))`.
    let mut nested = vec![];
    let mut dropped = false;
    for term in c.make_add_args(e) {
        let (scale, dependent) = c.indep_mul(&term, x);
        if let Some(degree) = find_degree(&dependent) {
            let enough = facts(&c.sub(&degree, &n_expr)?).nonnegative() == Some(true)
                // The positive difference of two integral quantities is at least one.
                || (facts(&degree).integer() == Some(true)
                    && facts(&c.sub(&degree, &c.int_(n - 1))?).positive() == Some(true));
            if enough && facts(&scale).finite() == Some(true) {
                dropped = true;
            } else {
                exact.push(term);
            }
        } else {
            if has_where(&term, |part| find_degree(part).is_some()) {
                nested.push(term);
            } else {
                regular.push(term);
            }
        }
    }
    let zero = c.zero();
    for term in nested {
        match in_powers(c, &term, x, n, dir, cdir)? {
            Some(series) => exact.extend(c.make_add_args(&series)),
            None => {
                return Err(Error::NotImplemented(
                    "series cannot certify the order of a nested positive symbolic power".into(),
                ));
            }
        }
    }
    if exact.is_empty() && !dropped {
        return Ok(None);
    }
    let rest = if regular.is_empty() {
        zero.clone()
    } else {
        c.series(&c.add(regular)?, Some(x), &zero, n, dir, None, cdir)?
    };
    let rest = if dropped {
        c.add(vec![
            rest,
            c.order(&c.pow(x, &n_expr)?, Some(&[(x.clone(), zero)]))?,
        ])?
    } else {
        rest
    };
    if exact.is_empty() {
        return Ok(Some(rest));
    }
    // Keep the exact summands outside remainder absorption. A true Order
    // on the other summands does not prove that it contains these powers.
    if !rest.is_zero() {
        exact.extend(c.make_add_args(&rest));
    }
    Ok(Some(c.raw_add(exact)))
}

/// The series of a product with powers `x**a` for symbols `a`: that of the
/// other factors times `x**a`.
fn in_powers(
    c: &Context,
    term: &Expr,
    x: &Expr,
    n: i64,
    dir: &str,
    cdir: &Expr,
) -> Result<Option<Expr>> {
    if dir != "+" {
        return Ok(None);
    }
    let symbolic = |e: &Expr| {
        matches!(e.node(), Node::Pow([base, p])
        if base == x && !c.has_free(p, x) && !c.free_symbols(p).is_empty())
    };
    let (powers, others): (Vec<_>, Vec<_>) = c.make_mul_args(term).into_iter().partition(symbolic);
    let others = c.mul(others)?;
    if powers.is_empty() || has_where(&others, symbolic) {
        return Ok(None);
    }
    let series = c.series(&others, Some(x), &c.zero(), n, dir, None, cdir)?;
    let power = c.mul(powers)?;
    c.expand(&c.mul(vec![power, series])?).map(Some)
}
